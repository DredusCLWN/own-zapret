use crate::Result;
use std::{fs, path::Path};

/// Подстановки для BAT-команды winws. Значения должны совпадать с теми,
/// что вычисляет service.bat (BIN/LISTS/LUA/GameFilter*/YoutubeWS*).
/// Структура для подстановки переменных в BAT-команды winws.
///
/// Содержит все переменные, которые используются в BAT-файлах Flowseal:
/// - [`bin`](Self::bin): путь к исполняемому файлу winws.exe или winws2.exe
/// - [`lists`](Self::lists): путь к списку доменов для обхода
/// - [`lua`](Self::lua): путь к Lua-скрипту для продвинутой фильтрации
/// - [`tcp`](Self::tcp) и [`udp`](Self::udp): параметры для TCP и UDP трафика
/// - [`youtube_options`](Self::youtube_options) и [`youtube_profile`](Self::youtube_profile): настройки для YouTube
pub struct BatVars<'a> {
    pub bin: &'a str,
    pub lists: &'a str,
    pub lua: &'a str,
    pub tcp: &'a str,
    pub udp: &'a str,
    pub youtube_options: &'a str,
    pub youtube_profile: &'a str,
}

/// Извлекает аргументы для winws из BAT-файла с базовыми переменными.
///
/// Эта функция является упрощённой версией [`arguments_with`](Self::arguments_with)
/// и использует только основные переменные (bin, lists, tcp, udp).
///
/// # Arguments
///
/// * `text` - содержимое BAT-файла
/// * `bin` - путь к исполняемому файлу winws
/// * `lists` - путь к списку доменов
/// * `tcp` - параметры для TCP трафика
/// * `udp` - параметры для UDP трафика
///
/// # Returns
///
/// Строка с аргументами для запуска winws или ошибку, если BAT-файл не содержит валидной команды.
pub fn arguments(text: &str, bin: &str, lists: &str, tcp: &str, udp: &str) -> Result<String> {
    arguments_with(
        text,
        &BatVars {
            bin,
            lists,
            lua: "",
            tcp,
            udp,
            youtube_options: "",
            youtube_profile: "",
        },
    )
}

/// Извлекает аргументы для winws из BAT-файла с полными переменными.
///
/// Эта функция парсит BAT-файл и извлекает команду вызова winws, подставляя
/// все переменные из [`BatVars`](Self::BatVars). Поддерживает переносы строк через `^`
/// и пропускает комментарии (строки, начинающиеся с `rem`, `::`, `echo`).
///
/// # Arguments
///
/// * `text` - содержимое BAT-файла
/// * `vars` - структура с переменными для подстановки
///
/// # Returns
///
/// Строка с аргументами для запуска winws или ошибку, если BAT-файл не содержит валидной команды.
pub fn arguments_with(text: &str, vars: &BatVars<'_>) -> Result<String> {
    let mut command = String::new();
    let mut found = false;
    for line in text.lines() {
        let line = line.trim();
        // Пустые строки внутри переноса "^" пропускаются — так же, как в
        // for /f service.bat, иначе захват команды обрывался бы раньше.
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if !found {
            if lower.starts_with("rem ") || lower.starts_with("::") || lower.starts_with("echo ") {
                continue;
            }
            // Релизы 2.x вызывают winws2.exe — ищем оба имени.
            let Some(i) = lower.find("winws.exe").or_else(|| lower.find("winws2.exe")) else {
                continue;
            };
            let end = lower[i..]
                .find(".exe")
                .map(|p| i + p + 4)
                .unwrap_or(i + 9);
            command.push_str(line[end..].trim_start_matches('"').trim());
            found = true;
        } else {
            command.push(' ');
            command.push_str(line);
        }
        if command.ends_with('^') {
            command.pop();
            command = command.trim_end().to_owned();
        } else {
            break;
        }
    }
    if !found {
        return Err("В BAT не найдена команда winws/winws2".into());
    }
    for (key, value) in [
        ("%bin%", vars.bin),
        ("%lists%", vars.lists),
        ("%lua%", vars.lua),
        ("%gamefiltertcp%", vars.tcp),
        ("%gamefilterudp%", vars.udp),
        ("%gamefilter%", "1024-65535"),
        ("%youtubewsoptions%", vars.youtube_options),
        ("%youtubewsprofile%", vars.youtube_profile),
    ] {
        while let Some(pos) = command.to_ascii_lowercase().find(key) {
            command.replace_range(pos..pos + key.len(), value);
        }
    }
    if command.contains('%') {
        return Err("В профиле остались неизвестные BAT-переменные".into());
    }
    Ok(command)
}

/// Какой бинарник winws (winws.exe или winws2.exe) вызывает строка winws в
/// BAT. "winws.exe" не является подстрокой "winws2.exe", поэтому winws2
/// проверяется первым. Строки-комментарии (rem/::/echo) пропускаются, как
/// в arguments_with.
pub fn winws_name(text: &str) -> Option<&'static str> {
    for line in text.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if lower.starts_with("rem ") || lower.starts_with("::") || lower.starts_with("echo ") {
            continue;
        }
        if lower.contains("winws2.exe") {
            return Some("winws2.exe");
        }
        if lower.contains("winws.exe") {
            return Some("winws.exe");
        }
    }
    None
}

