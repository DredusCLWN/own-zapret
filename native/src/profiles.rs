use crate::Result;
use std::{fs, path::Path};

pub fn arguments(text: &str, bin: &str, lists: &str, tcp: &str, udp: &str) -> Result<String> {
    let mut command = String::new();
    let mut found = false;
    for line in text.lines() {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        if !found {
            if lower.starts_with("rem ") || lower.starts_with("::") || lower.starts_with("echo ") {
                continue;
            }
            let Some(i) = lower.find("winws.exe") else {
                continue;
            };
            command.push_str(line[i + 9..].trim_start_matches('"').trim());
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
        return Err("В BAT не найдена команда winws.exe".into());
    }
    for (key, value) in [
        ("%bin%", bin),
        ("%lists%", lists),
        ("%gamefiltertcp%", tcp),
        ("%gamefilterudp%", udp),
        ("%gamefilter%", "1024-65535"),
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
