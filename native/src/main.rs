#![windows_subsystem = "windows"]

mod app;
mod ui_egui;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|s| s == "--quit") {
        unsafe {
            use windows_sys::{Win32::UI::WindowsAndMessaging::*, core::w};
            let hwnd = FindWindowW(w!("OwnZapretRustWindow"), std::ptr::null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, WM_COMMAND, 14, 0);
            }
        }
        return;
    }
    let root = args
        .windows(2)
        .find(|a| a[0] == "--root")
        .map(|a| std::path::PathBuf::from(&a[1]))
        .unwrap_or_else(app::data_root);
    let exe = std::env::current_exe().expect("current executable path");
    let mut bundle = exe.parent().unwrap().to_path_buf();
    // Developer runs find the same payloads as the packaged executable.
    if !bundle.join("flowseal").exists() {
        let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        if source.join("flowseal").exists() {
            bundle = source;
        }
    }
    if args.iter().any(|s| s == "--smoke") {
        let result = (|| -> ownzapret::Result<()> {
            let runtime = ownzapret::engine::Runtime::new(root.clone(), bundle);
            ownzapret::config::ConfigStore::new(&root)
                .update(|v| v["RustSmokeTest"] = serde_json::json!(true))?;
            runtime.bootstrap()?;
            let config = ownzapret::config::ConfigStore::new(&root).load()?;
            let profiles = ownzapret::profiles::discover(&root, &config)?;
            let zapret = root.join("zapret");
            let (youtube_options, youtube_profile) = ownzapret::profiles::youtube_ws(&zapret);
            for name in &profiles {
                ownzapret::profiles::arguments_with(
                    &std::fs::read_to_string(zapret.join(name))?,
                    &ownzapret::profiles::BatVars {
                        bin: "C:\\bin\\",
                        lists: "C:\\lists\\",
                        lua: "C:\\lua\\",
                        tcp: "12",
                        udp: "1024-65535",
                        youtube_options: &youtube_options,
                        youtube_profile: &youtube_profile,
                    },
                )?;
            }
            let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"profiles":profiles.len(),"targets":ownzapret::diagnostics::targets(&config,true).len(),"engines_started":false,"network_requests":false});
            ownzapret::config::atomic_write(
                &root.join("smoke-result.json"),
                &serde_json::to_vec_pretty(&report)?,
            )?;
            Ok(())
        })();
        if let Err(e) = result {
            app::log(&root, &format!("Smoke: {e}"));
            std::process::exit(1);
        }
        return;
    }
    let offline = args.iter().any(|s| s == "--offline");

    // Spawn the worker thread and get the communication channels.
    let (tx, rx, _cancel) = app::spawn(root.clone(), bundle, offline);

    // Launch the egui-based UI.
    if let Err(e) = ui_egui::run(tx, rx) {
        app::log(&root, &e.to_string());
        let text: Vec<u16> = format!("Не удалось запустить OwnZapret: {e}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                windows_sys::core::w!("OwnZapret"),
                windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
            );
        }
    }
}