/// Повторяет :youtube_ws_status из service.bat: режим берётся из
/// utils/youtube_ws.enabled (последняя корректная строка mode=...), при
/// отсутствии файла используется ws-disorder. Возвращает
/// (YoutubeWSOptions, YoutubeWSProfile); пути ..\lua\ в опциях корректны,
/// потому что winws запускается с рабочим каталогом zapret\bin.
pub fn youtube_ws(dir: &Path) -> (String, String) {
    let base_options = concat!(
        "--wf-tcp-empty=1 --ipcache-hostname=1 ",
        "--lua-init=@\"..\\lua\\wssize-compensate.lua\" ",
        "--lua-init=@\"..\\lua\\wssize-retry.lua\""
    );
    let base_profile = concat!(
        "--name=GooglevideoWS --filter-tcp=443 ",
        "--hostlist-domains=googlevideo.com --payload=all --in-range=-s1 ",
        "--lua-desync=wssize_first_retry --lua-desync=wssize_compensate ",
        "--in-range=x --lua-desync=wssize:wsize=1:scale=1 ",
        "--payload=tls_client_hello"
    );
    // Файл отсутствует -> ws-disorder (как в service.bat); файл есть, но без
    // корректной строки mode= -> disabled (findstr ничего не находит, а
    // :youtube_ws_mode disabled срабатывает первым).
    let mode = match fs::read_to_string(dir.join("utils/youtube_ws.enabled")) {
        Ok(text) => text
            .lines()
            .map(|line| line.trim().to_ascii_lowercase())
            .filter_map(|line| line.strip_prefix("mode=").map(str::to_owned))
            .rfind(|m| {
                let mut chars = m.chars();
                chars.next().is_some_and(char::is_alphabetic)
                    && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            })
            .unwrap_or_else(|| "disabled".to_owned()),
        Err(_) => "ws-disorder".to_owned(),
    };
    let (actions, extra) = match mode.as_str() {
        "disabled" => return (String::new(), String::new()),
        "ws-fake" => (
            "--lua-desync=fake:blob=gz:tcp_seq=-10000:tcp_ack=-66000:ip_id=zero:repeats=5 --lua-desync=multidisorder:pos=1,midsld:ip_id=zero",
            "--blob=gz:0x00000000",
        ),
        "ws-disorder" => ("--lua-desync=multidisorder:pos=1,midsld-1:ip_id=zero", ""),
        "ws-disorder2" => (
            "--lua-desync=multidisorder:pos=1,sld+2,midsld+2,endhost-3:ip_id=zero",
            "",
        ),
        _ => return (String::new(), String::new()),
    };
    let mut options = base_options.to_owned();
    if !extra.is_empty() {
        options.push(' ');
        options.push_str(extra);
    }
    let profile = format!("{base_profile} {actions} --new");
    (options, profile)
}

/// Обнаруживает доступные BAT-профили в папке zapret.
///
/// Функция сканирует директорию `root/zapret` и возвращает список имён BAT-файлов,
/// которые начинаются с "general" или находятся в списке пользовательских профилей
/// (`UserGeneratedBats` в конфигурации). Имена возвращаются с расширением `.bat`.
///
/// # Arguments
///
/// * `root` - корневая директория приложения (обычно `%LOCALAPPDATA%\OwnZapret`)
/// * `config` - конфигурация приложения для проверки пользовательских профилей
///
/// # Returns
///
/// Отсортированный список имён BAT-файлов или ошибку при доступе к файловой системе.
pub fn discover(root: &Path, config: &serde_json::Value) -> Result<Vec<String>> {
    let dir = root.join("zapret");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let user = config["UserGeneratedBats"].as_array().is_some_and(|a| {
            a.iter()
                .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(&name)))
        });
        if entry.file_type()?.is_file()
            && lower.ends_with(".bat")
            && (lower.starts_with("general") || user)
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

pub fn prepare(root: &Path) -> Result<()> {
    let lists = root.join("zapret/lists");
    fs::create_dir_all(&lists)?;
    for (name, text) in [
        ("ipset-exclude-user.txt", "203.0.113.113/32\r\n"),
        ("list-exclude-user.txt", "domain.example.abc\r\n"),
        (
            "list-general-user.txt",
            "soundcloud.com\r\nsndcdn.com\r\napi-v2.soundcloud.com\r\nmain.aboba-net.pages.dev\r\npages.dev\r\n",
        ),
    ] {
        let path = lists.join(name);
        if !path.exists() {
            crate::config::atomic_write(&path, text.as_bytes())?;
        }
    }
    let ipset = lists.join("ipset-all.txt");
    if fs::metadata(&ipset).map_or(true, |m| m.len() < 256)
        && lists.join("ipset-all.txt.backup").exists()
    {
        crate::config::atomic_write(&ipset, &fs::read(lists.join("ipset-all.txt.backup"))?)?;
    }
    Ok(())
}
