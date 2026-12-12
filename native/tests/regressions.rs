use ownzapret::{config::ConfigStore, profiles::arguments, update::*};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "ownzapret-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn settings_keep_unknown_fields_and_concurrent_changes() {
    let t = Temp::new();
    fs::write(
        t.0.join("config.json"),
        br#"{"SelectedProfile":"general.bat","FutureOption":42}"#,
    )
    .unwrap();
    std::thread::scope(|s| {
        for i in 0..12 {
            let root = &t.0;
            s.spawn(move || {
                ConfigStore::new(root)
                    .update(|v| v[format!("field{i}")] = json!(i))
                    .unwrap()
            });
        }
    });
    let v = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(v["FutureOption"], 42);
    assert_eq!(v["SelectedProfile"], "general.bat");
    for i in 0..12 {
        assert_eq!(v[format!("field{i}")], i);
    }
}

#[test]
fn broken_json_recovers_from_backup_without_overwriting_evidence() {
    let t = Temp::new();
    let store = ConfigStore::new(&t.0);
    store
        .update(|v| v["SelectedProfile"] = json!("general (ALT).bat"))
        .unwrap();
    store
        .update(|v| v["GameModeEnabled"] = json!(true))
        .unwrap();
    fs::write(&store.path, b"{broken").unwrap();
    let v = store.load().unwrap();
    assert_eq!(v["SelectedProfile"], "general (ALT).bat");
    assert!(fs::read_dir(&t.0).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("config.corrupt-")
    }));
}

#[test]
fn unreadable_config_is_not_silently_reset() {
    let t = Temp::new();
    fs::write(t.0.join("config.json"), b"{broken").unwrap();
    assert!(ConfigStore::new(&t.0).load().is_err());
    assert_eq!(fs::read(t.0.join("config.json")).unwrap(), b"{broken");
}

#[test]
fn only_a_strictly_newer_release_is_an_update() {
    assert!(!is_newer("0.3.0", "v0.2.0"));
    assert!(!is_newer("0.3.0", "v0.3.0"));
    assert!(is_newer("0.3.0", "v0.10.0"));
    assert!(!is_newer("0.3.0", "0.4.0-beta.1"));
    assert!(!is_newer("0.3.0", "garbage"));
}

#[test]
fn archive_rejects_windows_traversal_absolute_paths_and_streams() {
    for name in [
        "../bad",
        "bin/../../bad",
        "bin\\..\\bad",
        "C:/bad",
        "//server/share",
        "/bad",
        "bin/winws.exe:ads",
        "bin/CON",
        "bin/x. ",
    ] {
        assert!(safe_relative(name).is_err(), "{name}");
    }
    assert_eq!(
        safe_relative("bin/winws.exe").unwrap(),
        PathBuf::from("bin").join("winws.exe")
    );
}

#[test]
fn bat_parser_handles_continuations_quotes_and_case_without_running_shell() {
    let bat = "@echo off\r\nrem winws.exe not a command\r\nstart \"zapret\" /min \"%BIN%winws.exe\" --wf-tcp=443,%GameFilterTCP% ^\r\n --hostlist=\"%LISTS%list-general.txt\" ^\r\n --filter-udp=%GameFilterUDP%\r\necho done";
    assert_eq!(
        arguments(
            bat,
            "C:\\App\\bin\\",
            "C:\\App\\lists\\",
            "12",
            "1024-65535"
        )
        .unwrap(),
        "--wf-tcp=443,12 --hostlist=\"C:\\App\\lists\\list-general.txt\" --filter-udp=1024-65535"
    );
    assert!(arguments("echo no engine", "", "", "12", "12").is_err());
    assert!(arguments("winws.exe --x=%UNRESOLVED%", "", "", "12", "12").is_err());
}

