//! One AbleCraft at a time. A second launch (double-clicking a Set while AbleCraft is open,
//! Open With, a desktop shortcut) hands its Sets to the AbleCraft already running and exits; the
//! running one opens them (asking about unsaved changes as File > Open does) and comes to the
//! front.
//!
//! The handover is a local socket (`interprocess`, the version craft-libs' craft-ipc pins) that
//! only this user can find: on Windows a named pipe whose name holds a secret kept in the user's
//! own profile (another account can't make it first); on Linux and macOS a socket file inside
//! AbleCraft's own folder, never the shared abstract namespace. The running copy feeds what it
//! hears into craft-libs' `craft_platform::open::FileIntake`, which the window reads every frame
//! (absolute paths, in natural order). Lines are absolute paths; an empty line just brings the
//! window forward.

use craft_platform::open::{FileIntake, IntakeSender};
use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The window to wake when Sets arrive (set once it exists).
static WINDOW: OnceLock<egui::Context> = OnceLock::new();

/// Lets arriving Sets wake the window.
pub fn set_window(ctx: &egui::Context) {
    let _ = WINDOW.set(ctx.clone());
}

/// The running copy's intake (read by the window every frame).
static INTAKE: std::sync::Mutex<Option<FileIntake>> = std::sync::Mutex::new(None);

/// Keeps the intake `claim` gave this launch.
pub fn keep(intake: Option<FileIntake>) {
    *INTAKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = intake;
}

/// What later launches asked for since the last call.
pub fn requests() -> Vec<craft_platform::open::Intake> {
    INTAKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().map(FileIntake::take).unwrap_or_default()
}

/// A later launch with no Set asked for the window (the intake carries files only).
static FRONT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a later launch asked for the window since the last call.
pub fn wants_front() -> bool {
    FRONT.swap(false, std::sync::atomic::Ordering::AcqRel)
}

/// How this launch goes on.
pub enum Start {
    /// This is the only AbleCraft: it listens for later launches (keep the intake; read it
    /// every frame).
    First(Option<FileIntake>),
    /// A running AbleCraft took the Sets: this launch ends.
    Handed,
    /// Another AbleCraft runs, and this launch (a script's, with options the running one
    /// couldn't take over) runs a copy of its own, not listening.
    Beside,
}

/// A line a launch sends only to learn whether a copy runs: the running copy does nothing.
const PROBE: &str = "--probe";

fn socket_name() -> std::io::Result<Name<'static>> {
    #[cfg(windows)]
    {
        use interprocess::local_socket::GenericNamespaced;
        // a named pipe; the user's name keeps two people on one computer apart, and a separate
        // AbleCraft home (ABLECRAFT_HOME, as the check scripts use) has a pipe of its own - a
        // check must never hand its Set to the person's own AbleCraft
        let user = std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
        let home = std::env::var_os("ABLECRAFT_HOME").map(|h| {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            h.hash(&mut s);
            format!("-{:016x}", s.finish())
        });
        // (and a secret only this user can read, from AbleCraft's folder in their profile: the
        // name was predictable, so another account on a shared PC could make the pipe first,
        // get every launch's Set paths and keep AbleCraft from opening - #126)
        format!("ablecraft-{user}{}-{}", home.unwrap_or_default(), pipe_secret()).to_ns_name::<GenericNamespaced>().map(|n| n.into_owned())
    }
    #[cfg(not(windows))]
    {
        use interprocess::local_socket::GenericFilePath;
        let dir = crate::prefs::app_dir();
        let _ = std::fs::create_dir_all(&dir);
        dir.join("ablecraft.sock").to_fs_name::<GenericFilePath>().map(|n| n.into_owned())
    }
}

/// A random name part kept in AbleCraft's folder (in the user's own profile, which other
/// accounts can't read), made on the first start. Empty when it can't be read or made: the pipe
/// is then named as before.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn pipe_secret() -> String {
    let dir = crate::prefs::app_dir();
    let path = dir.join("instance.key");
    let read = |p: &std::path::Path| std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit()));
    if let Some(k) = read(&path) {
        return k;
    }
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        return String::new();
    }
    let k: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let _ = std::fs::create_dir_all(&dir);
    // (made once: two first launches at once both read back the one that was written first)
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        let _ = f.write_all(k.as_bytes());
    }
    read(&path).unwrap_or(k)
}

