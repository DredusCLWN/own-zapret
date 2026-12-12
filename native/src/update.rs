use crate::Result;
use reqwest::{Url, blocking::Client};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (
        semver::Version::parse(current.trim_start_matches(['v', 'V'])),
        semver::Version::parse(latest.trim_start_matches(['v', 'V'])),
    ) {
        (Ok(a), Ok(b)) => b.pre.is_empty() && b > a,
        _ => false,
    }
}

/// Лёгкая проверка: есть ли в GitHub релиз строго новее установленного.
/// Скачивание архива не выполняет — только читает тег releases/latest.
pub fn latest_tag(root: &Path, cancel: &AtomicBool) -> Result<Option<String>> {
    let current = crate::config::ConfigStore::new(root).load()?["LastFlowsealVersion"]
        .as_str()
        .unwrap_or("0.0.0")
        .to_owned();
    let bytes = download(
        "https://api.github.com/repos/Flowseal/zapret-discord-youtube/releases/latest",
        2 * 1024 * 1024,
        cancel,
    )?;
    let release: Value = serde_json::from_slice(&bytes)?;
    let tag = release["tag_name"].as_str().ok_or("Нет версии релиза")?;
    Ok(is_newer(&current, tag).then(|| tag.to_owned()))
}

pub fn safe_relative(name: &str) -> Result<PathBuf> {
    let name = name.replace('\\', "/");
    if name.is_empty() || name.starts_with('/') {
        return Err("Абсолютный или пустой путь в архиве".into());
    }
    let mut path = PathBuf::new();
    for part in name.trim_end_matches('/').split('/') {
        let stem = part
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.contains([':', '\0'])
            || part.ends_with(['.', ' '])
            || ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit())
        {
            return Err(format!("Небезопасный путь в архиве: {name}").into());
        }
        path.push(part);
    }
    Ok(path)
}

pub fn install_tree(stage: &Path, live: &Path) -> Result<()> {
    if !has_winws(stage) || !stage.join("lists").is_dir() {
        return Err("В обновлении отсутствуют bin/winws.exe или lists".into());
    }
    let previous = live.with_file_name("zapret.previous");
    if previous.exists() {
        if let Err(e) = fs::remove_dir_all(&previous) {
            // Служба WinDivert может удерживать WinDivert64.sys: удаление
            // невозможно, но переименование работает. Убираем старое дерево
            // в сторону, вычистим best-effort позже (sweep_old_trees).
            let trash = live.with_file_name(format!("zapret.old-{}", crate::config::unique()));
            fs::rename(&previous, &trash)?;
            eprintln!("step: previous moved to trash ({e})");
        } else {
            eprintln!("step: previous removed");
        }
    }
    let had_live = live.exists();
    if had_live {
        fs::rename(live, &previous)?;
        eprintln!("step: live moved to previous");
    }
    if let Err(e) = fs::rename(stage, live) {
        if had_live {
            fs::rename(&previous, live).map_err(|rollback| {
                format!(
                    "Обновление: {e}; откат: {rollback}. Данные: {}",
                    previous.display()
                )
            })?;
        }
        return Err(e.into());
    }
    Ok(())
}

pub fn trusted_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none_or(|p| p == 443)
        && url.host_str().is_some_and(|h| {
            [
                "github.com",
                "api.github.com",
                "raw.githubusercontent.com",
                "objects.githubusercontent.com",
                "release-assets.githubusercontent.com",
            ]
            .contains(&h)
        })
}

pub fn client(trusted: bool, timeout: u64) -> Result<Client> {
    let redirect = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 8 {
            attempt.error("Слишком много перенаправлений")
        } else if trusted && !trusted_url(attempt.url()) {
            attempt.error("Недоверенное перенаправление загрузки")
        } else {
            attempt.follow()
        }
    });
    Ok(Client::builder()
        .user_agent("OwnZapret/0.3.0")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(timeout))
        .redirect(redirect)
        .build()?)
}

pub fn download(url: &str, limit: usize, cancel: &AtomicBool) -> Result<Vec<u8>> {
    if !trusted_url(&Url::parse(url)?) {
        return Err("Недоверенный адрес загрузки".into());
    }
    let mut response = client(true, 120)?.get(url).send()?.error_for_status()?;
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err("Файл превышает допустимый размер".into());
    }
    let mut data = Vec::new();
    let mut buf = [0u8; 32768];
    loop {
        check_cancel(cancel)?;
        let n = response.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if data.len() + n > limit {
            return Err("Превышен предел загрузки".into());
        }
        data.extend_from_slice(&buf[..n]);
    }
    Ok(data)
}
pub fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err("Операция отменена".into())
    } else {
        Ok(())
    }
}

pub fn copy_tree(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source)? {
        let e = entry?;
        let ty = e.file_type()?;
        if ty.is_symlink() {
            return Err("Символическая ссылка в дереве обновления".into());
        }
        if ty.is_dir() {
            copy_tree(&e.path(), &dest.join(e.file_name()))?;
        } else {
            fs::copy(e.path(), dest.join(e.file_name()))?;
        }
    }
    Ok(())
}

