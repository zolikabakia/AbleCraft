//! A folder for one test, taken away when the test ends, passing or failing (#582).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A new, empty folder under the temp folder, named by the process, a counter and the time:
/// tests running side by side never share one, and Windows reuses process numbers, so an older
/// run's folder can't be mistaken for this one. Removed with all it holds when dropped, so a
/// test whose check fails leaves nothing behind either.
pub struct TestDir(PathBuf);

impl TestDir {
    pub fn new(name: &str) -> TestDir {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("ablecraft-{name}-{}-{n}-{t}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a test folder");
        TestDir(d)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, p: impl AsRef<Path>) -> PathBuf {
        self.0.join(p)
    }
}

impl std::ops::Deref for TestDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TestDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes the program `path` (a script, or anything else to be run at once). A process of its own writes
/// it: with the file open for writing here, one that another test starts at that moment holds it open
/// too until it runs, and the system refuses to run it meanwhile ("Text file busy" - #1833).
#[cfg(unix)]
pub fn write_program(path: &Path, text: impl AsRef<[u8]>) {
    use std::io::Write;
    let mut sh = std::process::Command::new("/bin/sh").args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"]).arg(path).stdin(std::process::Stdio::piped()).spawn().expect("sh runs");
    sh.stdin.take().unwrap().write_all(text.as_ref()).unwrap();
    assert!(sh.wait().unwrap().success(), "{}", path.display());
}

/// The program's own code in `file` of this repository: its text without the tests, wherever they stand
/// (a module ends with the first brace at a line's start).
pub fn program_text(file: &str) -> Option<String> {
    let text = repo_text(file)?;
    let mut parts = text.split("#[cfg(test)]\nmod ");
    let after = |m: &'_ str| -> usize {
        // (one in a file of its own ends with its line)
        let line = m.find('\n').unwrap_or(m.len());
        if m[..line].ends_with(';') { line } else { m.find("\n}\n").map_or(m.len(), |at| at + 2) }
    };
    Some(parts.next().into_iter().chain(parts.map(|m| &m[after(m)..])).collect())
}

/// A text file of this repository (`file` from its top folder) with Unix line endings, for the
/// tests that look for text in it: git may check it out with Windows ones (#1205). None when it
/// isn't there (a packed copy leaves some out).
pub fn repo_text(file: &str) -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    std::fs::read_to_string(path).ok().map(|t| t.replace("\r\n", "\n"))
}

#[cfg(test)]
mod tests {
    use super::TestDir;

    /// The folder and what was written into it are gone once the test is over - also when the
    /// test failed (a panic unwinds through the drop).
    #[test]
    fn a_test_folder_goes_when_its_test_ends() {
        let d = TestDir::new("testdir");
        std::fs::create_dir_all(d.join("inner")).unwrap();
        std::fs::write(d.join("inner/a.wav"), b"x").unwrap();
        let path = d.path().to_path_buf();
        drop(d);
        assert!(!path.exists(), "a passing test's folder is gone");

        let (tx, rx) = std::sync::mpsc::channel();
        let failed = std::thread::spawn(move || {
            let d = TestDir::new("testdir");
            std::fs::write(d.join("a.wav"), b"x").unwrap();
            tx.send(d.path().to_path_buf()).unwrap();
            panic!("a failing check");
        })
        .join();
        assert!(failed.is_err());
        assert!(!rx.recv().unwrap().exists(), "a failing test's folder is gone too");

        assert_ne!(TestDir::new("testdir").path(), TestDir::new("testdir").path(), "two at once are two folders");
    }
}