/// flowseal- BAT-файлы (zapret-discord-youtube 2.x) содержат пустые строки
/// внутри переноса "^" и переменные %LUA%/%YoutubeWSOptions%/%YoutubeWSProfile%.
#[test]
fn bat_parser_handles_blank_lines_and_flowseal_vars() {
    let bat = concat!(
        "@echo off\r\n",
        "set \"BIN=%~dp0bin\\\"\r\n",
        "call service.bat load_youtube_ws\r\n",
        "start \"zapret: %~n0\" /min \"%BIN%winws2.exe\" --wf-tcp-out=80,%GameFilterTCP% %YoutubeWSOptions% ^\r\n",
        "\r\n",
        "--lua-init=@\"%LUA%blobs.lua\" ^\r\n",
        "\r\n",
        "%YoutubeWSProfile% ^\r\n",
        "--name=\"Tail\" ^\r\n",
        "--filter-udp=443 --new\r\n"
    );
    let out = ownzapret::profiles::arguments_with(
        bat,
        &ownzapret::profiles::BatVars {
            bin: "C:\\App\\bin\\",
            lists: "C:\\App\\lists\\",
            lua: "C:\\App\\lua\\",
            tcp: "12",
            udp: "1024-65535",
            youtube_options: "--wf-tcp-empty=1",
            youtube_profile: "--name=GooglevideoWS --new",
        },
    )
    .unwrap();
    // Пустые строки не обрывают захват: хвостовые аргументы на месте.
    assert!(out.contains("--name=\"Tail\""), "{out}");
    assert!(out.contains("--filter-udp=443"), "{out}");
    // Все переменные flowseal подставлены.
    assert!(out.contains("--wf-tcp-out=80,12"), "{out}");
    assert!(
        out.contains("--lua-init=@\"C:\\App\\lua\\blobs.lua\""),
        "{out}"
    );
    assert!(out.contains("--wf-tcp-empty=1"), "{out}");
    assert!(out.contains("--name=GooglevideoWS"), "{out}");
    assert!(!out.contains('%'), "{out}");
}

/// youtube_ws() должен совпадать с выводом :youtube_ws_status из service.bat
/// (проверено прогоном service.bat в изолированном каталоге).
#[test]
fn youtube_ws_modes_match_service_bat() {
    let t = Temp::new();
    let (opts, prof) = ownzapret::profiles::youtube_ws(&t.0);
    assert!(opts.starts_with("--wf-tcp-empty=1 --ipcache-hostname=1"), "{opts}");
    assert!(prof.contains("--lua-desync=multidisorder:pos=1,midsld-1:ip_id=zero"), "{prof}");
    assert!(prof.ends_with("--new"), "{prof}");

    fs::create_dir_all(t.0.join("utils")).unwrap();
    let file = t.0.join("utils/youtube_ws.enabled");
    fs::write(&file, "mode=disabled").unwrap();
    let (opts, prof) = ownzapret::profiles::youtube_ws(&t.0);
    assert!(opts.is_empty() && prof.is_empty(), "{opts}|{prof}");

    fs::write(&file, "mode=ws-fake").unwrap();
    let (opts, prof) = ownzapret::profiles::youtube_ws(&t.0);
    assert!(opts.ends_with(" --blob=gz:0x00000000"), "{opts}");
    assert!(
        prof.contains("--lua-desync=fake:blob=gz:tcp_seq=-10000:tcp_ack=-66000:ip_id=zero:repeats=5"),
        "{prof}"
    );

    fs::write(&file, "mode=ws-disorder2").unwrap();
    let (opts, prof) = ownzapret::profiles::youtube_ws(&t.0);
    assert!(
        opts == "--wf-tcp-empty=1 --ipcache-hostname=1 --lua-init=@\"..\\lua\\wssize-compensate.lua\" --lua-init=@\"..\\lua\\wssize-retry.lua\"",
        "{opts}"
    );
    assert!(
        prof.contains("--lua-desync=multidisorder:pos=1,sld+2,midsld+2,endhost-3:ip_id=zero"),
        "{prof}"
    );

    // Файл есть, но без корректной строки mode= -> service.bat выбирает disabled.
    fs::write(&file, "mode=nonsense!").unwrap();
    let (opts, prof) = ownzapret::profiles::youtube_ws(&t.0);
    assert!(opts.is_empty() && prof.is_empty(), "{opts}|{prof}");

    // Неизвестный, но синтаксически валидный режим -> тоже disabled.
    fs::write(&file, "mode=ws-typo").unwrap();
    let (opts, prof) = ownzapret::profiles::youtube_ws(&t.0);
    assert!(opts.is_empty() && prof.is_empty(), "{opts}|{prof}");
}

