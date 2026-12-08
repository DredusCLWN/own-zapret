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
    if !stage.join("bin/winws.exe").is_file() || !stage.join("lists").is_dir() {
        return Err("В обновлении отсутствуют bin/winws.exe или lists".into());
    }
    let previous = live.with_file_name("zapret.previous");
    if previous.exists() {
        fs::remove_dir_all(&previous)?;
    }
    let had_live = live.exists();
    if had_live {
        fs::rename(live, &previous)?;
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
        let path = dest.join(safe_relative(entry.name())?);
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
        && root.join("zapret/bin/winws.exe").exists()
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
        let source = if extracted.join("bin/winws.exe").exists() {
            extracted.clone()
        } else {
            fs::read_dir(&extracted)?
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .find(|p| p.join("bin/winws.exe").is_file())
                .ok_or("В архиве не найден winws")?
        };
        let stage = work.join("stage");
        let live = root.join("zapret");
        if live.exists() {
            copy_tree(&live, &stage)?;
        }
        copy_tree(&source, &stage)?;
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
        report("Установка с резервной копией…".into());
        install_tree(&stage, &live)?;
        if let Err(e) = store.update(|v| v["LastFlowsealVersion"] = Value::String(tag.to_owned())) {
            let failed = work.join("failed");
            fs::rename(&live, &failed)?;
            fs::rename(root.join("zapret.previous"), &live)?;
            return Err(e);
        }
        crate::profiles::prepare(root)?;
        Ok(format!("Flowseal {tag} установлен"))
    })();
    let _ = fs::remove_dir_all(&work);
    result
}
