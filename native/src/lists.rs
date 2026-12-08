use crate::Result;
use serde_json::{Value, json};
use std::{collections::HashSet, net::IpAddr};

fn valid_host(host: &str) -> bool {
    if host.parse::<IpAddr>().is_ok() {
        return true;
    }
    !host.is_empty()
        && host.len() <= 253
        && host.contains('.')
        && host.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
}

pub fn normalize_domains(text: &str) -> Result<String> {
    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let host = if line.starts_with("https://") || line.starts_with("http://") {
            reqwest::Url::parse(line)?
                .host_str()
                .ok_or("В URL нет домена")?
                .to_owned()
        } else {
            line.to_owned()
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        if !valid_host(&host) {
            return Err(format!("Строка {}: некорректный домен", i + 1).into());
        }
        if seen.insert(host.clone()) {
            lines.push(host);
        }
    }
    if lines.is_empty() {
        lines.push("domain.example.abc".into());
    }
    Ok(lines.join("\r\n") + "\r\n")
}

pub fn parse_targets(text: &str) -> Result<Value> {
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let parts: Vec<_> = line.split('|').map(str::trim).collect();
        if parts.len() != 3 || parts[0].is_empty() || !valid_host(parts[1]) {
            return Err(format!("Строка {}: нужно Имя | домен | порт", i + 1).into());
        }
        let port: u16 = parts[2]
            .parse()
            .map_err(|_| format!("Строка {}: неверный порт", i + 1))?;
        if port == 0 {
            return Err("Порт должен быть от 1 до 65535".into());
        }
        let host = parts[1].to_ascii_lowercase();
        if seen.insert((host.clone(), port)) {
            rows.push(json!({"Name":parts[0],"Host":host,"Port":port}));
        }
    }
    if rows.is_empty() || rows.len() > 32 {
        return Err("Укажите от 1 до 32 целей".into());
    }
    Ok(Value::Array(rows))
}

pub fn merge_hosts(current: &str, remote: &str) -> Result<String> {
    const START: &str = "# OwnZapret zapret-hosts-start";
    const END: &str = "# OwnZapret zapret-hosts-end";
    let mut data = Vec::new();
    for line in remote
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let line = line.split('#').next().unwrap().trim();
        let words: Vec<_> = line.split_whitespace().collect();
        if words.len() < 2
            || words[0].parse::<IpAddr>().is_err()
            || !words[1..].iter().all(|h| valid_host(h))
        {
            return Err("Получен некорректный hosts; файл не изменён".into());
        }
        data.push(line);
    }
    if data.is_empty() {
        return Err("Получен пустой hosts".into());
    }
    let mut cleaned = current.to_owned();
    while let Some(start) = cleaned.find(START) {
        let end = cleaned[start..]
            .find(END)
            .ok_or("Незакрытый блок OwnZapret в hosts; требуется ручная проверка")?
            + start
            + END.len();
        cleaned.replace_range(start..end, "");
    }
    Ok(format!(
        "{}\r\n\r\n{START}\r\n{}\r\n{END}\r\n",
        cleaned.trim_end(),
        data.join("\r\n")
    ))
}