/// Регрессия: в дереве могут сосуществовать winws.exe (легаси) и winws2.exe
/// (текущий lua-движок); BAT вызывает winws2.exe, но winws_bin раньше всегда
/// брал winws.exe первым -> старый winws отклонял новые опции и падал.
#[test]
fn winws_selection_follows_the_bat() {
    let t = Temp::new();
    let zapret = t.0.join("zapret");
    let bin = zapret.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("winws.exe"), b"legacy").unwrap();
    fs::write(bin.join("winws2.exe"), b"current").unwrap();

    // BAT вызывает winws2.exe -> выбираем winws2.exe, даже если winws.exe есть.
    let bat = "start \"x\" /min \"%BIN%winws2.exe\" --wf-tcp-out=80 ^\r\n--new\r\n";
    assert_eq!(ownzapret::profiles::winws_name(bat), Some("winws2.exe"));
    assert_eq!(winws_bin(&zapret, bat).unwrap(), bin.join("winws2.exe"));

    // BAT вызывает winws.exe -> выбираем winws.exe.
    let bat = "start \"x\" /min \"%BIN%winws.exe\" --dpi-desync=fake\r\n";
    assert_eq!(ownzapret::profiles::winws_name(bat), Some("winws.exe"));
    assert_eq!(winws_bin(&zapret, bat).unwrap(), bin.join("winws.exe"));

    // winws.exe отсутствует -> fallback на winws2.exe.
    fs::remove_file(bin.join("winws.exe")).unwrap();
    assert_eq!(
        winws_bin(&zapret, "start \"x\" winws.exe --new").unwrap(),
        bin.join("winws2.exe")
    );

    // Только winws.exe (старый дистрибутив) -> он и выбирается.
    fs::remove_file(bin.join("winws2.exe")).unwrap();
    fs::write(bin.join("winws.exe"), b"legacy").unwrap();
    assert_eq!(
        winws_bin(&zapret, "start \"x\" winws2.exe --new").unwrap(),
        bin.join("winws.exe")
    );
}

#[test]
fn invalid_staging_tree_leaves_installed_engine_intact() {
    let t = Temp::new();
    let live = t.0.join("zapret");
    let stage = t.0.join("stage");
    fs::create_dir_all(live.join("bin")).unwrap();
    fs::create_dir_all(&stage).unwrap();
    fs::write(live.join("bin/winws.exe"), b"old engine").unwrap();
    assert!(install_tree(&stage, &live).is_err());
    assert_eq!(fs::read(live.join("bin/winws.exe")).unwrap(), b"old engine");
}

#[test]
fn directory_commit_preserves_previous_tree_for_recovery() {
    let t = Temp::new();
    let live = t.0.join("zapret");
    let stage = t.0.join("stage");
    for root in [&live, &stage] {
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::create_dir_all(root.join("lists")).unwrap();
    }
    fs::write(live.join("bin/winws.exe"), b"old engine").unwrap();
    fs::write(stage.join("bin/winws.exe"), b"new engine").unwrap();
    install_tree(&stage, &live).unwrap();
    assert_eq!(fs::read(live.join("bin/winws.exe")).unwrap(), b"new engine");
    assert_eq!(
        fs::read(t.0.join("zapret.previous/bin/winws.exe")).unwrap(),
        b"old engine"
    );
}

#[test]
fn domain_editor_normalizes_urls_and_rejects_bad_input_as_a_whole() {
    use ownzapret::lists::normalize_domains;
    assert_eq!(
        normalize_domains("https://SoundCloud.com/x\nsndcdn.com\nSOUNDCLOUD.COM\n# comment\n")
            .unwrap(),
        "soundcloud.com\r\nsndcdn.com\r\n"
    );
    assert!(normalize_domains("good.com\nnot a domain\n").is_err());
    assert!(normalize_domains("bad.com --flag").is_err());
    assert_eq!(normalize_domains("").unwrap(), "domain.example.abc\r\n");
}

#[test]
fn target_editor_preserves_names_ports_and_rejects_invalid_ports() {
    use ownzapret::lists::parse_targets;
    let v = parse_targets("Discord | discord.com | 443\nTest | example.com | 8443").unwrap();
    assert_eq!(
        v[1],
        json!({"Name":"Test","Host":"example.com","Port":8443})
    );
    assert!(parse_targets("Test | example.com | 0").is_err());
    assert!(parse_targets("Test | https://example.com/x | 443").is_err());
    assert!(parse_targets("").is_err());
}

