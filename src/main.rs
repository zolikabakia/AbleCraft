//! AbleCraft: a clip and timeline based music workstation in pure Rust.
#![allow(deprecated, dead_code)]
// (the sound code steps through channels and samples by index, reading and writing several
// buffers in step - `io[c][i]` beside a state per channel; that is the clearest form for it,
// and rewriting its loops as iterators would risk the sound the golden tests check for no
// gain. Every other clippy lint stays on.)
#![allow(clippy::needless_range_loop)]

mod actions;
mod als;
mod app;
mod arrange;
mod browser;
mod clippanel;
mod controlbar;
mod detail;
mod devview;
mod dialogs;
mod fx;
mod grain;
mod help;
mod fx2;
mod dsp_common;
mod fx3;
mod fx4;
mod fx5;
mod convo;
mod cycleblend;
mod mp3enc;
mod netsync;
mod convert;
mod icons;
mod inst;
mod kitview;
mod library;
mod menus;
mod midi_in;
mod midi_out;
mod multisamp;
mod mpe;
mod rackview;
mod prefs;
mod engine;
mod model;
mod plugins;
mod session;
mod glkeep;
mod editops;
mod midifile;
mod selkeep;
mod sfz;
mod sf2;
mod bench;
mod demo;
mod demo_song3;
mod docs;
mod drumsamp;
mod follow;
mod oversample;
mod par;
mod stems;
mod surface;
mod theme;
mod transform;
mod widgets;
mod zoneview;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod fx_sweep;
mod fft;
mod files;
mod craftui;
mod commands;
mod command_run;
mod menubar;
mod filedlg;
mod craftdlg;
mod control;
mod places;
mod stress;
mod mcp;
mod mcp_live;
mod device_about;
mod device_modes;
mod grainview;
mod single;
#[cfg(test)]
mod codec_tests;

use std::path::PathBuf;

/// The log: `log::` records go to standard error and to `logs/ablecraft.log` in AbleCraft's
/// folder (the two runs before kept as `.1` and `.2`), and a panic is written to a crash log
/// there too (craft-libs' `craft_platform::logs`). A run started from the desktop menu has no
/// terminal, so without the file its warnings were lost.
fn start_logging() {
    const NAMES: craft_platform::logs::LogNames = craft_platform::logs::LogNames::new("ablecraft");
    let logger = craft_platform::logs::install(NAMES);
    let dir = prefs::app_dir().join("logs");
    if let Some(logger) = logger {
        match logger.attach_dir(&dir) {
            Ok(path) => log::info!("AbleCraft {}, log file {}", env!("CARGO_PKG_VERSION"), path.display()),
            Err(e) => log::warn!("no log file: {e}"),
        }
    }
    craft_platform::logs::crash::install("AbleCraft", env!("CARGO_PKG_VERSION"), Some(dir));
}

