//! Writing files safely: every Set, preset, kit, setting and export AbleCraft saves goes through
//! `write_atomic`, which uses craft-libs' `craft-atomic` (staged beside the file, flushed to disk,
//! then renamed over it, with retries while a virus scanner or indexer holds the new file for a
//! moment). A crash or a full disk never leaves half a file: the old one stays whole. Borrowed
//! from AudioCraft's `audio::write_atomic` (the person's own MIT project).

use std::path::Path;

/// A file's bytes read whole, but never past `limit`: a larger one (a huge or hostile file in a
/// downloaded pack) is refused before it is read, as "{path}: {too_big} (more than N MB)".
pub fn read_bytes_limited(path: &Path, limit: u64, too_big: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let refuse = || format!("{}: {too_big} (more than {} MB)", path.display(), limit >> 20);
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if f.metadata().map(|m| m.len()).unwrap_or(0) > limit {
        return Err(refuse());
    }
    let mut raw = Vec::new();
    f.take(limit + 1).read_to_end(&mut raw).map_err(|e| format!("{}: {e}", path.display()))?;
    if raw.len() as u64 > limit {
        return Err(refuse());
    }
    Ok(raw)
}

/// A text file read whole, but never past `limit` bytes: a larger one (a huge or hostile file
/// in a downloaded pack) is refused before it is read, with a message saying so.
pub fn read_text_limited(path: &Path, limit: u64) -> Result<String, String> {
    let raw = read_bytes_limited(path, limit, "too big to open")?;
    String::from_utf8(raw).map_err(|_| format!("{}: not a text file", path.display()))
}

/// As `read_text_limited`, for files as older programs write them: one that isn't UTF-8 is read as
/// Latin-1. Past `limit` it is refused with `too_big`.
pub fn read_old_text_limited(path: &Path, limit: u64, too_big: &str) -> Result<String, String> {
    let raw = read_bytes_limited(path, limit, too_big)?;
    Ok(String::from_utf8(raw).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect()))
}

/// `rel` (a plain relative path, already checked for `..`, drives and roots) inside `root`, refused
/// when any part of it below `root` is a link or junction: a link inside the folder would lead
/// a write (or a read) out of it.
pub fn inside_without_links(root: &std::path::Path, rel: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let mut at = root.to_path_buf();
    for c in rel.components() {
        at.push(c);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{}: a link leads out of {}; give a path without links", rel.display(), root.display()));
        }
    }
    Ok(at)
}

/// Finds files by paths written on Windows, where the letter case doesn't matter: a path that isn't
/// there as written is looked for a folder at a time in any case (#1440). Each folder is read once.
#[derive(Default)]
pub struct AnyCase {
    folders: std::collections::HashMap<std::path::PathBuf, std::collections::HashMap<String, std::ffi::OsString>>,
}

impl AnyCase {
    /// `rel` within `dir`, as its folders and file are named on disk; as written when it is there, or
    /// when no such file is.
    pub fn find(&mut self, dir: &Path, rel: &Path) -> std::path::PathBuf {
        let as_written = dir.join(rel);
        // (one with a drive, a root or a share isn't looked for)
        if as_written.is_file() || rel.is_absolute() || rel.has_root() {
            return as_written;
        }
        let mut at = dir.to_path_buf();
        for part in rel.components() {
            let std::path::Component::Normal(name) = part else {
                at.push(part);
                continue;
            };
            if at.join(name).exists() {
                at.push(name);
                continue;
            }
            let there = self.folders.entry(at.clone()).or_insert_with(|| {
                let files = std::fs::read_dir(&at).into_iter().flatten().flatten().map(|e| e.file_name());
                files.map(|n| (n.to_string_lossy().to_lowercase(), n)).collect()
            });
            match there.get(&name.to_string_lossy().to_lowercase()) {
                Some(n) => at.push(n),
                None => return as_written,
            }
        }
        at
    }
}

