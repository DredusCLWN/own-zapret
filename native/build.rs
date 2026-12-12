//! Встраивает иконку и сведения о версии в exe, чтобы Проводник,
//! панель задач и Alt+Tab показывали фирменную иконку OwnZapret.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "OwnZapret");
    res.set("FileDescription", "OwnZapret — обход DPI-блокировок");
    res.set("OriginalFilename", "ownzapret.exe");
    res.set(
        "LegalCopyright",
        "OwnZapret; WinDivert © 2014-2026 ValdikSS; Flowseal (MIT)",
    );
    if let Err(e) = res.compile() {
        panic!("не удалось собрать ресурсы Windows: {e}");
    }
}