#[test]
fn hosts_update_preserves_user_lines_and_replaces_only_owned_block() {
    use ownzapret::lists::merge_hosts;
    let old = "127.0.0.1 localhost\n# user note\n# OwnZapret zapret-hosts-start\n1.2.3.4 old.com\n# OwnZapret zapret-hosts-end\n192.168.1.1 my.router\n";
    let updated = merge_hosts(old, "5.6.7.8 new.com").unwrap();
    assert!(updated.contains("127.0.0.1 localhost"));
    assert!(updated.contains("192.168.1.1 my.router"));
    assert!(!updated.contains("old.com"));
    assert!(updated.contains("5.6.7.8 new.com"));
    assert_eq!(merge_hosts(&updated, "5.6.7.8 new.com").unwrap(), updated);
    assert!(
        merge_hosts(
            "# OwnZapret zapret-hosts-start\nuser data",
            "5.6.7.8 new.com"
        )
        .is_err()
    );
    assert!(merge_hosts(old, "not hosts data").is_err());
}

#[test]
fn telegram_options_keep_paths_and_arguments_separate() {
    let args = ownzapret::engine::telegram_args(&json!({"secret":"0123456789abcdef0123456789abcdef","host":"127.0.0.1","port":1443,"dc_ip":["2:149.154.167.220"],"cfproxy":false}), std::path::Path::new("C:\\Data Folder\\proxy")).unwrap();
    assert!(
        args.windows(2)
            .any(|p| p == ["--log-file", "C:\\Data Folder\\proxy\\proxy.log"])
    );
    assert!(args.contains(&"--no-cfproxy".to_owned()));
    assert!(
        args.windows(2)
            .any(|p| p == ["--dc-ip", "2:149.154.167.220"])
    );
    assert!(
        ownzapret::engine::telegram_args(
            &json!({"secret":"bad","port":0}),
            std::path::Path::new(".")
        )
        .is_err()
    );
}

#[test]
fn failed_directory_switch_restores_the_installed_tree() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_READ};
    let t = Temp::new();
    let live = t.0.join("zapret");
    let stage = t.0.join("stage");
    for p in [&live, &stage] {
        fs::create_dir_all(p.join("bin")).unwrap();
        fs::create_dir_all(p.join("lists")).unwrap();
    }
    fs::write(live.join("bin/winws.exe"), b"old").unwrap();
    fs::write(stage.join("bin/winws.exe"), b"new").unwrap();
    let guard = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&stage)
        .unwrap();
    assert!(install_tree(&stage, &live).is_err());
    assert_eq!(fs::read(live.join("bin/winws.exe")).unwrap(), b"old");
    drop(guard);
}

#[test]
fn http_probe_rejects_error_pages_and_truncated_success_bodies() {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    for (status, body, expected) in [
        ("200 OK", "hello", false),
        ("403 Forbidden", "large error page", false),
        ("200 OK", "successful document", true),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf);
            write!(
                socket,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        let client = ownzapret::update::client(false, 2).unwrap();
        let result =
            ownzapret::diagnostics::probe_url(&client, &format!("http://{addr}"), 10).unwrap();
        assert_eq!(result.0, expected, "{status}: {body}");
        server.join().unwrap();
    }
}

#[test]
fn bootstrap_recovers_previous_install_when_current_tree_is_incomplete() {
    let t = Temp::new();
    fs::create_dir_all(t.0.join("zapret")).unwrap();
    fs::write(t.0.join("zapret/incomplete.txt"), b"evidence").unwrap();
    fs::create_dir_all(t.0.join("zapret.previous/bin")).unwrap();
    fs::create_dir_all(t.0.join("zapret.previous/lists")).unwrap();
    fs::write(
        t.0.join("zapret.previous/bin/winws.exe"),
        b"working old engine",
    )
    .unwrap();
    let runtime = ownzapret::engine::Runtime::new(t.0.clone(), t.0.join("empty-bundle"));
    runtime.bootstrap().unwrap();
    assert_eq!(
        fs::read(t.0.join("zapret/bin/winws.exe")).unwrap(),
        b"working old engine"
    );
    assert!(fs::read_dir(&t.0).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("zapret.incomplete-")
    }));
}
