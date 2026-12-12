use ownzapret::{
    Result,
    config::{self, ConfigStore, atomic_write},
    diagnostics,
    engine::{Runtime, is_admin},
    lists, profiles, update,
};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};

/// Действия, отправляемые из UI в worker-поток для выполнения.
///
/// Каждое действие соответствует конкретной операции в приложении:
/// - [`Action::Toggle`]: включение/выключение обхода с выбранным профилем
/// - [`Action::Stop`]: остановка обхода
/// - [`Action::Diagnose`]: запуск диагностики доступности целей
/// - [`Action::Best`]: подбор оптимального профиля на основе диагностики
/// - [`Action::Update`]: обновление Flowseal с проверкой SHA-256
pub enum Action {
    /// Включить/выключить обход с указанным профилем
    Toggle(String),
    /// Остановить запущенный обход
    #[allow(dead_code)]
    Stop,
    /// Включить Telegram прокси
    Telegram,
    /// Открыть Telegram в браузере
    OpenTelegram,
    /// Запустить диагностику доступности целей
    Diagnose,
    /// Подобрать оптимальный профиль на основе диагностики
    Best,
    /// Автоматически исправить проблемы с доступом
    Fix,
    /// Обновить Flowseal до последней версии
    Update,
    /// Обновить системный hosts файл
    Hosts,
    /// Кнопка появится снова вместе с автообновлением приложения.
    #[allow(dead_code)]
    AppUpdate,
    /// Перезапустить приложение с правами администратора
    RestartAsAdmin,
    /// Сохранить настройки в конфигурацию
    Save {
        domains: String,
        targets: String,
        game: bool,
        auto: bool,
        extended: bool,
        watchdog: bool,
        restart: bool,
    },
    /// Завершить работу приложения
    #[allow(dead_code)]
    Quit,
}

/// События, отправляемые из worker-потока в UI для отображения состояния.
///
/// Каждое событие представляет собой результат выполнения действия:
/// - [`Event::Log`]: сообщение для журнала с цветовой индикацией
/// - [`Event::Status`]: текущий статус приложения
/// - [`Event::Busy`]: индикатор занятости (выполняется ли долгая операция)
/// - [`Event::Ready`]: готовность к работе с загруженными профилями и конфигурацией
pub enum Event {
    Log(String),
    #[allow(dead_code)]
    Status(String),
    Busy(bool),
    Ready {
        profiles: Vec<String>,
        #[allow(dead_code)]
        config: Value,
        #[allow(dead_code)]
        domains: String,
    },
    State {
        active: bool,
        telegram: bool,
        profile: Option<String>,
    },
    #[allow(dead_code)]
    UpdateAvailable(Option<String>),
}

