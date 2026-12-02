//! Gives the Windows program its icon: `assets/icon/ablecraft.res` (the icon in every size, a
//! compiled Windows resource made with the icon by `shots/make_icon.py`) is handed straight to
//! the Microsoft linker, which builds it into ablecraft.exe - no extra crates needed. Other
//! systems take their icon from the window (and, on Linux, from the installed
//! `ablecraft.desktop` entry and icons: see BUILDING.md).
//!
//! (It used to also write the MP3 standard's tables for AbleCraft's own MP3 encoder; MP3 files
//! are now written by craft-audio, and that encoder and its tables were removed.)

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/ablecraft.res");
    let target = std::env::var("TARGET").unwrap_or_default();
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    if target.contains("windows") && target.contains("msvc") {
        let res = Path::new(&dir).join("assets").join("icon").join("ablecraft.res");
        if res.is_file() {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
    }
}
