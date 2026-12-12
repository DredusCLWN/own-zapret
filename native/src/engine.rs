use crate::Result;
use crate::{
    config::{ConfigStore, atomic_write},
    profiles,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::{JobObjects::*, Threading::CREATE_NO_WINDOW},
    UI::Shell::IsUserAnAdmin,
};

/// Проверяет, запущено ли приложение с правами администратора.
///
/// Использует WinAPI функцию `IsUserAnAdmin()` для определения прав текущего процесса.
/// Это критично для запуска winws, который требует повышенных привилегий для перехвата
/// сетевого трафика через WinDivert.
///
/// # Returns
///
/// `true` если приложение запущено от администратора, иначе `false`.
pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Управляемый дочерний процесс с привязкой к Windows Job Object.
///
/// Job Object обеспечивает гарантированную остановку всех дочерних процессов
/// при завершении родительского приложения, даже если они зависли или не реагируют.
pub struct ManagedChild {
    child: Child,
    job: isize,
}
impl ManagedChild {
    fn spawn(mut cmd: Command, log: &Path) -> Result<Self> {
        fs::create_dir_all(log.parent().ok_or("Нет папки журнала")?)?;
        // Bounded log per launch; watchdog cannot grow it indefinitely.
        let output = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(log)?;
        cmd.creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output);
        let mut child = cmd.spawn()?;
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let assigned = !job.is_null()
            && unsafe {
                SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as _,
                    std::mem::size_of_val(&info) as u32,
                )
            } != 0
            && unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) } != 0;
        if !assigned {
            let err = std::io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            if !job.is_null() {
                unsafe {
                    CloseHandle(job);
                }
            }
            return Err(err.into());
        }
        Ok(Self {
            child,
            job: job as isize,
        })
    }
    pub fn running(&mut self) -> Result<bool> {
        Ok(self.child.try_wait()?.is_none())
    }
}
impl Drop for ManagedChild {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.job as _);
        }
        let _ = self.child.wait();
    }
}

pub fn telegram_args(config: &Value, data: &Path) -> Result<Vec<String>> {
    let secret = config["secret"].as_str().unwrap_or_default();
    let port = config["port"].as_u64().unwrap_or(1443);
    if secret.len() != 32
        || !secret.bytes().all(|c| c.is_ascii_hexdigit())
        || port == 0
        || port > 65535
    {
        return Err("Неверные secret или port Telegram-прокси".into());
    }
    let mut args = Vec::new();
    for (flag, value) in [
        (
            "--host",
            config["host"].as_str().unwrap_or("127.0.0.1").to_owned(),
        ),
        ("--port", port.to_string()),
        ("--secret", secret.to_owned()),
        (
            "--buf-kb",
            config["buf_kb"].as_u64().unwrap_or(256).to_string(),
        ),
        (
            "--pool-size",
            config["pool_size"].as_u64().unwrap_or(4).to_string(),
        ),
        (
            "--log-file",
            data.join("proxy.log").to_string_lossy().into_owned(),
        ),
        (
            "--log-max-mb",
            config["log_max_mb"].as_f64().unwrap_or(5.0).to_string(),
        ),
    ] {
        args.push(flag.to_owned());
        args.push(value);
    }
    for (key, flag) in [
        ("dc_ip", "--dc-ip"),
        ("cfproxy_user_domain", "--cfproxy-domain"),
        ("cfproxy_worker_domain", "--cfproxy-worker-domain"),
    ] {
        if let Some(values) = config[key].as_array() {
            for s in values
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                args.push(flag.into());
                args.push(s.to_owned());
            }
        }
    }
    if config["cfproxy"].as_bool() == Some(false) {
        args.push("--no-cfproxy".into());
    }
    if config["verbose"].as_bool() == Some(true) {
        args.push("-v".into());
    }
    Ok(args)
}