fn main() -> eframe::Result<()> {
    start_logging();
    let mut screenshot: Option<PathBuf> = None;
    let mut open: Option<PathBuf> = None;
    let mut view_arrange = false;
    let mut demo3 = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => screenshot = args.next().map(PathBuf::from),
            "--arrangement" => view_arrange = true,
            // the control channel's port (src/control.rs): 0 picks a free one
            "--control" => match args.next().and_then(|p| p.trim().parse::<u16>().ok()) {
                Some(p) => {
                    let _ = control::PORT_FLAG.set(p);
                }
                None => {
                    eprintln!("ablecraft: --control needs a port number (0 picks a free one)");
                    std::process::exit(2);
                }
            },
            "--export" => {
                let out = args.next().unwrap_or_else(|| "export.wav".into());
                let song = match &open {
                    Some(p) => app::load_set(p).unwrap_or_else(|_| model::demo_song()),
                    None if demo3 => demo_song3::song(),
                    None => model::demo_song(),
                };
                // the format from the name's extension (.m4a is AAC), else WAV
                let ext = std::path::Path::new(&out).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                let format = match ext.as_str() {
                    "m4a" | "aac" => engine::ExportFormat::Aac,
                    "aif" => engine::ExportFormat::Aiff,
                    e => engine::ExportFormat::from_key(e).unwrap_or(engine::ExportFormat::Wav),
                };
                let range = if song.loop_on { engine::ExportRange::Loop } else { engine::ExportRange::Whole };
                match engine::export_with(&song, &out, &engine::ExportOpts { sr: 44_100, range, format, ..Default::default() }) {
                    Ok((s, _)) => println!("exported {s:.1} s to {out} ({})", format.label()),
                    Err(e) => eprintln!("export failed: {e}"),
                }
                plugins::finish(0);
                return Ok(());
            }
            // the manual's Device Reference, written from the devices (see src/docs.rs)
            "--docs" => {
                let dir = args.next().unwrap_or_else(|| "docs".into());
                match docs::write_reference(std::path::Path::new(&dir)) {
                    Ok(p) => println!("wrote {}", p.display()),
                    Err(e) => eprintln!("couldn't write the reference: {e}"),
                }
                return Ok(());
            }
            // the 3-minute demo song (src/demo_song3.rs) for a following --export
            "--demo3" => demo3 = true,
            // an MCP server for AI assistants on stdin/stdout (src/mcp.rs); files go in FOLDER
            // a bridge for assistants that start a program: stdin/stdout to the running AbleCraft's
            // MCP server (Settings > MCP; src/mcp_live.rs)
            "--mcp-stdio" => {
                std::process::exit(mcp_live::stdio_bridge());
            }
            "--mcp" => {
                let folder = args.next();
                // with AbleCraft open and MCP on (Settings > MCP), the assistant works live on
                // the open project; otherwise on a Set of its own
                if folder.is_none() && mcp_live::app_is_listening() {
                    log::info!("MCP: connected to the running AbleCraft (live)");
                    std::process::exit(mcp_live::stdio_bridge());
                }
                let dir = folder.map(PathBuf::from).unwrap_or_else(|| prefs::app_dir().join("MCP"));
                if let Err(e) = mcp::serve(dir) {
                    log::error!("the MCP server stopped: {e}");
                }
                plugins::finish(0);
                return Ok(());
            }
            // the 3-minute demo song as a Set file and a rendered AAC (M4A) file in DIR
            "--make-demo3" => {
                let dir = PathBuf::from(args.next().unwrap_or_else(|| "demo".into()));
                let song = demo_song3::song();
                let set = dir.join("AbleCraft 3-Minute Demo.ablecraft");
                let audio = dir.join("AbleCraft 3-Minute Demo.m4a");
                let _ = std::fs::create_dir_all(&dir);
                let saved = serde_json::to_string(&song).map_err(|e| e.to_string()).and_then(|t| files::write_atomic(&set, t));
                let opts = engine::ExportOpts { sr: 48_000, format: engine::ExportFormat::Aac, kbps: 256, tail_secs: 0.0, ..Default::default() };
                let rendered = engine::export_with(&song, &audio.to_string_lossy(), &opts);
                match (saved, rendered) {
                    (Ok(()), Ok((s, peak))) => println!("wrote {} and {} ({s:.1} s, peak {peak:.1} dB)", set.display(), audio.display()),
                    (a, b) => eprintln!("couldn't write the demo: {:?} {:?}", a.err(), b.err()),
                }
                plugins::finish(0);
                return Ok(());
            }
            // the Feature Showcase as a Set file (see src/demo.rs)
            "--make-demo" => {
                let dir = args.next().unwrap_or_else(|| "demo".into());
                match demo::write_showcase(std::path::Path::new(&dir)) {
                    Ok(p) => println!("wrote {}", p.display()),
                    Err(e) => eprintln!("couldn't write the showcase: {e}"),
                }
                plugins::finish(0);
                return Ok(());
            }
            // the stress test (see src/stress.rs)
            "--stress" => {
                let report = stress::run();
                println!("{report}");
                if let Some(out) = args.next() {
                    let _ = std::fs::write(&out, &report);
                }
                plugins::finish(0);
                return Ok(());
            }
            // every device's own cost (see src/bench.rs)
            "--profile" => {
                let report = bench::device_profile();
                println!("{report}");
                if let Some(out) = args.next() {
                    let _ = std::fs::write(&out, &report);
                }
                plugins::finish(0);
                return Ok(());
            }
            // the engine's before / after numbers (see src/bench.rs)
            "--bench" => {
                let report = bench::run();
                println!("{report}");
                if let Some(out) = args.next() {
                    match std::fs::write(&out, &report) {
                        Ok(()) => println!("written to {out}"),
                        Err(e) => eprintln!("couldn't write {out}: {e}"),
                    }
                }
                plugins::finish(0);
                return Ok(());
            }
            "--help" | "-h" => {
                println!("AbleCraft {}", app::version_text());
                println!("ablecraft [SET.ablecraft] [--arrangement] [--screenshot OUT.png] [--control PORT] [--demo3] [--export OUT.wav|.aiff|.flac|.m4a|.ogg|.mp3] [--bench [REPORT.md]] [--profile [REPORT.md]] [--docs DIR] [--make-demo DIR] [--make-demo3 DIR] [--stress [REPORT.md]] [--mcp [FOLDER]] [--mcp-stdio] [--version]");
                return Ok(());
            }
            "--version" | "-V" => {
                println!("AbleCraft {}", app::version_text());
                return Ok(());
            }
            other => open = Some(PathBuf::from(other)),
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("AbleCraft")
        // the app's id: Linux desktops match the window to `ablecraft.desktop` (and its icon)
        // by it, and X11 names the window's class after it
        .with_app_id("ablecraft")
        .with_inner_size([1440.0, 880.0])
        .with_min_inner_size([900.0, 560.0])
        // AbleCraft draws its own dark title bar, like the original
        .with_decorations(false);
    // AbleCraft's own icon (a clip launcher grid), for the taskbar, the window switcher and
    // the title bar where the system shows one
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    // one AbleCraft at a time (src/single.rs): with one already running, this launch hands it
    // the Set and ends (pictures and ABLECRAFT_MULTI=1 always start a copy of their own)
    if screenshot.is_none() && std::env::var_os("ABLECRAFT_MULTI").is_none() {
        match single::claim(open.as_slice()) {
            single::Start::Handed => return Ok(()),
            single::Start::First(intake) => single::keep(intake),
        }
    }
    if screenshot.is_some() {
        // match the reference window so pictures compare like for like
        viewport = viewport.with_inner_size([2558.0, 1378.0]).with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    // Settings > Display & Input > Graphics: OpenGL, or DirectX / Vulkan / Metal through wgpu
    // (both draw on the graphics card; pictures for checks always use OpenGL)
    // (ABLECRAFT_GRAPHICS=wgpu or =opengl picks one for a run, pictures included)
    let wgpu = match std::env::var("ABLECRAFT_GRAPHICS").ok().as_deref() {
        Some("wgpu") => true,
        Some(_) => false,
        None => screenshot.is_none() && prefs::Prefs::load().graphics == 1,
    };
    let renderer = if wgpu { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow };
    let shots = screenshot.is_some();
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, renderer, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    let result = eframe::run_native(
        "AbleCraft",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, screenshot, open, view_arrange)))),
    );
    // DirectX / Vulkan / Metal couldn't start (a virtual machine, Remote Desktop, an old card):
    // the Graphics setting goes back to OpenGL, so the next start opens - else every start would
    // fail the same way, with no window
    if let Err(e) = &result {
        eprintln!("AbleCraft couldn't open its window: {e}");
        if wgpu && !shots {
            let mut p = prefs::Prefs::load();
            if p.graphics == 1 {
                p.graphics = 0;
                p.save();
                eprintln!("Graphics set back to OpenGL: start AbleCraft again");
            }
        }
    }
    // following the borrowed AudioCraft pattern: every plug-in instance was dropped with the app;
    // release the VST3 factories and run each module's exit on the main thread, and when a
    // plug-in binary was ever loaded, end the process without running the plug-ins' DLL detach
    // code (some deadlock there) - logged first, and with code 1 when the window failed
    if let Err(e) = &result {
        log::error!("AbleCraft couldn't open its window: {e}");
    }
    plugins::finish(if result.is_err() { 1 } else { 0 });
    result
}

