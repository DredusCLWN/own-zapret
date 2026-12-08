fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rustc-link-arg-bin=ownzapret=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bin=ownzapret=/MANIFESTINPUT:{root}/app.manifest");
}
