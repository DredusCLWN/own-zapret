use crate::{
    Result,
    engine::Runtime,
    update::{check_cancel, client},
};
use serde_json::{Value, json};
use std::{
    io::Read,
    net::{TcpStream, ToSocketAddrs},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub struct Target {
    pub name: String,
    pub host: String,
    pub port: u16,
}
#[derive(Clone, Debug)]
pub struct Probe {
    pub target: Target,
    pub tcp: bool,
    pub http: bool,
    pub cdn: Option<bool>,
    pub ms: u128,
    pub detail: String,
}
impl Probe {
    pub fn ok(&self) -> bool {
        self.http && self.cdn != Some(false)
    }
}

pub fn targets(config: &Value, extended: bool) -> Vec<Target> {
    let mut rows = config["PingTargets"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if extended {
        for (name, host) in [
            ("Discord GW", "gateway.discord.gg"),
            ("Discord CDN", "cdn.discordapp.com"),
            ("Discord Upd", "updates.discord.com"),
            ("YT CDN", "i.ytimg.com"),
            ("YT Video", "redirector.googlevideo.com"),
            ("Gstatic", "www.gstatic.com"),
            ("Cloudflare", "www.cloudflare.com"),
            ("CF CDN", "cdnjs.cloudflare.com"),
        ] {
            rows.push(json!({"Name":name,"Host":host,"Port":443}));
        }
    }
    let mut seen = std::collections::HashSet::new();
    rows.iter()
        .filter_map(|v| {
            let host = v["Host"].as_str()?.trim().to_owned();
            let port = v["Port"]
                .as_u64()
                .filter(|p| *p > 0 && *p <= 65535)
                .unwrap_or(443) as u16;
            if host.is_empty() || !seen.insert((host.to_ascii_lowercase(), port)) {
                return None;
            }
            Some(Target {
                name: v["Name"].as_str().unwrap_or(&host).into(),
                host,
                port,
            })
        })
        .take(14)
        .collect()
}

pub fn probe_url(
    http: &reqwest::blocking::Client,
    url: &str,
    min: usize,
) -> Result<(bool, usize, u16)> {
    let response = http.get(url).send()?;
    let status = response.status().as_u16();
    let mut bytes = Vec::new();
    response.take(16384).read_to_end(&mut bytes)?;
    Ok((
        (200..400).contains(&status) && bytes.len() >= min,
        bytes.len(),
        status,
    ))
}

fn probe(target: &Target, http: &reqwest::blocking::Client, dns: bool) -> Probe {
    let start = Instant::now();
    let addresses = (target.host.as_str(), target.port)
        .to_socket_addrs()
        .map(|v| v.collect::<Vec<_>>())
        .unwrap_or_default();
    let tcp = addresses
        .iter()
        .take(4)
        .any(|a| TcpStream::connect_timeout(a, Duration::from_millis(850)).is_ok());
    let url = format!("https://{}:{}", target.host, target.port);
    let main = probe_url(http, &url, 512);
    let host = target.host.trim_start_matches("www.");
    let asset = match host {
        "discord.com" => Some("https://cdn.discordapp.com/"),
        "youtube.com" => Some("https://i.ytimg.com/"),
        "google.com" => Some("https://fonts.googleapis.com/"),
        "soundcloud.com" => Some("https://i1.sndcdn.com/"),
        "main.aboba-net.pages.dev" => Some("https://main.aboba-net.pages.dev/favicon.ico"),
        _ => None,
    };
    let cdn = asset.map(|u| probe_url(http, u, 1).map(|v| v.0).unwrap_or(false));
    let (http_ok, detail) = match main {
        Ok((ok, n, status)) => (ok, format!("HTTP {status}, {n} байт")),
        Err(e) => (false, format!("HTTP: {e}")),
    };
    let mut detail = format!(
        "{}: TCP {} · {}{}",
        target.name,
        if tcp { "OK" } else { "ошибка" },
        detail,
        cdn.map(|v| format!(" · CDN {}", if v { "OK" } else { "ошибка" }))
            .unwrap_or_default()
    );
    if dns {
        let system: std::collections::BTreeSet<_> = addresses
            .iter()
            .filter(|a| a.is_ipv4())
            .map(|a| a.ip().to_string())
            .collect();
        let mut doh = reqwest::Url::parse("https://dns.google/resolve").unwrap();
        doh.query_pairs_mut()
            .append_pair("name", &target.host)
            .append_pair("type", "A");
        let check = (|| -> Result<String> {
            let mut text = Vec::new();
            http.get(doh)
                .header("Accept", "application/dns-json")
                .send()?
                .error_for_status()?
                .take(65536)
                .read_to_end(&mut text)?;
            let v: Value = serde_json::from_slice(&text)?;
            let remote: std::collections::BTreeSet<_> = v["Answer"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| v["type"] == 1)
                .filter_map(|v| v["data"].as_str().map(str::to_owned))
                .collect();
            Ok(format!(
                " · DNS [{}], DoH [{}]{}",
                system.iter().cloned().collect::<Vec<_>>().join(", "),
                remote.iter().cloned().collect::<Vec<_>>().join(", "),
                if !system.is_empty() && system == remote {
                    " (совпадают)"
                } else {
                    " (различие само по себе не означает блокировку)"
                }
            ))
        })();
        detail.push_str(&check.unwrap_or_else(|e| format!(" · DNS/DoH: {e}")));
    }
    Probe {
        target: target.clone(),
        tcp,
        http: http_ok,
        cdn,
        ms: start.elapsed().as_millis(),
        detail,
    }
}

pub fn check_all(
    list: &[Target],
    dns: bool,
    cancel: &AtomicBool,
    report: &(dyn Fn(String) + Sync),
) -> Result<Vec<Probe>> {
    let http = client(false, 5)?;
    let results = std::sync::Mutex::new(Vec::new());
    for chunk in list.chunks(4) {
        check_cancel(cancel)?;
        std::thread::scope(|scope| {
            for target in chunk {
                let http = &http;
                let results = &results;
                scope.spawn(move || {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    let result = probe(target, http, dns);
                    report(result.detail.clone());
                    if let Ok(mut rows) = results.lock() {
                        rows.push(result);
                    }
                });
            }
        });
    }
    check_cancel(cancel)?;
    Ok(results
        .into_inner()
        .map_err(|_| "Ошибка потока диагностики")?)
}

pub fn best(
    runtime: &mut Runtime,
    cancel: &AtomicBool,
    report: &(dyn Fn(String) + Sync),
) -> Result<String> {
    if !crate::engine::is_admin() {
        return Err("Для теста профилей нужны права администратора".into());
    }
    let config = crate::config::ConfigStore::new(&runtime.root).load()?;
    let list = targets(&config, config["UseExtendedTestTargets"] == true);
    if list.is_empty() {
        return Err("Не заданы цели диагностики".into());
    }
    let profiles = crate::profiles::discover(&runtime.root, &config)?;
    let original = runtime.profile.clone();
    let result = (|| -> Result<String> {
        let mut scores = Vec::new();
        for (i, name) in profiles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.to_ascii_lowercase().starts_with("general"))
        {
            check_cancel(cancel)?;
            report(format!("[{}/{}] Проверка {name}…", i + 1, profiles.len()));
            match runtime.start(name) {
                Ok(()) => {
                    let rows = check_all(&list[..list.len().min(8)], false, cancel, report)?;
                    let success = rows.iter().filter(|r| r.ok()).count();
                    report(format!("{name}: доступны {success}/{} целей", rows.len()));
                    scores.push((
                        name.clone(),
                        success,
                        rows.iter().filter(|r| r.tcp).count(),
                        rows.iter().map(|r| r.ms).sum::<u128>(),
                    ));
                }
                Err(e) => report(format!("{name}: {e}")),
            }
            runtime.stop();
        }
        scores.sort_by_key(|s| (std::cmp::Reverse(s.1), std::cmp::Reverse(s.2), s.3));
        let mut confirmed = Vec::new();
        for (name, score, _, _) in scores.into_iter().take(5) {
            if score == 0 {
                continue;
            }
            check_cancel(cancel)?;
            report(format!("Полная проверка {name}…"));
            runtime.start(&name)?;
            let rows = check_all(&list, false, cancel, report)?;
            confirmed.push((
                name,
                rows.iter().filter(|r| r.ok()).count(),
                rows.iter().filter(|r| r.tcp).count(),
                rows.iter().map(|r| r.ms).sum::<u128>(),
            ));
            runtime.stop();
        }
        confirmed.sort_by_key(|s| (std::cmp::Reverse(s.1), std::cmp::Reverse(s.2), s.3));
        let winner = confirmed
            .first()
            .filter(|s| s.1 > 0)
            .ok_or("Подходящий профиль не найден")?;
        check_cancel(cancel)?;
        runtime.start(&winner.0)?;
        if let Err(e) = crate::config::ConfigStore::new(&runtime.root)
            .update(|v| v["SelectedProfile"] = json!(winner.0))
        {
            runtime.stop();
            return Err(e);
        }
        Ok(format!(
            "Включён {}: доступны {}/{} целей",
            winner.0,
            winner.1,
            list.len()
        ))
    })();
    if result.is_err() {
        runtime.stop();
        if let Some(name) = original
            && let Err(e) = runtime.start(&name)
        {
            report(format!("Не удалось восстановить исходный профиль: {e}"));
        }
    }
    result
}
