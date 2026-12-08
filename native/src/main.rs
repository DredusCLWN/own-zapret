#![windows_subsystem = "windows"]

mod app;
mod theme;
mod ui;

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
            for name in &profiles {
                ownzapret::profiles::arguments(
                    &std::fs::read_to_string(root.join("zapret").join(name))?,
                    "C:\\bin\\",
                    "C:\\lists\\",
                    "12",
                    "1024-65535",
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
    let auto_exit = args
        .windows(2)
        .find(|a| a[0] == "--auto-exit-ms")
        .and_then(|a| a[1].parse::<u64>().ok());
    if let Err(e) = ui::run(root.clone(), bundle, offline, auto_exit) {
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