/// Whether files `a` and `b` hold the same bytes: the sizes first, then the contents, a piece at
/// a time (a file that can't be read counts as different).
pub fn same_contents(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    if ma.len() != mb.len() {
        return false;
    }
    let (Ok(fa), Ok(fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else { return false };
    let (mut ra, mut rb) = (std::io::BufReader::new(fa), std::io::BufReader::new(fb));
    let (mut ba, mut bb) = (vec![0u8; 64 << 10], vec![0u8; 64 << 10]);
    loop {
        let Ok(n) = ra.read(&mut ba) else { return false };
        if n == 0 {
            // (the sizes matched: b is at its end too)
            return true;
        }
        if rb.read_exact(&mut bb[..n]).is_err() || ba[..n] != bb[..n] {
            return false;
        }
    }
}

/// Replaces (or creates) `path` with `bytes`, whole or not at all. The folder it goes in is made
/// first when missing.
pub fn write_atomic(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    let path = path.as_ref();
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty() && !d.exists()) {
        std::fs::create_dir_all(d).map_err(|e| format!("could not make the folder {}: {e}", d.display()))?;
    }
    craft_atomic::atomic_write(path, bytes.as_ref()).map_err(|e| {
        if path.parent().is_some_and(|d| !d.as_os_str().is_empty() && !d.is_dir()) {
            format!("could not write {}: {e}", path.display())
        } else {
            format!("could not replace {}: {e}", path.display())
        }
    })
}

/// `name` cut to what leaves room in a file name for what is added to it: a file name holds 255 bytes.
pub(crate) fn cut_name(name: &str) -> &str {
    &name[..name.floor_char_boundary(120)]
}

/// Whether Windows keeps the file name `stem` for a device (CON, COM1 ...), whatever its extension.
pub(crate) fn is_device_name(stem: &str) -> bool {
    let s = stem.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL") || s.strip_prefix("COM").or_else(|| s.strip_prefix("LPT")).is_some_and(|n| n.len() == 1 && ("1"..="9").contains(&n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text file past the limit is refused before it is read, with "too big" (#378, #408).
    #[test]
    fn text_past_the_limit_is_refused() {
        let dir = temp_dir("limit");
        let p = dir.join("limit.txt");
        std::fs::write(&p, "x".repeat(2_000)).unwrap();
        let big = read_text_limited(&p, 1_000);
        let fine = read_text_limited(&p, 4_000);
        assert!(big.unwrap_err().contains("too big"));
        assert_eq!(fine.unwrap().len(), 2_000);
    }

    /// A plain path inside the folder is kept; one through a link inside it is refused (where
    /// this system lets a test make links).
    #[test]
    fn a_link_inside_the_folder_is_refused() {
        let root = temp_dir("links");
        let out = temp_dir("links-out");
        assert_eq!(inside_without_links(&root, Path::new("a/b.wav")).unwrap(), root.join("a").join("b.wav"));
        let link = root.join("mixes");
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&out, &link).is_ok();
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(&out, &link).is_ok();
        if made {
            assert!(inside_without_links(&root, Path::new("mixes/x.wav")).is_err());
            assert!(inside_without_links(&root, Path::new("mixes")).is_err());
        }
        // (the link itself goes here, before the folders are taken away: their clean-up never
        // has to walk through it)
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_file(&link);
    }

    /// A new, empty folder, taken away when the test ends (#582).
    fn temp_dir(name: &str) -> crate::test_dir::TestDir {
        crate::test_dir::TestDir::new(&format!("files-{name}"))
    }

    /// A replaced file holds the new bytes, no staging file is left beside it, and a folder in
    /// the way is an error naming the file (AudioCraft's test, borrowed).
    #[test]
    fn saving_replaces_a_file_whole_or_not_at_all() {
        let d = temp_dir("replace");
        let p = d.join("Song.ablecraft");
        write_atomic(&p, b"old").unwrap();
        write_atomic(&p, b"new contents").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new contents");
        let names: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["Song.ablecraft".to_string()], "only the file itself is left");
        // a missing folder is made
        let deep = d.join("a").join("b").join("Kit.json");
        write_atomic(&deep, "{}").unwrap();
        assert_eq!(std::fs::read_to_string(&deep).unwrap(), "{}");
        // a folder where the file should be is refused, and named
        let blocked = d.join("blocked");
        std::fs::create_dir_all(blocked.join("inside")).unwrap();
        let e = write_atomic(&blocked, b"x").unwrap_err();
        assert!(e.contains("blocked"), "{e}");
    }
}
