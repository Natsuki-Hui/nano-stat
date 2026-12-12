#[path = "build-support.rs"]
mod hardware_build;
mod resource_root_check;
mod windows_resources;

fn main() {
    let manifest = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"),
    );
    let resource_root = manifest
        .parent()
        .expect("repository root")
        .join("native/app");
    println!("cargo:rerun-if-changed=resource_root_check.rs");
    let presentmon = resource_root_check::check(&resource_root)
        .expect("invalid explicit development resource root");
    println!("cargo:rerun-if-changed={}", presentmon.display());
    windows_resources::embed().expect("mandatory Windows resources could not be embedded");
    hardware_build::prepare().expect("failed to adapt NanoStat hardware sources");
    slint_build::compile("ui/main.slint").expect("failed to compile native UI");
}
