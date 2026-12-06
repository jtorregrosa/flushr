//! Release builds run as administrator (ADR 0010) so scans can read the NTFS master file
//! table; development and test builds keep Tauri's default manifest and run unelevated.

fn main() {
    let release = std::env::var("PROFILE").is_ok_and(|profile| profile == "release");
    let mut windows = tauri_build::WindowsAttributes::new();
    if release {
        windows = windows.app_manifest(include_str!("windows/release.manifest"));
    }
    println!("cargo:rerun-if-changed=windows/release.manifest");
    // tauri-build embeds icons/icon.ico in the exe but does not watch it, so a regenerated
    // icon (scripts/brand-icons.ps1) would otherwise ship the previous one.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .unwrap_or_else(|error| {
            println!("cargo:warning=tauri build failed: {error:#}");
            std::process::exit(1);
        });
}