pub fn log(root: &Path, line: &str) {
    let dir = root.join("logs");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("ownzapret.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 1024 * 1024) {
        let _ = fs::rename(&path, dir.join("ownzapret.previous.log"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            f,
            "{} {line}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
    }
}

pub fn shell(target: &str) -> Result<()> {
    let wide: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let ret = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if ret as isize <= 32 {
        return Err("Не удалось открыть ссылку или папку".into());
    }
    Ok(())
}

pub fn data_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("OwnZapret")
}

fn ready(runtime: &Runtime, tx: &Sender<Event>) -> Result<()> {
    let config = ConfigStore::new(&runtime.root).load()?;
    let profiles = profiles::discover(&runtime.root, &config)?;
    let domains = fs::read_to_string(runtime.root.join("zapret/lists/list-general-user.txt"))
        .unwrap_or_default();
    let _ = tx.send(Event::Ready {
        profiles,
        config,
        domains,
    });
    Ok(())
}

fn hosts(root: &Path, cancel: &AtomicBool) -> Result<String> {
    if !is_admin() {
        return Err("Для изменения hosts нужны права администратора".into());
    }
    let data = update::download(
        "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/hosts",
        2 * 1024 * 1024,
        cancel,
    )?;
    let remote = String::from_utf8(data)?;
    let system = std::env::var_os("SystemRoot").ok_or("Не найден SystemRoot")?;
    let path = PathBuf::from(system).join("System32/drivers/etc/hosts");
    let current = fs::read_to_string(&path)?;
    let next = lists::merge_hosts(&current, &remote)?;
    update::check_cancel(cancel)?;
    let backup = root
        .join("backups")
        .join(format!("hosts-{}.txt", config::unique()));
    atomic_write(&backup, current.as_bytes())?;
    atomic_write(&path, next.as_bytes())?;
    Ok("Hosts обновлён; исходный файл сохранён в backups".into())
}

fn app_update(root: &Path, cancel: &AtomicBool, report: &dyn Fn(String)) -> Result<String> {
    let config = ConfigStore::new(root).load()?;
    let repo = config["AppGitHubRepo"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("Укажите GitHub-репозиторий приложения в настройках: владелец/репозиторий")?
        .trim();
    let parts: Vec<_> = repo.split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|p| {
            p.is_empty()
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
    {
        return Err("Нужен репозиторий в формате владелец/имя".into());
    }
    let data = update::download(
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        2 * 1024 * 1024,
        cancel,
    )?;
    let release: Value = serde_json::from_slice(&data)?;
    let tag = release["tag_name"].as_str().ok_or("Нет версии релиза")?;
    if !update::is_newer(env!("CARGO_PKG_VERSION"), tag) {
        return Ok("Приложение уже актуально".into());
    }
    let asset = release["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|v| {
                v["name"]
                    .as_str()
                    .is_some_and(|n| n.to_ascii_lowercase().contains("rust") && n.ends_with(".zip"))
            })
        })
        .ok_or("В релизе нет ZIP Rust-версии; установка другой платформы запрещена")?;
    let digest = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .ok_or("Нет SHA-256 у релиза")?;
    report(format!("Загрузка приложения {tag}…"));
    let data = update::download(
        asset["browser_download_url"].as_str().ok_or("Нет URL")?,
        150 * 1024 * 1024,
        cancel,
    )?;
    use sha2::{Digest, Sha256};
    if format!("{:x}", Sha256::digest(&data)) != digest.to_ascii_lowercase() {
        return Err("Неверная контрольная сумма приложения".into());
    }
    let dest = root
        .join("downloads")
        .join(format!("OwnZapret-Rust-{}.zip", config::unique()));
    atomic_write(&dest, &data)?;
    shell(dest.parent().unwrap().to_string_lossy().as_ref())?;
    Ok(format!(
        "Версия {tag} скачана. Распакуйте ZIP в отдельную папку и запустите ownzapret.exe."
    ))
}