/// Hands `paths` to a running AbleCraft, or becomes the one others hand theirs to.
pub fn claim(paths: &[PathBuf]) -> Start {
    match socket_name() {
        Ok(name) => claim_at(name, paths, true),
        Err(_) => Start::First(None),
    }
}

/// As `claim`, but never handing over: with another copy running this launch runs beside it
/// (`Beside`); with none, it becomes the one later launches hand their Sets to.
pub fn claim_or_run_beside() -> Start {
    match socket_name() {
        Ok(name) => claim_at(name, &[], false),
        Err(_) => Start::First(None),
    }
}

fn claim_at(name: Name<'static>, paths: &[PathBuf], hand_over: bool) -> Start {
    if let Ok(mut conn) = Stream::connect(name.clone()) {
        if !hand_over {
            // (only asking: the running copy is not brought forward)
            let _ = conn.write_all(format!("{PROBE}\n").as_bytes()).and_then(|_| conn.flush());
            return Start::Beside;
        }
        let mut text = String::new();
        for p in paths {
            let abs = std::path::absolute(p).unwrap_or_else(|_| p.clone());
            text.push_str(&abs.to_string_lossy());
            text.push('\n');
        }
        if paths.is_empty() {
            text.push('\n');
        }
        if conn.write_all(text.as_bytes()).and_then(|_| conn.flush()).is_ok() {
            log::info!("handed {} Set(s) to the AbleCraft already running", paths.len());
            return Start::Handed;
        }
    }
    // nobody answered: a socket file left by a run that crashed is taken over
    let listener = match ListenerOptions::new().name(name).try_overwrite(true).create_sync() {
        Ok(l) => l,
        Err(e) => {
            log::warn!("no single-instance socket: {e}");
            return Start::First(None);
        }
    };
    let (intake, sender) = FileIntake::new(craft_host::Wake::new(|| {
        if let Some(ctx) = WINDOW.get() {
            ctx.request_repaint();
        }
    }));
    let _ = std::thread::Builder::new().name("ablecraft-single".into()).spawn(move || listen(listener, sender));
    Start::First(Some(intake))
}

/// A hand-over is read up to this many bytes (64 paths of up to 4 KB each).
const HANDOVER_MAX: u64 = 64 * 4096;
/// A hand-over reader still waiting after this long no longer holds a place (and where the
/// system has read time limits - not Windows pipes - it stops reading then).
const HANDOVER_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// What one launch sends, up to `HANDOVER_MAX` bytes; `None` when its time ran out with nothing
/// sent. (Read blocking: on Windows a pipe read without waiting can't tell "nothing yet" from
/// "closed", which would take a slow launch's Sets for a bare "come to the front".)
fn read_handover(conn: Stream) -> Option<Vec<u8>> {
    use std::io::Read;
    let _ = conn.set_recv_timeout(Some(HANDOVER_WAIT));
    let mut out = vec![];
    match conn.take(HANDOVER_MAX).read_to_end(&mut out) {
        Err(_) if out.is_empty() => None,
        _ => Some(out),
    }
}

/// At most this many hand-overs are read at once (a reader stalled past `HANDOVER_WAIT` gives
/// its place up), and at most this many reader threads live at all.
const HANDOVERS_AT_ONCE: usize = 8;
const HANDOVER_THREADS: usize = 64;