pub fn extract(data: &[u8], dest: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))?;
    if zip.len() > 5000 {
        return Err("Слишком много файлов в архиве".into());
    }
    // Некоторые релизы (например Flowseal 2.0.0) упакованы в одну верхнюю папку:
    // срезаем её, чтобы bin/ и lists/ легли в корень обновления.
    let prefix = common_top_dir(&mut zip)?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        check_cancel(cancel)?;
        let mut entry = zip.by_index(i)?;
        total = total
            .checked_add(entry.size())
            .ok_or("Переполнение размера архива")?;
        if total > 300 * 1024 * 1024 || entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
        {
            return Err("Архив слишком большой или содержит ссылки".into());
        }
        let name = entry.name();
        let relative = prefix
            .as_deref()
            .and_then(|p| name.strip_prefix(p))
            .unwrap_or(name);
        if relative.is_empty() {
            continue; // Запись самого корневого каталога архива.
        }
        let path = dest.join(safe_relative(relative)?);
        if entry.is_dir() {
            fs::create_dir_all(path)?;
            continue;
        }
        fs::create_dir_all(path.parent().ok_or("Нет папки файла")?)?;
        let mut out = fs::File::create(path)?;
        let n = std::io::copy(&mut (&mut entry).take(300 * 1024 * 1024 + 1), &mut out)?;
        if n > 300 * 1024 * 1024 {
            return Err("Превышен предел распаковки".into());
        }
        out.flush()?;
    }
    Ok(())
}

/// Если все записи архива начинаются с одного верхнего каталога — возвращает его с «/».
fn common_top_dir(zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>) -> Result<Option<String>> {
    let mut first: Option<String> = None;
    for i in 0..zip.len() {
        let head = zip
            .by_index(i)?
            .name()
            .split('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        match &first {
            None => first = Some(head),
            Some(f) if *f != head => return Ok(None),
            _ => {}
        }
    }
    Ok(first
        .filter(|h| !h.is_empty() && h != ".")
        .map(|h| format!("{h}/")))
}

