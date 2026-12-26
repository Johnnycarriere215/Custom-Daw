//! Windows only: embed the app icon, version info (VERSIONINFO) and the payload zip
//! (`SOUNDCRAFT_WINDOWS_ZIP`) into the SoundCraft setup executable. Other targets get an empty
//! payload, so the installer window still builds for checks on Linux and macOS.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/soundcraft.ico");
    println!("cargo:rerun-if-env-changed=SOUNDCRAFT_WINDOWS_ZIP");
    let Some(out) = std::env::var_os("OUT_DIR").map(std::path::PathBuf::from) else {
        eprintln!("OUT_DIR is not set");
        std::process::exit(1);
    };
    let payload = out.join("payload.zip");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        if let Err(e) = std::fs::write(&payload, b"") {
            eprintln!("writing the empty payload failed: {e}");
            std::process::exit(1);
        }
        return;
    }
    let Some(zip) = std::env::var_os("SOUNDCRAFT_WINDOWS_ZIP").map(std::path::PathBuf::from) else {
        eprintln!("SOUNDCRAFT_WINDOWS_ZIP is not set; build the installer with packaging/windows/setup.sh");
        std::process::exit(1);
    };
    println!("cargo:rerun-if-changed={}", zip.to_string_lossy());
    if let Err(e) = std::fs::copy(&zip, &payload) {
        eprintln!("copying the payload {} failed: {e}", zip.display());
        std::process::exit(1);
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../assets/app-icon/soundcraft.ico")
        .set("ProductName", "SoundCraft Setup")
        .set("FileDescription", "SoundCraft installer")
        .set("CompanyName", "Learning Machines LLC")
        .set("LegalCopyright", "Copyright (c) the SoundCraft authors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "soundcraft-setup.exe")
        .set("InternalName", "soundcraft-setup");
    let words = version_words(env!("CARGO_PKG_VERSION"));
    res.set_version_info(winresource::VersionInfo::FILEVERSION, words).set_version_info(winresource::VersionInfo::PRODUCTVERSION, words);
    if let Err(e) = res.compile() {
        eprintln!("embedding Windows resources failed: {e}");
        std::process::exit(1);
    }
}

/// `X.Y.Z` as the four 16-bit words Windows version resources use.
fn version_words(version: &str) -> u64 {
    let mut words = [0u64; 4];
    for (slot, part) in words.iter_mut().zip(version.split(['.', '-', '+'])) {
        *slot = part.parse::<u64>().unwrap_or(0).min(0xFFFF);
    }
    (words[0] << 48) | (words[1] << 32) | (words[2] << 16) | words[3]
}
