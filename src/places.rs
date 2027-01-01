//! Reading folders through craft-libs' `craft-browse` (`places::SystemDirectories`): the browser's
//! Places folders, the sound library's scan and the search for missing samples list folders with
//! it. Compared with reading them directly, hidden files and folders are left out, names sort the
//! way people count ("Kick 2" before "Kick 10"), a listing stops at a limit instead of reading an
//! endless folder, and each entry already says whether it is a folder (one disk look fewer each).
//!
//! The browser's sidebar itself stays AbleCraft's own (it matches the reference picture of the
//! left panel); `craft-browse`'s places tree and media bin are not used.

use craft_browse::places::{Directories, Entry, SystemDirectories};
use craft_host::queue::Cancel;
use std::path::Path;

/// Most entries read from one folder.
pub const MAX_ENTRIES: usize = 20_000;

/// The files and folders in `dir` (hidden ones left out, in natural name order); empty when the
/// folder can't be read.
pub fn entries(dir: &Path) -> Vec<Entry> {
    entries_up_to(dir, MAX_ENTRIES).0
}

/// The first `most` of them, and whether the folder holds more.
pub fn entries_up_to(dir: &Path, most: usize) -> (Vec<Entry>, bool) {
    SystemDirectories.entries(dir, most, &Cancel::new()).map(|l| (l.entries, l.truncated)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hidden files are left out, names sort naturally and folders are marked.
    #[test]
    fn folders_list_like_people_count() {
        let d = crate::test_dir::TestDir::new("places");
        let _ = std::fs::create_dir_all(d.join("Loops"));
        for f in ["Kick 10.wav", "Kick 2.wav", ".hidden.wav"] {
            std::fs::write(d.join(f), b"").unwrap();
        }
        let names: Vec<(String, bool)> = entries(&d).into_iter().map(|e| (e.name, e.folder)).collect();
        assert!(!names.iter().any(|(n, _)| n.starts_with('.')), "hidden files are left out: {names:?}");
        let k2 = names.iter().position(|(n, _)| n == "Kick 2.wav");
        let k10 = names.iter().position(|(n, _)| n == "Kick 10.wav");
        assert!(k2.is_some() && k10.is_some() && k2 < k10, "natural order: {names:?}");
        assert!(names.iter().any(|(n, folder)| n == "Loops" && *folder));
        assert!(entries(&d.join("missing")).is_empty());
    }
}
