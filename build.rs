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
    let target = std::env::var("TARGET").unwrap_or_default();
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let res = Path::new(&dir).join("assets").join("icon").join("ablecraft.res");
    // (the file watched when it is there; when it is missing, its folder - the file coming back
    // runs this script again (#591), where watching the missing file itself would run it on
    // every build)
    println!("cargo:rerun-if-changed=build.rs");
    if res.is_file() {
        println!("cargo:rerun-if-changed=assets/icon/ablecraft.res");
    } else {
        println!("cargo:rerun-if-changed=assets/icon");
    }
    if !target.contains("windows") {
        return;
    }
    // (said, not silently left out: a Windows program without its icon)
    if !target.contains("msvc") {
        println!("cargo:warning=AbleCraft gets its icon only from the Microsoft linker (an msvc target); this {target} build has none");
    } else if res.is_file() {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!("cargo:warning=assets/icon/ablecraft.res is missing: this build has no icon (make it with shots/make_icon.py)");
    }
}