/// Удаляет остатки старых деревьев (`zapret.old-*`), которые не удалось
/// удалить сразу из-за удерживаемых драйвером файлов. Ошибки игнорируются.
pub fn sweep_old_trees(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name();
        let Some(prefix) = name.to_str().map(|s| s.starts_with("zapret.old-")) else {
            continue;
        };
        if prefix {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Движок в релизах называется по-разному: winws.exe (≤1.x) и winws2.exe (2.x).
pub fn has_winws(dir: &Path) -> bool {
    dir.join("bin/winws.exe").is_file() || dir.join("bin/winws2.exe").is_file()
}

/// Выбирает бинарник winws, который реально вызывает BAT: winws2.exe —
/// текущий lua-движок (2.x), winws.exe — легаси (≤1.x). Если указанный в
/// BAT файл отсутствует в дереве, fallback: сначала winws2.exe, затем
/// winws.exe.
pub fn winws_bin(dir: &Path, bat: &str) -> Option<std::path::PathBuf> {
    let bin = dir.join("bin");
    if let Some(name) = crate::profiles::winws_name(bat) {
        let p = bin.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    let second = bin.join("winws2.exe");
    if second.is_file() {
        return Some(second);
    }
    let first = bin.join("winws.exe");
    if first.is_file() {
        return Some(first);
    }
    None
}

pub fn flowseal(root: &Path, cancel: &AtomicBool, report: &dyn Fn(String)) -> Result<String> {
    let store = crate::config::ConfigStore::new(root);
    let config = store.load()?;
    report("Проверка релиза Flowseal…".into());
    let bytes = download(
        "https://api.github.com/repos/Flowseal/zapret-discord-youtube/releases/latest",
        2 * 1024 * 1024,
        cancel,
    )?;
    let release: Value = serde_json::from_slice(&bytes)?;
    let tag = release["tag_name"].as_str().ok_or("Нет версии релиза")?;
    if config["LastFlowsealVersion"].as_str() == Some(tag)
        && has_winws(&root.join("zapret"))
    {
        return Ok("Flowseal уже актуален".into());
    }
    let asset = release["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|v| {
                v["name"]
                    .as_str()
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".zip"))
            })
        })
        .ok_or("Нет ZIP в релизе")?;
    // Refuse executable updates without a release digest rather than confusing size with authenticity.
    let digest = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .ok_or("GitHub не предоставил SHA-256 для архива; обновление не установлено")?;
    report(format!("Загрузка Flowseal {tag}…"));
    let data = download(
        asset["browser_download_url"]
            .as_str()
            .ok_or("Нет URL архива")?,
        100 * 1024 * 1024,
        cancel,
    )?;
    let actual = format!("{:x}", Sha256::digest(&data));
    if !actual.eq_ignore_ascii_case(digest) {
        return Err("SHA-256 архива не совпал с данными релиза".into());
    }
    let work = root.join(format!(".update-{}", crate::config::unique()));
    let result = (|| -> Result<String> {
        let extracted = work.join("extract");
        extract(&data, &extracted, cancel)?;
        eprintln!("step: extracted");
        let source = if has_winws(&extracted) {
            extracted.clone()
        } else {
            fs::read_dir(&extracted)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .find(|p| has_winws(p))
                .ok_or("В архиве не найден winws")?
        };
        let stage = work.join("stage");
        let live = root.join("zapret");
        eprintln!("step: source={}", source.display());
        if live.exists() {
            copy_tree(&live, &stage)?;
        }
        eprintln!("step: copied live");
        copy_tree(&source, &stage)?;
        eprintln!("step: copied source");
        // 2.x заменил winws.exe на winws2.exe: старый бинарник не должен
        // оставаться в дереве и перебивать выбор winws_bin.
        if stage.join("bin/winws2.exe").is_file() && !source.join("bin/winws.exe").is_file() {
            let _ = fs::remove_file(stage.join("bin/winws.exe"));
        }
        // Carry forward user edits from the original tree, not the staged vendor tree.
        for name in [
            "list-general.txt",
            "list-general-user.txt",
            "list-exclude-user.txt",
            "ipset-exclude-user.txt",
        ] {
            let old = live.join("lists").join(name);
            if old.exists() {
                fs::copy(old, stage.join("lists").join(name))?;
            }
        }
        if let Some(names) = config["UserGeneratedBats"].as_array() {
            for name in names.iter().filter_map(Value::as_str) {
                let relative = safe_relative(name)?;
                if relative.components().count() != 1 {
                    return Err("Неверное имя пользовательского профиля".into());
                }
                if live.join(&relative).exists() {
                    fs::copy(live.join(&relative), stage.join(relative))?;
                }
            }
        }
        for name in ["game_filter.enabled", "check_updates.enabled"] {
            let old = live.join("utils").join(name);
            let next = stage.join("utils").join(name);
            if old.exists() {
                fs::create_dir_all(next.parent().unwrap())?;
                fs::copy(old, next)?;
            } else if next.exists() {
                fs::remove_file(next)?;
            }
        }
        check_cancel(cancel)?;
        eprintln!("step: pre-install");
        report("Установка с резервной копией…".into());
        install_tree(&stage, &live)?;
        eprintln!("step: installed");
        sweep_old_trees(root);
        if let Err(e) = store.update(|v| v["LastFlowsealVersion"] = Value::String(tag.to_owned())) {
            let failed = work.join("failed");
            fs::rename(&live, &failed)?;
            fs::rename(root.join("zapret.previous"), &live)?;
            return Err(e);
        }
        crate::profiles::prepare(root)?;
        eprintln!("step: prepared");
        Ok(format!("Flowseal {tag} установлен"))
    })();
    let _ = fs::remove_dir_all(&work);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts: zip::write::SimpleFileOptions = Default::default();
            for (name, data) in entries {
                if name.ends_with('/') {
                    w.add_directory(*name, opts).unwrap();
                } else {
                    w.start_file(*name, opts).unwrap();
                    w.write_all(data).unwrap();
                }
            }
            w.finish().unwrap();
        }
        buf
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn sweep_old_trees_removes_only_trash_directories() {
        let root = temp_dir("oz-sweep-test");
        fs::create_dir_all(root.join("zapret.old-1")).unwrap();
        fs::write(root.join("zapret.old-1/f.txt"), b"x").unwrap();
        fs::create_dir_all(root.join("zapret.old-2")).unwrap();
        fs::create_dir_all(root.join("zapret")).unwrap();
        fs::write(root.join("zapret/keep.txt"), b"k").unwrap();
        sweep_old_trees(&root);
        assert!(!root.join("zapret.old-1").exists());
        assert!(!root.join("zapret.old-2").exists());
        assert!(root.join("zapret/keep.txt").is_file());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn extract_strips_single_top_level_folder() {
        let data = make_zip(&[
            ("top/", b""),
            ("top/bin/winws.exe", b"exe"),
            ("top/lists/a.txt", b"a"),
        ]);
        let dir = temp_dir("oz-extract-prefix-test");
        extract(&data, &dir, &AtomicBool::new(false)).unwrap();
        assert!(dir.join("bin/winws.exe").is_file());
        assert!(dir.join("lists/a.txt").is_file());
        assert!(!dir.join("top").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_keeps_flat_layout() {
        let data = make_zip(&[("bin/winws2.exe", b"exe"), ("lists/a.txt", b"a")]);
        let dir = temp_dir("oz-extract-flat-test");
        extract(&data, &dir, &AtomicBool::new(false)).unwrap();
        assert!(has_winws(&dir));
        assert!(dir.join("bin/winws2.exe").is_file());
        assert!(dir.join("lists/a.txt").is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