/// The app icon, built into the program (assets/icon/ablecraft-256.png).
fn app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(include_bytes!("../assets/icon/ablecraft-256.png"), image::ImageFormat::Png).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

#[cfg(test)]
mod icon_tests {
    #[test]
    fn the_app_icon_is_built_in_and_square() {
        let icon = super::app_icon().expect("icon decodes");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // the corners are see-through (a rounded tile), the middle isn't
        assert_eq!(icon.rgba[3], 0);
        let mid = ((128 * 256) + 128) * 4;
        assert_eq!(icon.rgba[mid + 3], 255);
    }
}

#[cfg(test)]
mod packaging_tests {
    /// The repo packer copies only what `build-files.txt` lists; a checkout of that must build.
    /// Every file and folder the build reads has to be on the list (the person's GitHub copy
    /// once lacked `docs/`, which the manual is built from, and didn't build).
    #[test]
    fn the_packing_list_holds_everything_the_build_reads() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // (a packed copy may leave the list itself out: nothing to check then)
        let Ok(list) = std::fs::read_to_string(root.join("build-files.txt")) else { return };
        let listed: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!')).map(|l| l.trim_end_matches('/')).collect();
        let covered = |path: &str| listed.iter().any(|l| path == *l || path.starts_with(&format!("{l}/")));
        for needed in ["Cargo.toml", "Cargo.lock", ".cargo/config.toml", "build.rs", "src", "vendor/crates", "vendor/soundcraft-dsp", "vendor/soundcraft-clap-host", "vendor/soundcraft-vst3-host", "BUILDING.md", "build-linux.sh"] {
            assert!(covered(needed), "build-files.txt leaves out {needed}");
        }
        // every file the code builds in (include_str! / include_bytes!, the manual's chapters)
        let mut checked = 0;
        for dir in ["src", "vendor/soundcraft-dsp/src", "vendor/soundcraft-clap-host/src", "vendor/soundcraft-vst3-host/src"] {
            let mut stack = vec![root.join(dir)];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                        continue;
                    }
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    let mut refs: Vec<std::path::PathBuf> = vec![];
                    for key in ["include_str!(\"", "include_bytes!(\""] {
                        for part in text.split(key).skip(1) {
                            if let Some(rel) = part.split('"').next() {
                                refs.push(p.parent().unwrap().join(rel));
                            }
                        }
                    }
                    for part in text.split("chapter!(\"").skip(1) {
                        if let Some(file) = part.split('"').nth(2) {
                            refs.push(p.parent().unwrap().join("../docs").join(file));
                        }
                    }
                    for r in refs {
                        let Ok(abs) = r.canonicalize() else { panic!("{} builds in {}, which is missing", p.display(), r.display()) };
                        let rel = abs.strip_prefix(root.canonicalize().unwrap()).unwrap().to_string_lossy().replace('\\', "/");
                        assert!(covered(&rel), "{rel} is built in but build-files.txt leaves it out");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 20, "only {checked} built-in files found");
    }

    /// Every vendored crate still has every file its `.cargo-checksum.json` lists. A copy once
    /// lost `vendor/crates/cc/src/target/` (a folder named like build output): Windows kept
    /// building from its cache, but a fresh Linux build stopped on the missing files.
    #[test]
    fn every_vendored_crate_is_whole() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/crates");
        let Ok(dirs) = std::fs::read_dir(&root) else { return };
        let (mut crates, mut missing) = (0, Vec::new());
        for d in dirs.flatten() {
            let Ok(text) = std::fs::read_to_string(d.path().join(".cargo-checksum.json")) else { continue };
            let json: serde_json::Value = serde_json::from_str(&text).expect("checksum file parses");
            crates += 1;
            for f in json["files"].as_object().into_iter().flat_map(|m| m.keys()) {
                if !d.path().join(f).is_file() {
                    missing.push(format!("{}/{f}", d.file_name().to_string_lossy()));
                }
            }
        }
        assert!(crates > 100, "only {crates} vendored crates found");
        assert!(missing.is_empty(), "vendored files missing: {missing:?}");
    }
}