/// Управляет жизненным циклом процессов winws и Telegram прокси.
///
/// Runtime обеспечивает:
/// - Запуск и остановку winws с выбранным профилем
/// - Управление Telegram WS-прокси
/// - Автоматический перезапуск при падении (watchdog)
/// - Ограничение частоты перезапусков для предотвращения циклов
///
/// Все процессы управляются через Windows Job Objects для гарантированной
/// остановки при завершении приложения.
pub struct Runtime {
    /// Корневая директория приложения (`%LOCALAPPDATA%\OwnZapret`)
    pub root: PathBuf,
    /// Путь к bundle с Flowseal (winws.exe, lists, lua)
    pub bundle: PathBuf,
    /// Управляемый процесс winws
    winws: Option<ManagedChild>,
    /// Управляемый процесс Telegram прокси
    telegram: Option<ManagedChild>,
    /// Текущий активный профиль (имя BAT-файла)
    pub profile: Option<String>,
    /// Запрошенный профиль (для отслеживания изменений)
    intended: Option<String>,
    /// История попыток запуска для ограничения частоты
    attempts: VecDeque<Instant>,
    /// Время запланированного перезапуска (watchdog)
    restart_at: Option<Instant>,
}
impl Runtime {
    /// Создаёт новый Runtime с указанными корневой директорией и bundle.
    ///
    /// # Arguments
    ///
    /// * `root` - корневая директория приложения
    /// * `bundle` - путь к bundle с Flowseal
    pub fn new(root: PathBuf, bundle: PathBuf) -> Self {
        Self {
            root,
            bundle,
            winws: None,
            telegram: None,
            profile: None,
            intended: None,
            attempts: VecDeque::new(),
            restart_at: None,
        }
    }
    /// Проверяет, активен ли обход (запущен ли процесс winws).
    pub fn active(&self) -> bool {
        self.winws.is_some()
    }
    /// Проверяет, активен ли Telegram прокси.
    pub fn telegram_active(&self) -> bool {
        self.telegram.is_some()
    }
    /// Инициализирует окружение: создаёт директории и восстанавливает winws при необходимости.
    ///
    /// Функция выполняет:
    /// - Создание корневой директории приложения
    /// - Очистку старых деревьев обновлений
    /// - Восстановление winws из `zapret.previous` при повреждении основного
    /// - Распаковку bundle Flowseal при отсутствии winws
    pub fn bootstrap(&self) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        crate::update::sweep_old_trees(&self.root);
        let live = self.root.join("zapret");
        let previous = self.root.join("zapret.previous");
        if !crate::update::has_winws(&live) && crate::update::has_winws(&previous) {
            if live.exists() {
                fs::rename(
                    &live,
                    self.root
                        .join(format!("zapret.incomplete-{}", crate::config::unique())),
                )?;
            }
            fs::rename(&previous, &live)?;
        }
        if !crate::update::has_winws(&live) {
            let source = self.bundle.join("flowseal");
            if !crate::update::has_winws(&source) {
                return Err("Положите flowseal рядом с ownzapret.exe или установите Flowseal через кнопку обновления".into());
            }
            let stage = self
                .root
                .join(format!(".bootstrap-{}", crate::config::unique()));
            crate::update::copy_tree(&source, &stage)?;
            crate::update::install_tree(&stage, &live)?;
        }
        profiles::prepare(&self.root)
    }
    /// Останавливает все запущенные процессы (winws и Telegram прокси).
    ///
    /// Сбрасывает все внутренние состояния: активный профиль, запланированные перезапуски.
    /// Процессы завершаются через Drop реализацию ManagedChild (закрытие Job Object).
    pub fn stop(&mut self) {
        self.intended = None;
        self.restart_at = None;
        self.winws = None;
        self.profile = None;
    }
    /// Запускает обход с указанным профилем.
    ///
    /// Функция выполняет:
    /// 1. Проверку прав администратора (winws требует повышенных привилегий)
    /// 2. Валидацию имени профиля (должно быть именем .bat файла без путей)
    /// 3. Остановку предыдущего процесса
    /// 4. Parсинг BAT-файла и извлечение аргументов для winws
    /// 5. Запуск winws с подставленными аргументами
    ///
    /// # Arguments
    ///
    /// * `name` - имя BAT-файла профиля (например, "general (ALT).bat")
    ///
    /// # Returns
    ///
    /// `Ok(())` при успешном запуске или ошибку с описанием проблемы.
    pub fn start(&mut self, name: &str) -> Result<()> {
        if !is_admin() {
            return Err(
                "Для winws нужны права администратора. Нажмите «От администратора».".into(),
            );
        }
        let relative = crate::update::safe_relative(name)?;
        if relative.components().count() != 1 || !name.to_ascii_lowercase().ends_with(".bat") {
            return Err("Некорректное имя профиля".into());
        }
        self.stop();
        profiles::prepare(&self.root)?;
        let dir = self.root.join("zapret");
        let flag = fs::read_to_string(dir.join("utils/game_filter.enabled")).unwrap_or_default();
        let (tcp, udp) = match flag.trim().to_ascii_lowercase().as_str() {
            "all" => ("1024-65535", "1024-65535"),
            "tcp" => ("1024-65535", "12"),
            "" => ("12", "12"),
            _ => ("12", "1024-65535"),
        };
        let bat = fs::read_to_string(dir.join(relative))?;
        let bin = format!("{}\\", dir.join("bin").display());
        let lists = format!("{}\\", dir.join("lists").display());
        let lua = format!("{}\\", dir.join("lua").display());
        let (youtube_options, youtube_profile) = profiles::youtube_ws(&dir);
        let arguments = profiles::arguments_with(
            &bat,
            &profiles::BatVars {
                bin: &bin,
                lists: &lists,
                lua: &lua,
                tcp,
                udp,
                youtube_options: &youtube_options,
                youtube_profile: &youtube_profile,
            },
        )?;
        let mut cmd = Command::new(
            crate::update::winws_bin(&dir, &bat)
                .ok_or("В каталоге zapret нет winws.exe или winws2.exe")?,
        );
        cmd.current_dir(dir.join("bin")).raw_arg(arguments);
        // Enable the feature directly, checking the exit status rather than a localized text fragment.
        let status = Command::new("netsh.exe")
            .args(["interface", "tcp", "set", "global", "timestamps=enabled"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !status.status.success() {
            return Err(
                "Не удалось включить TCP timestamps (подробности: netsh interface tcp show global)"
                    .into(),
            );
        }
        let mut process = ManagedChild::spawn(cmd, &self.root.join("logs/winws.log"))?;
        std::thread::sleep(Duration::from_millis(500));
        if !process.running()? {
            return Err("winws завершился при запуске. Проверьте журнал; возможно, уже запущен другой winws.".into());
        }
        self.winws = Some(process);
        self.profile = Some(name.into());
        self.intended = Some(name.into());
        Ok(())
    }
    pub fn start_telegram(&mut self) -> Result<()> {
        if self.telegram.is_some() {
            return Ok(());
        }
        let data = self.root.join("tg-ws-proxy/TgWsProxy_data");
        fs::create_dir_all(&data)?;
        let config_path = data.join("config.json");
        if !config_path.exists() {
            let mut secret = [0u8; 16];
            use windows_sys::Win32::Security::Cryptography::{
                BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
            };
            if unsafe {
                BCryptGenRandom(
                    std::ptr::null_mut(),
                    secret.as_mut_ptr(),
                    16,
                    BCRYPT_USE_SYSTEM_PREFERRED_RNG,
                )
            } < 0
            {
                return Err("Не удалось создать секрет Telegram".into());
            }
            let value = json!({"host":"127.0.0.1","port":1443,"secret":secret.iter().map(|b|format!("{b:02x}")).collect::<String>(),"dc_ip":["2:149.154.167.220","4:149.154.167.220"],"cfproxy":true,"check_updates":false,"buf_kb":256,"pool_size":4,"log_max_mb":5});
            atomic_write(&config_path, &serde_json::to_vec_pretty(&value)?)?;
        }
        let config: Value = serde_json::from_slice(&fs::read(&config_path)?)?;
        let args = telegram_args(&config, &data)?;
        let port = config["port"].as_u64().unwrap_or(1443) as u16;
        let listen = format!("127.0.0.1:{port}").parse()?;
        if std::net::TcpStream::connect_timeout(&listen, Duration::from_millis(200)).is_ok() {
            return Err(format!("Порт {port} уже занят. Чужой процесс не остановлен.").into());
        }
        let name = "TgWsProxy_engine_windows.exe";
        let installed = self.root.join("tg-ws-proxy").join(name);
        let exe = if installed.exists() {
            installed
        } else {
            self.bundle.join("bundled/tg-ws-proxy").join(name)
        };
        if !exe.is_file() {
            return Err(
                "Не найден Telegram-движок. Используйте полную поставку с bundled/tg-ws-proxy."
                    .into(),
            );
        }
        let mut cmd = Command::new(exe);
        cmd.args(args).current_dir(&data);
        let mut process = ManagedChild::spawn(cmd, &self.root.join("logs/telegram-engine.log"))?;
        for _ in 0..60 {
            if !process.running()? {
                return Err("Telegram-движок завершился. Откройте журнал.".into());
            }
            if std::net::TcpStream::connect_timeout(&listen, Duration::from_millis(100)).is_ok() {
                self.telegram = Some(process);
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("Telegram-прокси не открыл порт за 12 секунд".into())
    }
    pub fn stop_telegram(&mut self) {
        self.telegram = None;
    }
    pub fn telegram_url(&self) -> Result<String> {
        let v: Value = serde_json::from_slice(&fs::read(
            self.root.join("tg-ws-proxy/TgWsProxy_data/config.json"),
        )?)?;
        telegram_args(&v, &self.root)?;
        let mut url = reqwest::Url::parse("tg://proxy")?;
        let host = v["host"].as_str().unwrap_or("127.0.0.1");
        url.query_pairs_mut()
            .append_pair("server", if host == "0.0.0.0" { "127.0.0.1" } else { host })
            .append_pair("port", &v["port"].as_u64().unwrap_or(1443).to_string())
            .append_pair(
                "secret",
                &format!("dd{}", v["secret"].as_str().unwrap_or_default()),
            );
        Ok(url.into())
    }
    pub fn tick(&mut self) -> Result<Option<String>> {
        if let Some(p) = self.telegram.as_mut()
            && !p.running()?
        {
            self.telegram = None;
            return Ok(Some(
                "Telegram-прокси неожиданно завершился; см. журнал".into(),
            ));
        }
        if let Some(p) = self.winws.as_mut() {
            if p.running()? {
                return Ok(None);
            }
            self.winws = None;
            self.profile = None;
            self.restart_at = Some(Instant::now() + Duration::from_secs(2));
            return Ok(Some("winws неожиданно завершился; см. журнал".into()));
        }
        if self.restart_at.is_some_and(|t| Instant::now() >= t) {
            self.restart_at = None;
            let config = ConfigStore::new(&self.root).load()?;
            if config["WinwsWatchdogEnabled"] != true || config["WinwsAutoRestart"] != true {
                self.intended = None;
                return Ok(None);
            }
            self.attempts
                .retain(|t| t.elapsed() < Duration::from_secs(300));
            if self.attempts.len() >= 3 {
                self.intended = None;
                return Ok(Some(
                    "Автоперезапуск остановлен: 3 попытки за 5 минут".into(),
                ));
            }
            if let Some(name) = self.intended.clone() {
                self.attempts.push_back(Instant::now());
                if let Err(e) = self.start(&name) {
                    self.intended = Some(name);
                    self.restart_at = Some(Instant::now() + Duration::from_secs(3));
                    return Ok(Some(format!("Автоперезапуск: {e}")));
                }
                return Ok(Some("winws восстановлен".into()));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "child-process fixture, invoked only by the ownership test"]
    fn sleeper() {
        std::thread::sleep(Duration::from_secs(30));
    }

    #[test]
    fn dropping_job_stops_only_its_child_and_leaves_same_named_foreign_process_alive() {
        let exe = std::env::current_exe().unwrap();
        let make = || {
            let mut command = Command::new(&exe);
            command.args(["--ignored", "--exact", "engine::tests::sleeper"]);
            command
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            command
        };
        let mut foreign = make().spawn().unwrap();
        let dir =
            std::env::temp_dir().join(format!("ownzapret-job-test-{}", crate::config::unique()));
        let mut managed = ManagedChild::spawn(make(), &dir.join("child.log")).unwrap();
        assert!(managed.running().unwrap());
        let start = Instant::now();
        drop(managed);
        let elapsed = start.elapsed();
        let foreign_alive = foreign.try_wait().unwrap().is_none();
        let _ = foreign.kill();
        let _ = foreign.wait();
        let _ = fs::remove_dir_all(dir);
        assert!(
            elapsed < Duration::from_secs(5),
            "owned child was not promptly stopped"
        );
        assert!(foreign_alive, "a process outside our job was stopped");
    }
}