fn listen(listener: interprocess::local_socket::Listener, sender: IntakeSender) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let live = Arc::new(AtomicUsize::new(0));
    // (each reader: when it started, and whether it has finished)
    let mut slots: Vec<(std::time::Instant, Arc<AtomicBool>)> = vec![];
    for conn in listener.incoming().flatten() {
        // (each launch is read on a short thread of its own, at most HANDOVER_MAX bytes: one that
        // never finishes or sends without end can't hold up the next ones or fill the memory)
        slots.retain(|(since, done)| !done.load(Ordering::Acquire) && since.elapsed() < HANDOVER_WAIT);
        if slots.len() >= HANDOVERS_AT_ONCE || live.load(Ordering::Acquire) >= HANDOVER_THREADS {
            continue;
        }
        let done = Arc::new(AtomicBool::new(false));
        let sender = sender.clone();
        let (finished, alive) = (done.clone(), live.clone());
        alive.fetch_add(1, Ordering::AcqRel);
        let started = std::thread::Builder::new().name("ablecraft-handover".into()).spawn(move || {
            let mut paths = vec![];
            // (a few lines from a short-lived launch; anything longer is cut off)
            if let Some(text) = read_handover(conn) {
                let mut probe = false;
                for line in BufReader::new(text.as_slice()).lines().take(64).map_while(Result::ok) {
                    let line = line.trim();
                    if line == PROBE {
                        probe = true;
                    } else if !line.is_empty() && line.len() < 4096 {
                        paths.push(PathBuf::from(line));
                    }
                }
                if paths.is_empty() && probe {
                    // a launch asking whether a copy runs: nothing to do
                } else if paths.is_empty() {
                    // just come to the front
                    FRONT.store(true, Ordering::Release);
                    if let Some(ctx) = WINDOW.get() {
                        ctx.request_repaint();
                    }
                } else {
                    sender.open(paths);
                }
            }
            finished.store(true, Ordering::Release);
            alive.fetch_sub(1, Ordering::AcqRel);
        });
        match started {
            Ok(_) => slots.push((std::time::Instant::now(), done)),
            Err(_) => {
                live.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second launch reaches the first over the socket: its Sets arrive in the intake, made
    /// absolute; a launch with no Set only asks for the window.
    #[test]
    fn a_second_launch_hands_its_sets_over() {
        let tag = format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() % 1_000_000_000).unwrap_or(0));
        #[cfg(windows)]
        let name = || {
            use interprocess::local_socket::GenericNamespaced;
            format!("ablecraft-test-{tag}").to_ns_name::<GenericNamespaced>().map(|n| n.into_owned()).unwrap()
        };
        #[cfg(not(windows))]
        let name = || {
            use interprocess::local_socket::GenericFilePath;
            std::env::temp_dir().join(format!("ablecraft-test-{tag}.sock")).to_fs_name::<GenericFilePath>().map(|n| n.into_owned()).unwrap()
        };
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let set = std::env::temp_dir().join("Song.ablecraft");
        // a script's launch only asks, and runs beside it: nothing arrives, the window stays back
        assert!(matches!(claim_at(name(), &[], false), Start::Beside));
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(intake.take().is_empty() && !wants_front(), "a probe asks for nothing");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed));
        assert!(matches!(claim_at(name(), &[], true), Start::Handed));
        let (mut got, mut front) = (vec![], false);
        for _ in 0..300 {
            got.extend(intake.take());
            front |= wants_front();
            if !got.is_empty() && front {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &vec![set.clone()])), "{got:?}");
        assert!(front, "a launch with no Set brings the window forward");
    }

    /// Connections that never send or close give their places up after a while, so a later
    /// launch's Set still arrives.
    #[test]
    fn idle_connections_dont_stop_the_hand_overs() {
        let tag = format!("idle-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() % 1_000_000_000).unwrap_or(0));
        #[cfg(windows)]
        let name = || {
            use interprocess::local_socket::GenericNamespaced;
            format!("ablecraft-test-{tag}").to_ns_name::<GenericNamespaced>().map(|n| n.into_owned()).unwrap()
        };
        #[cfg(not(windows))]
        let name = || {
            use interprocess::local_socket::GenericFilePath;
            std::env::temp_dir().join(format!("ablecraft-test-{tag}.sock")).to_fs_name::<GenericFilePath>().map(|n| n.into_owned()).unwrap()
        };
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let idle: Vec<Stream> = (0..HANDOVERS_AT_ONCE).filter_map(|_| Stream::connect(name()).ok()).collect();
        assert_eq!(idle.len(), HANDOVERS_AT_ONCE);
        std::thread::sleep(HANDOVER_WAIT + std::time::Duration::from_millis(500));
        let set = std::env::temp_dir().join("Idle.ablecraft");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed));
        let mut got = vec![];
        for _ in 0..300 {
            got.extend(intake.take());
            if !got.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &vec![set.clone()])), "{got:?}");
        drop(idle);
    }
}

/// The pipe's secret part is made once and kept: 32 hex digits, the same on every start (#126).
#[cfg(test)]
mod pipe_secret_tests {
    #[test]
    fn the_secret_is_random_and_kept() {
        let a = super::pipe_secret();
        #[cfg(windows)]
        assert!(format!("{:?}", super::socket_name().unwrap()).contains(&a), "the pipe is named with it");
        assert_eq!(a.len(), 32, "{a}");
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(super::pipe_secret(), a, "the same next time");
    }
}
