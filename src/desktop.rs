//! Linux: the `.ablecraft` file type and the app-menu entry, registered for this user when the
//! program starts and they aren't there yet. `install.sh` sets them up too, but the AppImage and
//! a program just unpacked and run never did, so a Set showed as a plain text file and opening
//! it didn't open AbleCraft. Nothing is written when they are already in place; an entry made
//! by `install.sh` is left alone unless the program it names is gone (an AppImage moved).

use std::path::{Path, PathBuf};

/// The program's own file, to be started again later by something else (the desktop's app-menu
/// entry, an assistant's setup): an AppImage runs from a temporary mount that goes when it
/// closes, so there it is the AppImage itself (#1080).
pub fn program_file() -> Option<PathBuf> {
    program_file_from(std::env::var_os("APPIMAGE").map(PathBuf::from), std::env::var_os("APPDIR").map(PathBuf::from), std::env::current_exe().ok())
}

/// `appimage` and `mount` as the AppImage sets them (`APPIMAGE`, `APPDIR`): they are ours only
/// while the running program is in that mount - a program started from another AppImage (a
/// terminal) inherits them.
fn program_file_from(appimage: Option<PathBuf>, mount: Option<PathBuf>, exe: Option<PathBuf>) -> Option<PathBuf> {
    match (appimage, mount) {
        (Some(a), Some(m)) if exe.as_ref().is_none_or(|e| e.starts_with(&m)) => Some(a),
        (Some(a), None) => Some(a),
        _ => exe,
    }
}

#[cfg(test)]
mod program_file_tests {
    use super::*;

    /// Inside its AppImage AbleCraft is started again as the AppImage, elsewhere as itself
    /// (#1080).
    #[test]
    fn an_appimage_is_named_not_its_mount() {
        let p = |s: &str| Some(PathBuf::from(s));
        assert_eq!(program_file_from(p("/home/me/AbleCraft.AppImage"), p("/tmp/.mount_Able1"), p("/tmp/.mount_Able1/usr/bin/ablecraft")), p("/home/me/AbleCraft.AppImage"));
        assert_eq!(program_file_from(p("/home/me/Term.AppImage"), p("/tmp/.mount_Term"), p("/usr/bin/ablecraft")), p("/usr/bin/ablecraft"));
        assert_eq!(program_file_from(None, None, p("/usr/bin/ablecraft")), p("/usr/bin/ablecraft"));
    }
}

const MIME_XML: &str = include_str!("../assets/linux/ablecraft-mime.xml");
const DESKTOP: &str = include_str!("../assets/linux/ablecraft.desktop");
const ICON_256: &[u8] = include_bytes!("../assets/icon/ablecraft-256.png");

/// What `register` changed, so the desktop's caches are brought up to date for those only.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    pub mime: bool,
    pub desktop: bool,
    pub icon: bool,
    pub cache: bool,
}

/// The applications folder's `mimeinfo.cache` with AbleCraft named for `.ablecraft` Sets, its
/// other lines kept (`None`: it already says so). Without this line - on a system with no
/// `update-desktop-database` to write it, such as a plain Fedora - the desktop knew the file
/// type but no program for it. Worked on as bytes: the file is every program's, and a line
/// another tool wrote that isn't UTF-8 is kept as it is (#1041: read as text it made the whole
/// file empty, and every other program's defaults were wiped).
fn cache_with_ablecraft(old: &[u8]) -> Option<Vec<u8>> {
    const KEY: &[u8] = b"application/x-ablecraft=";
    // (lines as `str::lines` makes them: split at \n, a \r before it left out, no empty last one)
    let mut lines: Vec<Vec<u8>> = old.split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect();
    if old.is_empty() || old.ends_with(b"\n") {
        lines.pop();
    }
    if lines.iter().any(|l| l.strip_prefix(KEY).is_some_and(|v| v.split(|&b| b == b';').any(|e| e == b"ablecraft.desktop"))) {
        return None;
    }
    lines.retain(|l| !l.starts_with(KEY));
    let at = match lines.iter().position(|l| l.trim_ascii() == b"[MIME Cache]") {
        Some(i) => i + 1,
        None => {
            lines.insert(0, b"[MIME Cache]".to_vec());
            1
        }
    };
    lines.insert(at, [KEY, b"ablecraft.desktop;"].concat());
    Some(lines.iter().flat_map(|l| l.iter().copied().chain(std::iter::once(b'\n'))).collect())
}