pub fn spawn(
    root: PathBuf,
    bundle: PathBuf,
    offline: bool,
) -> (Sender<Action>, Receiver<Event>, Arc<AtomicBool>) {
    let (tx, rx) = mpsc::channel();
    let (events_tx, events_rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = cancel.clone();
    std::thread::spawn(move || {
        let mut rt = Runtime::new(root.clone(), bundle);
        let report = |text: String| {
            log(&root, &text);
            let _ = events_tx.send(Event::Log(text.clone()));
            let _ = events_tx.send(Event::Status(text));
        };
        let _ = events_tx.send(Event::Busy(true));
        let init = (|| -> Result<()> {
            ConfigStore::new(&root).load()?;
            rt.bootstrap()?;
            ready(&rt, &events_tx)
        })();
        match init {
            Ok(()) => report("Готово. Выберите профиль и включите обход.".into()),
            Err(e) => {
                report(format!("Инициализация: {e}"));
                if let Err(e) = ready(&rt, &events_tx) {
                    report(e.to_string());
                }
            }
        }
        let _ = events_tx.send(Event::Busy(false));
        // Startup update check runs on the worker thread; installation happens only on user action.
        let mut startup_check = !offline
            && ConfigStore::new(&root)
                .load()
                .is_ok_and(|v| v["FlowsealAutoUpdateCheck"] == true);
        loop {
            if startup_check {
                startup_check = false;
                match update::latest_tag(&root, &worker_cancel) {
                    Ok(Some(tag)) => {
                        report(format!("Доступно обновление Flowseal {tag}."));
                        let _ = events_tx.send(Event::UpdateAvailable(Some(tag)));
                    }
                    Ok(None) => {}
                    Err(e) => report(format!("Проверка обновлений Flowseal: {e}")),
                }
            }
            let action = match rx.recv_timeout(Duration::from_millis(300)) {
                Ok(a) => Some(a),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            };
            if let Some(action) = action {
                if matches!(action, Action::Quit) {
                    rt.stop();
                    rt.stop_telegram();
                    break;
                }
                worker_cancel.store(false, Ordering::Relaxed);
                let _ = events_tx.send(Event::Busy(true));
                let result = (|| -> Result<String> {
                    match action {
                        Action::Toggle(name) => {
                            if rt.profile.as_deref() == Some(&name) && rt.active() {
                                rt.stop();
                                return Ok("Обход выключен".into());
                            }
                            rt.start(&name)?;
                            ConfigStore::new(&root)
                                .update(|v| v["SelectedProfile"] = json!(name))?;
                            Ok(format!("Включён {name}"))
                        }
                        Action::Stop => {
                            rt.stop();
                            Ok("Обход выключен".into())
                        }
                        Action::RestartAsAdmin => {
                            // Relaunch the app with elevated privileges
                            let exe = std::env::current_exe()?;
                            let args: Vec<String> = std::env::args().skip(1).collect();
                            
                            unsafe {
                                use windows_sys::Win32::UI::Shell::ShellExecuteW;
                                
                                let verb: Vec<u16> = "runas".encode_utf16().chain(std::iter::once(0)).collect();
                                let params: Vec<u16> = args.join(" ").encode_utf16().chain(std::iter::once(0)).collect();
                                let dir: Vec<u16> = exe.parent().unwrap().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
                                let file: Vec<u16> = exe.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
                                
                                let result = ShellExecuteW(
                                    std::ptr::null_mut(),
                                    verb.as_ptr(),
                                    file.as_ptr(),
                                    params.as_ptr(),
                                    dir.as_ptr(),
                                    1, // SW_SHOWNORMAL
                                );
                                
                                if (result as usize) <= 32 {
                                    return Err("Не удалось запустить с правами администратора".into());
                                }
                            }
                            
                            // Signal the worker to stop and exit the current process
                            worker_cancel.store(true, Ordering::SeqCst);
                            std::process::exit(0);
                        }
                        Action::Telegram => {
                            if rt.telegram_active() {
                                rt.stop_telegram();
                                Ok("Telegram-прокси выключен".into())
                            } else {
                                rt.start_telegram()?;
                                Ok("Telegram-прокси включён".into())
                            }
                        }
                        Action::OpenTelegram => {
                            shell(&rt.telegram_url()?)?;
                            Ok("Ссылка прокси открыта в Telegram".into())
                        }
                        Action::Diagnose => {
                            report("Диагностика TCP / HTTP / CDN / DNS…".into());
                            let config = ConfigStore::new(&root).load()?;
                            let rows = diagnostics::check_all(
                                &diagnostics::targets(
                                    &config,
                                    config["UseExtendedTestTargets"] == true,
                                ),
                                true,
                                &worker_cancel,
                                &report,
                            )?;
                            Ok(format!(
                                "Диагностика завершена: доступны {}/{} целей",
                                rows.iter().filter(|r| r.ok()).count(),
                                rows.len()
                            ))
                        }
                        Action::Best => diagnostics::best(&mut rt, &worker_cancel, &report),
                        Action::Fix => {
                            if !is_admin() {
                                return Err("Для починки нужны права администратора".into());
                            }
                            profiles::prepare(&root)?;
                            let ips = root.join("zapret/lists/ipset-all.txt");
                            if fs::metadata(&ips).map_or(true, |m| m.len() < 10000) {
                                let data = update::download(
                                    "https://raw.githubusercontent.com/Flowseal/zapret-discord-youtube/refs/heads/main/.service/ipset-service.txt",
                                    10 * 1024 * 1024,
                                    &worker_cancel,
                                )?;
                                if data.len() < 10000 {
                                    return Err("Скачанный ipset слишком мал".into());
                                }
                                atomic_write(&ips, &data)?;
                                atomic_write(&ips.with_extension("txt.backup"), &data)?;
                            }
                            match hosts(&root, &worker_cancel) {
                                Ok(s) => report(s),
                                Err(e) => report(format!("Hosts: {e}")),
                            }
                            diagnostics::best(&mut rt, &worker_cancel, &report)
                        }
                        Action::Update => {
                            if rt.active() {
                                return Err("Выключите обход перед обновлением Flowseal".into());
                            }
                            let result = update::flowseal(&root, &worker_cancel, &report);
                            if result.is_ok() {
                                let _ = events_tx.send(Event::UpdateAvailable(None));
                            }
                            ready(&rt, &events_tx)?;
                            result
                        }
                        Action::Hosts => hosts(&root, &worker_cancel),
                        Action::AppUpdate => app_update(&root, &worker_cancel, &report),
                        Action::Save {
                            domains,
                            targets,
                            game,
                            auto,
                            extended,
                            watchdog,
                            restart,
                        } => {
                            ConfigStore::new(&root).load()?;
                            let domains = lists::normalize_domains(&domains)?;
                            let targets = lists::parse_targets(&targets)?;
                            let utils = root.join("zapret/utils");
                            fs::create_dir_all(&utils)?;
                            atomic_write(
                                &root.join("zapret/lists/list-general-user.txt"),
                                domains.as_bytes(),
                            )?;
                            for (name, enabled, text) in [
                                ("game_filter.enabled", game, "udp"),
                                ("check_updates.enabled", auto, "ENABLED"),
                            ] {
                                let path = utils.join(name);
                                if enabled {
                                    if !path.exists() {
                                        atomic_write(&path, text.as_bytes())?;
                                    }
                                } else if path.exists() {
                                    fs::remove_file(path)?;
                                }
                            }
                            ConfigStore::new(&root).update(|v| {
                                v["PingTargets"] = targets;
                                v["GameModeEnabled"] = json!(game);
                                v["FlowsealAutoUpdateCheck"] = json!(auto);
                                v["UseExtendedTestTargets"] = json!(extended);
                                v["WinwsWatchdogEnabled"] = json!(watchdog);
                                v["WinwsAutoRestart"] = json!(restart);
                            })?;
                            if let Some(name) = rt.profile.clone() {
                                rt.start(&name)?;
                            }
                            ready(&rt, &events_tx)?;
                            Ok("Настройки и списки сохранены".into())
                        }
                        Action::Quit => unreachable!(),
                    }
                })();
                match result {
                    Ok(text) => report(text),
                    Err(e) => report(format!("Ошибка: {e}")),
                }
                let _ = events_tx.send(Event::State {
                    active: rt.active(),
                    telegram: rt.telegram_active(),
                    profile: rt.profile.clone(),
                });
                let _ = events_tx.send(Event::Busy(false));
            } else {
                match rt.tick() {
                    Ok(Some(text)) => {
                        report(text);
                        let _ = events_tx.send(Event::State {
                            active: rt.active(),
                            telegram: rt.telegram_active(),
                            profile: rt.profile.clone(),
                        });
                    }
                    Err(e) => report(format!("Мониторинг: {e}")),
                    _ => {}
                }
            }
        }
    });
    (tx, events_rx, cancel)
}