/// The desktop entry, starting `exe` with the file it is given.
fn desktop_entry(exe: &Path) -> String {
    let mut s: String = DESKTOP.lines().filter(|l| !l.starts_with("Exec=")).map(|l| format!("{l}\n")).collect();
    s.push_str(&format!("Exec=\"{}\" %f\n", exec_quoted(&exe.display().to_string())));
    s
}

/// A path as the inside of a quoted `Exec=` argument, escaped as the Desktop Entry spec asks:
/// `"`, `` ` ``, `$` and `\` take a backslash, then every backslash is doubled (the string-value
/// escape, applied before the quoting rule), and `%` is doubled (field codes) - else a path
/// holding them broke the entry (#607).
fn exec_quoted(path: &str) -> String {
    let mut quoted = String::new();
    for c in path.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.replace('\\', "\\\\").replace('%', "%%")
}

/// The program a desktop entry starts (its `Exec=` line's first argument, unescaped).
fn entry_program(entry: &str) -> Option<PathBuf> {
    let raw = entry.lines().find_map(|l| l.strip_prefix("Exec="))?.trim();
    // the string-value escape first (`\\` is one backslash)
    let mut line = String::new();
    let mut it = raw.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('s') => line.push(' '),
                Some('n') => line.push('\n'),
                Some('t') => line.push('\t'),
                Some('r') => line.push('\r'),
                Some(o) => line.push(o),
                None => {}
            }
        } else {
            line.push(c);
        }
    }
    let prog = match line.strip_prefix('"') {
        // a quoted argument: up to the closing quote, a backslash taking the next character
        Some(rest) => {
            let mut out = String::new();
            let mut it = rest.chars();
            loop {
                match it.next()? {
                    '"' => break,
                    '\\' => out.push(it.next()?),
                    c => out.push(c),
                }
            }
            out
        }
        None => line.split_whitespace().next()?.to_string(),
    };
    Some(PathBuf::from(prog.replace("%%", "%")))
}

/// Writes one registration file whole or not at all (the shared `mimeinfo.cache` holds every
/// program's file types: half-written, the desktop lost them all - #609).
fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    crate::files::write_atomic(path, bytes).map_err(std::io::Error::other)
}

/// Puts the file type, the menu entry and the icon under `data` (the user's
/// `$XDG_DATA_HOME`, usually `~/.local/share`) where they are missing or out of date.
pub fn register(data: &Path, exe: &Path) -> std::io::Result<Changed> {
    let mut ch = Changed::default();
    let mime = data.join("mime").join("packages").join("ablecraft-mime.xml");
    if std::fs::read_to_string(&mime).ok().as_deref() != Some(MIME_XML) {
        std::fs::create_dir_all(mime.parent().unwrap_or(data))?;
        put(&mime, MIME_XML.as_bytes())?;
        ch.mime = true;
    }
    let entry = data.join("applications").join("ablecraft.desktop");
    let keep = std::fs::read_to_string(&entry).ok().and_then(|e| entry_program(&e)).is_some_and(|p| p.exists());
    if !keep {
        std::fs::create_dir_all(entry.parent().unwrap_or(data))?;
        put(&entry, desktop_entry(exe).as_bytes())?;
        ch.desktop = true;
    }
    let icon = data.join("icons").join("hicolor").join("256x256").join("apps").join("ablecraft.png");
    // (by its content, as the file type: a new icon never reached those who had the old one - #1785)
    if std::fs::read(&icon).ok().as_deref() != Some(ICON_256) {
        std::fs::create_dir_all(icon.parent().unwrap_or(data))?;
        put(&icon, ICON_256)?;
        ch.icon = true;
    }
    let cache = data.join("applications").join("mimeinfo.cache");
    // (not there yet: made; there but unreadable: left alone - another program's file, which
    // would be replaced with AbleCraft's line only - #1041)
    let old = match std::fs::read(&cache) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(vec![]),
        Err(_) => None,
    };
    if let Some(new) = old.and_then(|o| cache_with_ablecraft(&o)) {
        std::fs::create_dir_all(cache.parent().unwrap_or(data))?;
        put(&cache, &new)?;
        ch.cache = true;
    }
    Ok(ch)
}

/// The person's own data folder, by the environment's variables (read by `var`): one set to nothing or to a
/// relative folder counts as not set, as the XDG standard says - the files went into whatever folder
/// AbleCraft was started from (#1694).
fn data_dir(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let dir = |k: &str| crate::prefs::env_dir(var(k)).filter(|d| d.is_absolute());
    dir("XDG_DATA_HOME").or_else(|| Some(dir("HOME")?.join(".local").join("share")))
}

/// At start-up (the window only), on a thread of its own: registers the file type for this
/// user, then refreshes the desktop's databases for what changed. Skipped off Linux, for a run
/// with its own home (`ABLECRAFT_HOME`: tests, try-outs, portable use) and when
/// `ABLECRAFT_NO_DESKTOP_FILES` is set.
pub fn register_in_background() {
    if !cfg!(target_os = "linux") || crate::prefs::env_dir(std::env::var_os("ABLECRAFT_HOME")).is_some() || std::env::var_os("ABLECRAFT_NO_DESKTOP_FILES").is_some() {
        return;
    }
    std::thread::spawn(|| {
        let Some(data) = data_dir(|k| std::env::var_os(k)) else { return };
        let Some(exe) = program_file() else { return };
        match register(&data, &exe) {
            Ok(ch) => {
                let run = |prog: &str, arg: PathBuf| {
                    let _ = std::process::Command::new(prog).arg(arg).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
                };
                if ch.mime {
                    log::info!("registered the .ablecraft file type in {}", data.display());
                    run("update-mime-database", data.join("mime"));
                }
                if ch.desktop {
                    run("update-desktop-database", data.join("applications"));
                }
            }
            Err(e) => log::warn!("couldn't register the .ablecraft file type: {e}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The person's data folder is `XDG_DATA_HOME`, else the one in their home - never a relative one, or
    /// one of an empty home, which is a folder where AbleCraft was started (#1694).
    #[test]
    fn the_data_folder_is_never_a_relative_one() {
        let home = std::env::temp_dir();
        let xdg = home.join("xdg");
        let with = |x: Option<&Path>, h: Option<&Path>| data_dir(|k| if k == "HOME" { h } else { x }.map(|p| p.as_os_str().to_owned()));
        let own = Some(home.join(".local").join("share"));
        assert_eq!(with(Some(&xdg), Some(&home)), Some(xdg.clone()));
        for bad in [Some(Path::new("share")), Some(Path::new("")), None] {
            assert_eq!(with(bad, Some(&home)), own, "{bad:?}");
            assert_eq!(with(bad, bad), None, "{bad:?}");
        }
    }

    /// The file type, entry and icon are written once; a second start changes nothing; an
    /// entry naming a program that is gone (a moved AppImage) is written again, one naming a
    /// program that is there (from install.sh) is kept.
    #[test]
    fn the_file_type_is_registered_once_and_kept_up_to_date() {
        let td = crate::test_dir::TestDir::new("desktop-files");
        let dir = td.path().to_path_buf();
        let exe = dir.join("AbleCraft.AppImage");
        std::fs::write(&exe, b"x").unwrap();
        let first = register(&dir, &exe).unwrap();
        assert_eq!(first, Changed { mime: true, desktop: true, icon: true, cache: true });
        // the desktop's index names AbleCraft for the file type, and keeps what else it held
        let cache = std::fs::read_to_string(dir.join("applications/mimeinfo.cache")).unwrap();
        assert!(cache.contains("application/x-ablecraft=ablecraft.desktop;"));
        // a path with the characters the Desktop Entry spec escapes reads back as itself (#607)
        for odd in ["/home/u/Apps/AbleCraft 100%.AppImage", "/home/u/$apps/Able\"Craft`x`.AppImage", "/opt/a\\b/ablecraft"] {
            let e = desktop_entry(Path::new(odd));
            assert_eq!(entry_program(&e).as_deref(), Some(Path::new(odd)), "{e}");
            let exec = e.lines().find(|l| l.starts_with("Exec=")).unwrap();
            assert!(exec.match_indices('$').all(|(i, _)| exec[..i].ends_with('\\')) && exec.matches('%').count() % 2 == 1, "escaped: {exec}");
        }
        let merged = String::from_utf8(cache_with_ablecraft(b"[MIME Cache]\ntext/plain=gedit.desktop;\napplication/x-ablecraft=other.desktop;\n").unwrap()).unwrap();
        assert!(merged.contains("text/plain=gedit.desktop;") && merged.contains("application/x-ablecraft=ablecraft.desktop;") && !merged.contains("other.desktop"));
        let mime = std::fs::read_to_string(dir.join("mime/packages/ablecraft-mime.xml")).unwrap();
        assert!(mime.contains("*.ablecraft") && mime.contains("application/x-ablecraft"));
        let entry = std::fs::read_to_string(dir.join("applications/ablecraft.desktop")).unwrap();
        assert!(entry.contains("MimeType=application/x-ablecraft;"));
        assert_eq!(entry_program(&entry).as_deref(), Some(exe.as_path()));
        assert_eq!(entry.matches("Exec=").count(), 1);
        assert_eq!(register(&dir, &exe).unwrap(), Changed::default(), "nothing to do the second time");
        // (an older AbleCraft's icon is replaced - #1785)
        let icon = dir.join("icons/hicolor/256x256/apps/ablecraft.png");
        std::fs::write(&icon, b"an older icon").unwrap();
        assert_eq!(register(&dir, &exe).unwrap(), Changed { icon: true, ..Changed::default() });
        assert_eq!(std::fs::read(&icon).unwrap(), ICON_256);
        // the AppImage moved: the entry follows it
        let moved = dir.join("Apps").join("AbleCraft.AppImage");
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::rename(&exe, &moved).unwrap();
        assert!(register(&dir, &moved).unwrap().desktop);
        // an entry from install.sh naming a program that is there stays
        let installed = dir.join("bin").join("ablecraft");
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, b"x").unwrap();
        std::fs::write(dir.join("applications/ablecraft.desktop"), desktop_entry(&installed)).unwrap();
        assert!(!register(&dir, &moved).unwrap().desktop);
        assert_eq!(entry_program(&std::fs::read_to_string(dir.join("applications/ablecraft.desktop")).unwrap()).as_deref(), Some(installed.as_path()));
    }
}

/// The shared mimeinfo.cache is replaced whole (written beside it, then put in its place), not
/// rewritten in place: a crash mid-write leaves the old file, never a cut one (#609). A hard link
/// to the old file shows which: replaced, the link keeps the old contents.
#[cfg(test)]
mod atomic_tests {
    use super::*;

    /// A mimeinfo.cache holding a line that isn't UTF-8 (another tool's) keeps that line,
    /// byte for byte, with AbleCraft's added (#1041: read as text it came out empty, and only
    /// AbleCraft's line was left).
    #[test]
    fn a_mime_cache_line_that_isnt_utf8_is_kept() {
        let td = crate::test_dir::TestDir::new("desktop-bytes");
        let dir = td.path().to_path_buf();
        let exe = dir.join("AbleCraft.AppImage");
        std::fs::write(&exe, b"x").unwrap();
        let apps = dir.join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        let cache = apps.join("mimeinfo.cache");
        std::fs::write(&cache, b"[MIME Cache]\ntext/plain=g\xffedit.desktop;\n").unwrap();
        assert!(register(&dir, &exe).unwrap().cache);
        let new = std::fs::read(&cache).unwrap();
        let has = |line: &[u8]| new.split(|&b| b == b'\n').any(|l| l == line);
        assert!(has(b"text/plain=g\xffedit.desktop;"), "the other program's line kept: {:?}", String::from_utf8_lossy(&new));
        assert!(has(b"application/x-ablecraft=ablecraft.desktop;"), "AbleCraft's added");
    }

    #[test]
    fn the_shared_mime_cache_is_replaced_not_rewritten_in_place() {
        let td = crate::test_dir::TestDir::new("desktop-atomic");
        let dir = td.path().to_path_buf();
        let exe = dir.join("AbleCraft.AppImage");
        std::fs::write(&exe, b"x").unwrap();
        let apps = dir.join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        let cache = apps.join("mimeinfo.cache");
        let old = "[MIME Cache]\ntext/plain=gedit.desktop;\n";
        std::fs::write(&cache, old).unwrap();
        let link = dir.join("old-cache-link");
        if std::fs::hard_link(&cache, &link).is_err() {
            eprintln!("no hard links on this file system: skipped");
            return;
        }
        assert!(register(&dir, &exe).unwrap().cache);
        let new = std::fs::read_to_string(&cache).unwrap();
        assert!(new.contains("application/x-ablecraft=ablecraft.desktop;") && new.contains("text/plain=gedit.desktop;"), "{new}");
        assert_eq!(std::fs::read_to_string(&link).unwrap(), old, "the old file was rewritten in place, not replaced");
    }
}

/// `install.sh` run as the download runs it, in a home of its own.
#[cfg(all(test, target_os = "linux"))]
mod install_script_tests {
    use std::ffi::OsStr;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    /// A download unpacked in `root`: install.sh at its top, `program` beside it, the assets it
    /// copies. Its folder.
    fn download(root: &Path, program: &[u8]) -> PathBuf {
        let src = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dl = root.join("download");
        std::fs::create_dir_all(dl.join("assets/linux")).unwrap();
        std::fs::create_dir_all(dl.join("assets/icon/hicolor/48x48/apps")).unwrap();
        std::fs::copy(src.join("assets/linux/install.sh"), dl.join("install.sh")).unwrap();
        for f in ["ablecraft.desktop", "ablecraft-mime.xml"] {
            std::fs::copy(src.join("assets/linux").join(f), dl.join("assets/linux").join(f)).unwrap();
        }
        std::fs::write(dl.join("assets/icon/hicolor/48x48/apps/ablecraft.png"), b"png").unwrap();
        std::fs::write(dl.join("ablecraft"), program).unwrap();
        std::fs::set_permissions(dl.join("ablecraft"), std::fs::Permissions::from_mode(0o755)).unwrap();
        dl
    }

    /// Runs `script` (an install.sh) with `args` in the home folder `home`, with `env` set too;
    /// it must succeed.
    fn run_script(script: &Path, home: &Path, args: &[&OsStr], env: &[(&str, &Path)]) {
        let out = output_of(script, home, args, env);
        assert!(out.status.success(), "install.sh: {}", String::from_utf8_lossy(&out.stderr));
    }

    /// As `run_script`, whatever comes of it.
    fn output_of(script: &Path, home: &Path, args: &[&OsStr], env: &[(&str, &Path)]) -> std::process::Output {
        std::process::Command::new("sh")
            .arg(script)
            .args(args)
            .env("HOME", home)
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("ABLECRAFT_VERSION")
            .env_remove("CDPATH")
            .envs(env.iter().copied())
            .current_dir(script.parent().unwrap())
            .stdin(std::process::Stdio::null())
            .output()
            .expect("sh runs")
    }

    /// A folder named `ablecraft` where the program is to go (the source, cloned) stops the
    /// install before anything is copied, and an install an older script made that way is taken
    /// out by --remove, the folder's own files kept (#1309).
    #[test]
    fn a_folder_in_the_programs_place_stops_the_install() {
        let td = crate::test_dir::TestDir::new("install-sh-folder");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n");
        std::fs::write(dl.join("VERSION"), "1.0.0\n").unwrap();
        let (home, bin) = (root.join("home"), root.join("bin"));
        let clone = bin.join("ablecraft");
        std::fs::create_dir_all(&clone).unwrap();
        std::fs::write(clone.join("README.md"), "mine").unwrap();
        let script = dl.join("install.sh");
        let out = output_of(&script, &home, &[OsStr::new("--dir"), bin.as_os_str()], &[]);
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(!out.status.success() && said.contains("is a folder"), "{said}");
        assert_eq!((std::fs::read_dir(&clone).unwrap().count(), std::fs::read_dir(&bin).unwrap().count()), (1, 1), "nothing copied");
        assert!(!home.join(".local/share/applications/ablecraft.desktop").exists(), "no menu entry");
        // (as the script before left it)
        std::fs::write(clone.join("ablecraft.new"), "program").unwrap();
        std::fs::create_dir_all(home.join(".config/AbleCraft")).unwrap();
        std::fs::write(home.join(".config/AbleCraft/install.conf"), format!("dir={}\nversion=1.0.0\n", bin.display())).unwrap();
        run_script(&script, &home, &[OsStr::new("--remove")], &[]);
        assert!(!clone.join("ablecraft.new").exists() && clone.join("README.md").exists());
        assert!(!home.join(".config/AbleCraft/install.conf").exists());
    }

    /// Started with CDPATH set, by a short path and for a folder given by a short path, the install
    /// goes where it was told and remembers it whole: each folder came out twice over, or was another
    /// one (#1664).
    #[test]
    fn a_cdpath_of_the_persons_own_leads_nowhere_else() {
        let td = crate::test_dir::TestDir::new("install-sh-cdpath");
        let root = std::fs::canonicalize(td.path()).unwrap();
        let dl = download(&root, b"#!/bin/sh\n");
        std::fs::write(dl.join("VERSION"), "1.0.0\n").unwrap();
        // (folders of the same names where CDPATH leads)
        let (home, other) = (root.join("home"), root.join("other"));
        for d in ["Apps", "download"] {
            std::fs::create_dir_all(other.join(d)).unwrap();
        }
        for there in [false, true] {
            let apps = root.join("Apps");
            if there {
                std::fs::create_dir_all(&apps).unwrap();
            }
            let out = std::process::Command::new("sh")
                .args(["download/install.sh", "--dir", "Apps"])
                .current_dir(&root)
                .env("HOME", &home)
                .env("CDPATH", format!("{}:.", other.display()))
                .env_remove("XDG_DATA_HOME")
                .env_remove("XDG_CONFIG_HOME")
                .stdin(std::process::Stdio::null())
                .output()
                .expect("sh runs");
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            assert!(apps.join("ablecraft").is_file(), "where it was told");
            assert_eq!(std::fs::read_dir(other.join("Apps")).unwrap().count(), 0, "and nowhere else");
            let state = std::fs::read_to_string(home.join(".config/AbleCraft/install.conf")).unwrap();
            assert_eq!(state, format!("dir={}\nversion=1.0.0\n", apps.display()));
            let menu = std::fs::read_to_string(home.join(".local/share/applications/ablecraft.desktop")).unwrap();
            assert!(menu.contains(&format!("\nExec=\"{}/ablecraft\" %f\n", apps.display())), "{menu}");
            std::fs::remove_dir_all(&apps).unwrap();
        }
    }

    /// An install that doesn't happen - a path the menu entry can't hold, no program to copy, a No to
    /// its question - makes no folder (#1671).
    #[test]
    fn an_install_that_stops_leaves_no_folder() {
        let td = crate::test_dir::TestDir::new("install-sh-stops");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n");
        std::fs::write(dl.join("VERSION"), "1.0.0\n").unwrap();
        let (home, script) = (root.join("home"), dl.join("install.sh"));
        std::fs::create_dir_all(&home).unwrap();
        let dollar = root.join("My $Apps");
        let out = output_of(&script, &home, &[OsStr::new("--dir"), dollar.as_os_str()], &[]);
        assert!(!out.status.success() && !dollar.exists(), "a $ in it");
        install(&dl, &home, &[], "1.0.0");
        let new = root.join("New/Place");
        // (a terminal to answer No in, where there is the program that makes one)
        if std::process::Command::new("script").arg("--version").output().is_ok_and(|o| o.status.success()) {
            use std::io::Write;
            let mut run = std::process::Command::new("script")
                .args(["-qec", &format!("sh '{}' --dir '{}'", script.display(), new.display()), "/dev/null"])
                .env("HOME", &home)
                .env_remove("XDG_DATA_HOME")
                .env_remove("XDG_CONFIG_HOME")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            run.stdin.take().unwrap().write_all(b"n\n").unwrap();
            let said = String::from_utf8_lossy(&run.wait_with_output().unwrap().stdout).into_owned();
            assert!(said.contains("Install it again?") && !said.contains("in the app menu"), "{said}");
            assert!(!root.join("New").exists(), "after a No");
        }
        std::fs::remove_file(dl.join("ablecraft")).unwrap();
        let out = output_of(&script, &home, &[OsStr::new("--dir"), new.as_os_str()], &[("CARGO_TARGET_DIR", &root)]);
        assert!(!out.status.success() && !root.join("New").exists(), "no program to copy");
    }

    /// Moved into a new folder and stopped half way - the icons can't be written - the new place is known:
    /// the next update goes there, and --remove takes it away. It was written down last, and forgotten
    /// (#1859).
    #[test]
    fn an_install_that_stops_half_way_is_remembered() {
        let td = crate::test_dir::TestDir::new("install-sh-half");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n");
        let (home, apps, script) = (root.join("home"), root.join("Apps"), dl.join("install.sh"));
        install(&dl, &home, &[], "1.0.0");
        let old = home.join(".local/bin/ablecraft");
        assert!(old.is_file());
        // (a file where the icons' folder should be: nobody can make it, root neither)
        let data = root.join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("icons"), "").unwrap();
        std::fs::write(dl.join("VERSION"), "2.0.0\n").unwrap();
        let out = output_of(&script, &home, &[OsStr::new("--dir"), apps.as_os_str()], &[("XDG_DATA_HOME", &data)]);
        assert!(!out.status.success() && apps.join("ablecraft").is_file() && !old.exists());
        let state = home.join(".config/AbleCraft/install.conf");
        assert_eq!(std::fs::read_to_string(&state).unwrap(), format!("dir={}\nversion=2.0.0\n", apps.display()));
        run_script(&script, &home, &[], &[]);
        assert!(!old.exists(), "no second copy");
        run_script(&script, &home, &[OsStr::new("--remove")], &[]);
        assert!(!apps.join("ablecraft").exists() && !state.exists());
    }

    /// A copy that fails half way, as on a full disk, leaves no part of the program and the install before
    /// it as it was; one an older script left goes with --remove (#1869).
    #[test]
    fn a_copy_that_fails_leaves_nothing() {
        let td = crate::test_dir::TestDir::new("install-sh-part");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n# 1\n");
        let (home, script) = (root.join("home"), dl.join("install.sh"));
        install(&dl, &home, &[], "1.0.0");
        let (bin, state) = (home.join(".local/bin"), home.join(".config/AbleCraft/install.conf"));
        let was = std::fs::read(&state).unwrap();
        // (a `cp` that writes a part and stops)
        let fake = root.join("fake");
        std::fs::create_dir_all(&fake).unwrap();
        std::fs::write(fake.join("cp"), "#!/bin/sh\nprintf part > \"$2\"\necho 'no space left' >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(fake.join("cp"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::join_paths(std::iter::once(fake).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap()))).unwrap();
        std::fs::write(dl.join("ablecraft"), b"#!/bin/sh\n# 2\n").unwrap();
        std::fs::write(dl.join("VERSION"), "2.0.0\n").unwrap();
        let out = output_of(&script, &home, &[], &[("PATH", Path::new(&path))]);
        assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("no space left"));
        assert!(!bin.join("ablecraft.new").exists(), "no part of it");
        assert_eq!((std::fs::read(bin.join("ablecraft")).unwrap(), std::fs::read(&state).unwrap()), (b"#!/bin/sh\n# 1\n".to_vec(), was));
        std::fs::write(bin.join("ablecraft.new"), "part").unwrap();
        run_script(&script, &home, &[OsStr::new("--remove")], &[]);
        assert_eq!(std::fs::read_dir(&bin).unwrap().count(), 0, "all of it gone");
    }

    /// Anything after the options it knows is refused, and nothing installed or removed (#1672).
    #[test]
    fn what_follows_an_option_is_not_passed_over() {
        let td = crate::test_dir::TestDir::new("install-sh-more");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n");
        let (home, apps) = (root.join("home"), root.join("Apps"));
        install(&dl, &home, &[OsStr::new("--dir"), apps.as_os_str()], "1.0.0");
        std::fs::write(dl.join("VERSION"), "2.0.0\n").unwrap();
        let (dir, remove) = (OsStr::new("--dir"), OsStr::new("--remove"));
        for args in [&[dir, apps.as_os_str(), remove][..], &[remove, dir, apps.as_os_str()], &[remove, remove]] {
            let out = output_of(&dl.join("install.sh"), &home, args, &[]);
            let said = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(!out.status.success() && said.contains("Usage:"), "{args:?}: {said}");
            assert!(apps.join("ablecraft").is_file(), "{args:?}: still there");
            let state = std::fs::read_to_string(home.join(".config/AbleCraft/install.conf")).unwrap();
            assert!(state.contains("version=1.0.0"), "{args:?}: {state}");
        }
    }

    /// An XDG folder that isn't a whole path is passed over, as the program does; one that is, is
    /// used (#1673).
    #[test]
    fn only_a_whole_xdg_path_is_used() {
        let td = crate::test_dir::TestDir::new("install-sh-xdg");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n");
        std::fs::write(dl.join("VERSION"), "1.0.0\n").unwrap();
        let (home, script) = (root.join("home"), dl.join("install.sh"));
        run_script(&script, &home, &[], &[("XDG_DATA_HOME", Path::new(".local/share")), ("XDG_CONFIG_HOME", Path::new(".config"))]);
        assert!(!dl.join(".local").exists() && !dl.join(".config").exists(), "nothing beside the script");
        assert!(home.join(".local/share/applications/ablecraft.desktop").is_file() && home.join(".config/AbleCraft/install.conf").is_file());
        let (data, config) = (root.join("data"), root.join("config"));
        run_script(&script, &home, &[], &[("XDG_DATA_HOME", &data), ("XDG_CONFIG_HOME", &config)]);
        assert!(data.join("applications/ablecraft.desktop").is_file() && config.join("AbleCraft/install.conf").is_file());
    }

    /// The download `dl`, as `version`, installed in the home folder `home` with `args`.
    fn install(dl: &Path, home: &Path, args: &[&OsStr], version: &str) {
        std::fs::write(dl.join("VERSION"), format!("{version}\n")).unwrap();
        run_script(&dl.join("install.sh"), home, args, &[]);
    }

    /// Installed with --dir through a link to a folder, then updated with --dir naming the folder
    /// itself: the new copy stays (it was taken for the old one and removed - #689).
    #[test]
    fn an_update_through_another_path_keeps_the_program() {
        let td = crate::test_dir::TestDir::new("install-sh");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n");
        // a folder, and a link to it
        let real = root.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let home = root.join("home");
        let run = |dir: &std::path::Path| install(&dl, &home, &[OsStr::new("--dir"), dir.as_os_str()], "1.0.0");
        run(&link);
        assert!(real.join("ablecraft").exists(), "installed through the link");
        run(&real);
        assert!(real.join("ablecraft").exists(), "the update through the folder itself keeps the program");
    }

    /// An update remembers where AbleCraft was installed: installed with --dir, a later install
    /// without it updates that copy, in that folder, and writes down the folder and the version
    /// (#342).
    #[test]
    fn an_update_goes_where_the_last_install_went() {
        let td = crate::test_dir::TestDir::new("install-sh-remember");
        let root = td.path().to_path_buf();
        let dl = download(&root, b"#!/bin/sh\n# 1\n");
        let home = root.join("home");
        let chosen = root.join("Apps");
        install(&dl, &home, &[OsStr::new("--dir"), chosen.as_os_str()], "1.0.1");
        // the update: a newer program, no --dir
        std::fs::write(dl.join("ablecraft"), b"#!/bin/sh\n# 2\n").unwrap();
        install(&dl, &home, &[], "1.0.2");
        let installed = std::fs::read(chosen.join("ablecraft")).expect("the program in the chosen folder");
        assert_eq!(installed, b"#!/bin/sh\n# 2\n", "the update replaced it there");
        assert!(!home.join(".local/bin/ablecraft").exists(), "no second copy in the standard folder");
        let state = std::fs::read_to_string(home.join(".config/AbleCraft/install.conf")).expect("what the install wrote down");
        assert!(state.contains(&format!("dir={}", chosen.display())) && state.contains("version=1.0.2"), "{state}");
    }

    /// Installed from the source folder (no VERSION file), the version recorded is the program's
    /// own - built two commits ago, it isn't what the folder counts now (#1193) - or, when it
    /// doesn't say, the one the packages count: major.minor.<commits>, not Cargo.toml's base
    /// (#692).
    #[test]
    fn a_source_install_records_the_programs_version() {
        let state = source_install("install-sh-own", b"#!/bin/sh\necho 'AbleCraft 1.2.1 (alpha)'\n");
        assert!(state.contains("version=1.2.1\n"), "the program's own - {state}");
        let state = source_install("install-sh-src", b"#!/bin/sh\n");
        assert!(state.contains("version=1.2.2\n"), "two commits: 1.2.2 - {state}");
    }

    /// Installs `program` from a source folder with two commits; what the install wrote down.
    fn source_install(name: &str, program: &[u8]) -> String {
        let td = crate::test_dir::TestDir::new(name);
        let root = td.path().to_path_buf();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // a source folder: the script in assets/linux, tools/version.sh, Cargo.toml, two commits
        let tree = root.join("tree");
        for d in ["assets/linux", "assets/icon/hicolor/48x48/apps", "tools"] {
            std::fs::create_dir_all(tree.join(d)).unwrap();
        }
        for f in ["assets/linux/install.sh", "assets/linux/ablecraft.desktop", "assets/linux/ablecraft-mime.xml", "tools/version.sh"] {
            std::fs::copy(src.join(f), tree.join(f)).unwrap();
        }
        std::fs::write(tree.join("assets/icon/hicolor/48x48/apps/ablecraft.png"), b"png").unwrap();
        std::fs::write(tree.join("Cargo.toml"), "[package]\nname = \"x\"\nversion = \"1.2.0\"\n").unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).current_dir(&tree).output().is_ok_and(|o| o.status.success());
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "one"]);
        git(&["commit", "-q", "--allow-empty", "-m", "two"]);
        // the build it installs (where CARGO_TARGET_DIR says)
        let target = root.join("target");
        std::fs::create_dir_all(target.join("release")).unwrap();
        std::fs::write(target.join("release/ablecraft"), program).unwrap();
        std::fs::set_permissions(target.join("release/ablecraft"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let home = root.join("home");
        run_script(&tree.join("assets/linux/install.sh"), &home, &[OsStr::new("--dir"), root.join("bin").as_os_str()], &[("CARGO_TARGET_DIR", &target)]);
        std::fs::read_to_string(home.join(".config/AbleCraft/install.conf")).expect("what the install wrote down")
    }
}
