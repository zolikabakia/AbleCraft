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

/// The sender into this window's intake: the one `claim` gave, or - a copy running beside
/// another, with ABLECRAFT_MULTI, or without the socket - one of its own, which nothing but this
/// process feeds. macOS hands a Set opened from Finder to the running app as an Apple event, and
/// such a copy had nowhere to take it: the open was dropped (#700).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn own_intake() -> IntakeSender {
    let mut kept = INTAKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    sender_into(&mut kept, || {
        FileIntake::new(craft_host::Wake::new(|| {
            if let Some(ctx) = WINDOW.get() {
                ctx.request_repaint();
            }
        }))
    })
}

/// The sender into `slot`'s intake, made with `make` when there is none.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn sender_into(slot: &mut Option<FileIntake>, make: impl FnOnce() -> (FileIntake, IntakeSender)) -> IntakeSender {
    if let Some(i) = slot.as_ref() {
        return i.sender();
    }
    let (intake, sender) = make();
    *slot = Some(intake);
    sender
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
        let home = crate::prefs::env_dir(std::env::var_os("ABLECRAFT_HOME")).map(|h| {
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
    secret_in(&crate::prefs::app_dir())
}

/// The secret kept in `dir` (see pipe_secret).
#[cfg_attr(not(windows), allow(dead_code))]
fn secret_in(dir: &std::path::Path) -> String {
    secret_linked_with(dir, |a, b| std::fs::hard_link(a, b))
}

/// As `secret_in`, with the way the new key is linked in given (a test stands in a file system
/// that can't make hard links).
#[cfg_attr(not(windows), allow(dead_code))]
fn secret_linked_with(dir: &std::path::Path, link: impl Fn(&std::path::Path, &std::path::Path) -> std::io::Result<()>) -> String {
    let dir = dir.to_path_buf();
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
    // (made once and whole: the key is written to a file of its own, then linked in only if
    // there is no key yet - two first launches at once both read back the one linked first)
    let tmp = dir.join(format!("instance.key.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, k.as_bytes()).is_ok() {
        if link(&tmp, &path).is_err() {
            if !path.exists() {
                // a file system that makes no hard links (FAT, exFAT, many network shares): the
                // key is written in place, the first launch's kept - without this every launch
                // had a key of its own and a pipe of its own, and none handed over (#606)
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                    let _ = f.write_all(k.as_bytes());
                }
            } else if read(&path).is_none() {
                // an empty or damaged key (left by a crash) is replaced, not kept for good
                let _ = crate::files::write_atomic(&path, k.as_bytes());
            }
        }
        let _ = std::fs::remove_file(&tmp);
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

#[cfg(windows)]
mod owner {
    //! Whether the process serving a named pipe runs as this program's own Windows user.
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetNamedPipeServerProcessId(pipe: *mut c_void, pid: *mut u32) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(pid: u32) -> i32;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        fn GetTokenInformation(token: *mut c_void, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
        fn EqualSid(a: *mut c_void, b: *mut c_void) -> i32;
        fn IsValidSid(sid: *mut c_void) -> i32;
        fn GetLengthSid(sid: *mut c_void) -> u32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_USER: u32 = 1;

    /// The process serving pipe `pipe` (a raw handle), if Windows says.
    pub fn server_pid(pipe: *mut c_void) -> Option<u32> {
        let mut pid = 0u32;
        // SAFETY: a query of a pipe handle this process holds open
        (unsafe { GetNamedPipeServerProcessId(pipe, &mut pid) } != 0).then_some(pid)
    }

    /// Lets process `pid` bring its window to the front, a right this launch has from the person's
    /// double-click and can pass on once.
    pub fn may_come_forward(pid: u32) -> bool {
        // SAFETY: takes a process id, no pointers
        unsafe { AllowSetForegroundWindow(pid) != 0 }
    }

    /// The user (TOKEN_USER) of `process`, as a buffer whose first field points at the SID.
    fn user_of(process: *mut c_void) -> Option<Vec<u64>> {
        // SAFETY: the token is opened for querying and closed here; the buffer is sized by the
        // first call and filled by the second
        unsafe {
            let mut token = std::ptr::null_mut();
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut len = 0u32;
            GetTokenInformation(token, TOKEN_USER, std::ptr::null_mut(), 0, &mut len);
            let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
            let ok = GetTokenInformation(token, TOKEN_USER, buf.as_mut_ptr() as *mut c_void, (buf.len() * 8) as u32, &mut len) != 0;
            CloseHandle(token);
            ok.then_some(buf)
        }
    }

    /// The user SID of `process`, as its bytes.
    fn sid_of(process: *mut c_void) -> Option<Vec<u8>> {
        let buf = user_of(process)?;
        // (TOKEN_USER's first field is the pointer to the SID, inside its own buffer, which lives
        // until the copy is made)
        let p = buf[0] as *mut c_void;
        // SAFETY: `p` points at the SID inside `buf`, checked valid before its length is read
        unsafe {
            if p.is_null() || IsValidSid(p) == 0 {
                return None;
            }
            let n = GetLengthSid(p) as usize;
            Some(std::slice::from_raw_parts(p as *const u8, n).to_vec())
        }
    }

    /// This program's own user SID.
    pub fn own_sid() -> Option<Vec<u8>> {
        // SAFETY: the pseudo-handle of this process, which needs no closing
        sid_of(unsafe { GetCurrentProcess() })
    }

    /// Whether `s` has a SID's shape (revision 1, at most 15 sub-authorities, as long as they
    /// say), so Windows never reads past it.
    fn well_formed(s: &[u8]) -> bool {
        s.len() >= 8 && s[0] == 1 && s[1] <= 15 && s.len() == 8 + 4 * s[1] as usize
    }

    /// Whether two SIDs (their bytes) name the same account (#772).
    pub fn sids_match(a: &[u8], b: &[u8]) -> bool {
        if !well_formed(a) || !well_formed(b) {
            return false;
        }
        let (mut a, mut b) = (a.to_vec(), b.to_vec());
        let (pa, pb) = (a.as_mut_ptr() as *mut c_void, b.as_mut_ptr() as *mut c_void);
        // SAFETY: both buffers hold whole SIDs (checked above) and live through the calls
        unsafe { IsValidSid(pa) != 0 && IsValidSid(pb) != 0 && EqualSid(pa, pb) != 0 }
    }

    /// Whether process `pid` runs as this program's user: a process this user can't look into
    /// (another account's) is not.
    pub fn same_user(pid: u32) -> bool {
        // SAFETY: the other process is opened for querying only and closed here
        let theirs = unsafe {
            let other = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if other.is_null() {
                return false;
            }
            let t = sid_of(other);
            CloseHandle(other);
            t
        };
        own_sid().zip(theirs).is_some_and(|(o, t)| sids_match(&t, &o))
    }

    #[cfg(test)]
    pub use tests::{SYSTEM, next_account};

    #[cfg(test)]
    mod tests {
        use super::*;

        /// This user's SID with its last sub-authority (the account's number) one more: another
        /// account of the same machine or domain.
        pub fn next_account(own: &[u8]) -> Vec<u8> {
            let mut s = own.to_vec();
            let n = s.len();
            let rid = u32::from_le_bytes([s[n - 4], s[n - 3], s[n - 2], s[n - 1]]).wrapping_add(1);
            s[n - 4..].copy_from_slice(&rid.to_le_bytes());
            s
        }

        /// LocalSystem, S-1-5-18.
        pub const SYSTEM: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];

        /// SIDs are compared by what they say: this user's own matches itself, and neither
        /// another account's nor LocalSystem's (#772).
        #[test]
        fn sids_compare_by_value() {
            let own = own_sid().expect("this user's SID");
            assert!(sids_match(&own, &own.clone()), "the same account");
            assert!(!sids_match(&own, &next_account(&own)), "another account");
            assert!(!sids_match(&own, &SYSTEM), "LocalSystem");
            assert!(!sids_match(&own, &own[..own.len() - 1]), "a cut-off SID is none");
        }
    }
}

#[cfg(all(test, windows))]
thread_local! {
    /// For tests: the process taken to serve the pipe, in place of the one Windows names.
    static SERVER_PID: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    /// For tests: the user SID taken for the pipe's server, in place of its process's (so a test
    /// can name another account's, which no test can run as - #772).
    static SERVER_SID: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
    /// For tests: the processes this thread's launches let come to the front.
    static LET_FORWARD: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(vec![]) };
}

/// Whether the AbleCraft answering on `conn` runs as this user. On Windows any account can list
/// the pipes and see the name, and #126's secret part never changed: with AbleCraft closed,
/// another account could make a pipe of that name, take the Sets handed over (and learn their
/// paths) and keep AbleCraft from opening. So the pipe's server must be this user's own process,
/// or nothing is handed over (#772). Elsewhere the socket is a file in this user's own folder.
fn server_is_ours(conn: &Stream) -> bool {
    #[cfg(windows)]
    {
        #[cfg(test)]
        if let Some(p) = SERVER_PID.with(|s| s.get()) {
            return owner::same_user(p);
        }
        #[cfg(test)]
        if let Some(theirs) = SERVER_SID.with(|s| s.borrow().clone()) {
            return owner::own_sid().is_some_and(|o| owner::sids_match(&theirs, &o));
        }
        use std::os::windows::io::{AsHandle, AsRawHandle};
        let Stream::NamedPipe(p) = conn;
        owner::server_pid(p.as_handle().as_raw_handle()).is_some_and(owner::same_user)
    }
    #[cfg(not(windows))]
    {
        let _ = conn;
        true
    }
}

/// Lets the running copy on `conn` come to the front with what it is handed: Windows refuses that to a
/// program in the background, and only its taskbar button flashed (#1356). Elsewhere nothing is
/// asked for.
fn let_it_come_forward(conn: &Stream) {
    #[cfg(windows)]
    {
        use std::os::windows::io::{AsHandle, AsRawHandle};
        let Stream::NamedPipe(p) = conn;
        let Some(pid) = owner::server_pid(p.as_handle().as_raw_handle()) else { return };
        #[cfg(test)]
        LET_FORWARD.with(|l| l.borrow_mut().push(pid));
        if !owner::may_come_forward(pid) {
            log::info!("Windows didn't let the running AbleCraft come to the front");
        }
    }
    #[cfg(not(windows))]
    let _ = conn;
}

/// The lock two launches take turns on around "connect, else listen": both found no copy
/// running at the same moment and both opened a window, and on Linux and macOS the second
/// replaced the first one's socket, which then never got a hand-over again (#846). One per
/// socket name, in AbleCraft's own folder (the test's own one for tests). Held until
/// dropped; None when it can't be had within a few seconds (a launch then goes on as before).
fn claim_lock(name: &Name<'static>) -> Option<std::fs::File> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{name:?}").hash(&mut h);
    #[cfg(test)]
    let dir = test_folder(name);
    #[cfg(not(test))]
    let dir = crate::prefs::app_dir();
    let _ = std::fs::create_dir_all(&dir);
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(format!("single-{:016x}.lock", h.finish()))).ok()?;
    let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        match f.try_lock() {
            Ok(()) => return Some(f),
            Err(std::fs::TryLockError::WouldBlock) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(15)),
            Err(_) => return None,
        }
    }
}

/// Whether a failed connect means a copy runs but has no free pipe instance just now (Windows'
/// ERROR_PIPE_BUSY: between two hand-overs, or while it waits out stalled readers), not that
/// nothing runs.
fn pipe_busy(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::WouldBlock || (cfg!(windows) && e.raw_os_error() == Some(231))
}

#[cfg(test)]
thread_local! {
    /// For a test: this many connects on this thread fail as a busy pipe does.
    static BUSY_FOR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The running copy's pipe, connected to - waiting (up to 2 s) while it is busy rather than
/// taking a busy pipe for "nothing running": that started a second full copy beside the first
/// when two Sets were opened quickly (#974). Any other failure is said at once.
fn connect_patiently(name: &Name<'static>) -> std::io::Result<Stream> {
    let mut tries = 0;
    loop {
        #[cfg(test)]
        let r = if BUSY_FOR.with(|b| b.get()) > 0 {
            BUSY_FOR.with(|b| b.set(b.get() - 1));
            Err(if cfg!(windows) { std::io::Error::from_raw_os_error(231) } else { std::io::ErrorKind::WouldBlock.into() })
        } else {
            Stream::connect(name.clone())
        };
        #[cfg(not(test))]
        let r = Stream::connect(name.clone());
        match r {
            Err(e) if pipe_busy(&e) && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            r => return r,
        }
    }
}

fn claim_at(name: Name<'static>, paths: &[PathBuf], hand_over: bool) -> Start {
    // (one launch at a time from here to its listener made, or its Sets handed over)
    let _turn = claim_lock(&name);
    // (a path that can't go as one line of text - not valid text, or holding a line break -
    // isn't handed over: the running copy took it apart, acknowledged it and opened nothing,
    // while this launch went away - #913. Such a launch only asks, as a script's does, and opens
    // its Sets itself beside the running copy, whose window stays where it is - #964)
    let mut abs = Vec::with_capacity(paths.len());
    let mut hand_over = hand_over;
    for p in paths {
        match std::path::absolute(p).unwrap_or_else(|_| p.clone()).to_str() {
            Some(t) if !t.contains(['\n', '\r']) => abs.push(t.to_string()),
            _ => {
                log::warn!("a Set's path can't be handed over as text: this launch opens its Sets itself");
                hand_over = false;
            }
        }
    }
    if let Ok(mut conn) = connect_patiently(&name) {
        // (only to an AbleCraft run by this user: another account's pipe of the same name gets
        // nothing, and this launch opens beside it - #772)
        if !server_is_ours(&conn) {
            log::warn!("the program answering on AbleCraft's hand-over pipe runs as another user: nothing handed over, this launch opens its Sets itself");
            return Start::Beside;
        }
        if !hand_over {
            // (only asking: the running copy is not brought forward)
            let _ = conn.write_all(format!("{PROBE}\n").as_bytes()).and_then(|_| conn.flush());
            return Start::Beside;
        }
        let_it_come_forward(&conn);
        let mut text = String::new();
        for t in &abs {
            text.push_str(t);
            text.push('\n');
        }
        if paths.is_empty() {
            text.push('\n');
        }
        text.push_str(END);
        text.push('\n');
        if conn.write_all(text.as_bytes()).and_then(|_| conn.flush()).is_ok() {
            // (handed over only when the running copy says it has them: a hand-over it couldn't
            // take - all its readers busy - was lost while this launch said it was handed;
            // with no answer this launch opens its Sets itself, beside it - #505)
            if acknowledged(conn) {
                log::info!("handed {} Set(s) to the AbleCraft already running", paths.len());
                return Start::Handed;
            }
            log::warn!("the AbleCraft already running didn't take the Sets: this launch opens them itself");
            return Start::Beside;
        }
        // (it answered the connect, so it is running: its socket is never taken over - a write
        // it broke off leaves this launch beside it, opening its Sets itself - #506)
        log::warn!("the AbleCraft already running broke off the hand-over: this launch opens the Sets itself");
        return Start::Beside;
    }
    // nobody answered: a socket file left by a run that crashed is taken over (no other launch
    // is between its connect and here: `_turn`)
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
/// At most this many lines (Sets) in one hand-over, each shorter than `HANDOVER_LINE_MAX`.
const HANDOVER_LINES: usize = 64;
const HANDOVER_LINE_MAX: usize = 4096;
/// A hand-over reader still waiting after this long no longer holds a place (and where the
/// system has read time limits - not Windows pipes - it stops reading then).
const HANDOVER_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The line a hand-over ends with (the running copy answers `ACK` once it has read it).
const END: &str = "--end";
const ACK: &str = "--ok";

/// Whether the running copy answered `ACK` within `HANDOVER_WAIT` (read on a thread of its own:
/// a pipe's read can't be given a time limit on every system).
fn acknowledged(conn: Stream) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("ablecraft-handover-ack".into()).spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(conn).read_line(&mut line);
        let _ = tx.send(line.trim() == ACK);
    });
    rx.recv_timeout(HANDOVER_WAIT + std::time::Duration::from_secs(1)).unwrap_or(false)
}

/// For tests: each hand-over reader's first line and when that reader began - a test closes its
/// connection only once that reader's own wait is over, not after a fixed time a loaded machine
/// could overrun (#1035).
#[cfg(test)]
static READ_BEGAN: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

/// AbleCraft is closing: nothing it is handed from now on would be opened.
static CLOSING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// From here on a hand-over gets no ACK, so the launch opens its Sets itself: acknowledged while
/// the window was closing, a double-clicked Set opened nowhere (#1095).
pub fn closing() {
    // (only the copy that listens - the one keeping an intake - has hand-overs to refuse)
    if INTAKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some() {
        CLOSING.store(true, std::sync::atomic::Ordering::Release);
    }
}

/// What one launch sends, up to `HANDOVER_MAX` bytes; `None` when its time ran out with nothing
/// sent. (Read blocking: on Windows a pipe read without waiting can't tell "nothing yet" from
/// "closed", which would take a slow launch's Sets for a bare "come to the front".)
fn read_handover(conn: Stream) -> Option<(Vec<u8>, bool)> {
    read_handover_unless(conn, &CLOSING)
}

fn read_handover_unless(conn: Stream, closing: &std::sync::atomic::AtomicBool) -> Option<(Vec<u8>, bool)> {
    let began = std::time::Instant::now();
    let _ = conn.set_recv_timeout(Some(HANDOVER_WAIT));
    // (line by line, to the END line - then `ACK` is sent back - or the sender closing, as an
    // older AbleCraft does)
    let mut r = BufReader::new(conn);
    let mut out = vec![];
    let mut ended = false;
    loop {
        let mut line = vec![];
        let room = HANDOVER_MAX.saturating_sub(out.len() as u64);
        // (only a whole hand-over is opened: one cut off - too long, or a read ended by its time
        // limit or by `cancel_read` before the END line - opens nothing and gets no ACK, so the
        // launch, waiting for one, opens its Sets itself; opening what had come made the Set
        // open twice, here and in the launch - #806)
        if room == 0 {
            return None;
        }
        match std::io::Read::take(&mut r, room).read_until(b'\n', &mut line) {
            // (the sender closed: an older AbleCraft, which sends no END and waits for no ACK,
            // closes as soon as it has written; a launch of this version closes without END only
            // after waiting HANDOVER_WAIT for an ACK in vain - it has opened its Sets itself by
            // then, so what it sent is cut off too: on Windows a pipe read has no time limit,
            // and the close was the only end the reader saw - #806)
            Ok(0) if began.elapsed() >= HANDOVER_WAIT => return None,
            Ok(0) => break,
            Ok(_) => {
                if line.trim_ascii() == END.as_bytes() {
                    ended = true;
                    break;
                }
                #[cfg(test)]
                if out.is_empty() {
                    READ_BEGAN.lock().unwrap_or_else(|e| e.into_inner()).push((String::from_utf8_lossy(line.trim_ascii()).to_string(), began));
                }
                out.extend_from_slice(&line);
            }
            Err(_) => return None,
        }
    }
    if ended {
        // (more Sets than are opened from one hand-over, or a line too long to be a path: no
        // ACK, so the launch opens them all itself - acknowledged, the ones past the 64th were
        // dropped without a word - #828)
        let lines: Vec<&[u8]> = out.split(|b| *b == b'\n').filter(|l| !l.trim_ascii().is_empty()).collect();
        if lines.len() > HANDOVER_LINES || lines.iter().any(|l| l.len() >= HANDOVER_LINE_MAX) {
            return None;
        }
        // (nobody is left to open them - #1095)
        if closing.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        let c = r.get_mut();
        let _ = c.write_all(format!("{ACK}\n").as_bytes()).and_then(|_| c.flush());
    }
    Some((out, ended))
}

/// At most this many hand-overs are read at once (a reader stalled past `HANDOVER_WAIT` gives
/// its place up), and at most this many reader threads live at all.
const HANDOVERS_AT_ONCE: usize = 8;
const HANDOVER_THREADS: usize = 64;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CancelIoEx(file: *mut std::ffi::c_void, overlapped: *mut std::ffi::c_void) -> i32;
}

/// Ends the read a hand-over reader is waiting in, through `copy` - a second handle to its
/// connection, kept by the listener: on Windows a pipe read has no time limit, so a connection
/// that sent nothing kept its reader - and its place - for good, and after `HANDOVER_THREADS`
/// of them every later hand-over was dropped (#773). Elsewhere the read's own time limit ends it.
fn cancel_read(copy: &Stream) {
    #[cfg(windows)]
    {
        use std::os::windows::io::{AsHandle, AsRawHandle};
        let Stream::NamedPipe(p) = copy;
        // (the connection's reads are ended - by interprocess, overlapped ones with an
        // alertable wait; a connection with none waiting is left as it is)
        unsafe {
            CancelIoEx(p.as_handle().as_raw_handle(), std::ptr::null_mut());
        }
    }
    #[cfg(not(windows))]
    let _ = copy;
}

/// The connections of `incoming`. One that can't be taken is passed over after a `pause` (and the first
/// said in the log): with too many files open each try failed at once, and the thread took a whole
/// processor core until AbleCraft was closed (#1783).
fn taken<T>(incoming: impl Iterator<Item = std::io::Result<T>>, pause: impl Fn()) -> impl Iterator<Item = T> {
    let mut said = false;
    incoming.filter_map(move |c| {
        c.map_err(|e| {
            if !std::mem::replace(&mut said, true) {
                log::warn!("a launch couldn't hand over its files: {e}");
            }
            pause();
        })
        .ok()
    })
}

fn listen(listener: interprocess::local_socket::Listener, sender: IntakeSender) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let live = Arc::new(AtomicUsize::new(0));
    // (each reader: when it started, and whether it has finished)
    let mut slots: Vec<(std::time::Instant, Arc<AtomicBool>)> = vec![];
    // (and every reader not yet finished, with a second handle to its connection: the read of
    // one stalled past HANDOVER_WAIT is ended through it)
    let mut readers: Vec<(std::time::Instant, Arc<AtomicBool>, Stream)> = vec![];
    for conn in taken(listener.incoming(), || std::thread::sleep(std::time::Duration::from_millis(100))) {
        // (each launch is read on a short thread of its own, at most HANDOVER_MAX bytes: one that
        // never finishes or sends without end can't hold up the next ones or fill the memory)
        slots.retain(|(since, done)| !done.load(Ordering::Acquire) && since.elapsed() < HANDOVER_WAIT);
        readers.retain(|(_, done, _)| !done.load(Ordering::Acquire));
        let stalled: Vec<&Stream> = readers.iter().filter(|(since, _, _)| since.elapsed() >= HANDOVER_WAIT).map(|(_, _, c)| c).collect();
        for c in &stalled {
            cancel_read(c);
        }
        // (a moment for the readers whose read was ended to finish, when they fill every place)
        if !stalled.is_empty() {
            for _ in 0..20 {
                if live.load(Ordering::Acquire) < HANDOVER_THREADS {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if slots.len() >= HANDOVERS_AT_ONCE || live.load(Ordering::Acquire) >= HANDOVER_THREADS {
            continue;
        }
        let done = Arc::new(AtomicBool::new(false));
        let copy = interprocess::TryClone::try_clone(&conn).ok();
        let sender = sender.clone();
        let (finished, alive) = (done.clone(), live.clone());
        alive.fetch_add(1, Ordering::AcqRel);
        let started = std::thread::Builder::new().name("ablecraft-handover".into()).spawn(move || {
            let mut paths = vec![];
            // (a few lines from a short-lived launch; anything longer is cut off)
            if let Some((text, ended)) = read_handover(conn) {
                let mut probe = false;
                for line in BufReader::new(text.as_slice()).lines().take(HANDOVER_LINES).map_while(Result::ok) {
                    let line = line.trim();
                    if line == PROBE {
                        probe = true;
                    } else if !line.is_empty() && line.len() < HANDOVER_LINE_MAX {
                        paths.push(PathBuf::from(line));
                    }
                }
                if paths.is_empty() && probe {
                    // a launch asking whether a copy runs: nothing to do
                } else if paths.is_empty() && !ended && text.is_empty() {
                    // a connection closed with nothing said (a launch that opens its Sets itself,
                    // beside this copy, or any program trying the pipe): nothing to do - it
                    // brought this window forward (#964)
                } else if paths.is_empty() {
                    // just come to the front (an empty launch's hand-over: "\n" and END, or "\n"
                    // from an older AbleCraft)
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
            Ok(_) => {
                let now = std::time::Instant::now();
                slots.push((now, done.clone()));
                if let Some(c) = copy {
                    readers.push((now, done, c));
                }
            }
            Err(_) => {
                live.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }
}

/// For the tests: the folders the names given by `test_name` have their locks in.
#[cfg(test)]
static TEST_FOLDERS: std::sync::Mutex<Vec<(String, PathBuf)>> = std::sync::Mutex::new(Vec::new());

/// For the tests: where the lock of `name` goes.
#[cfg(test)]
fn test_folder(name: &Name<'static>) -> PathBuf {
    let name = format!("{name:?}");
    TEST_FOLDERS.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(n, _)| *n == name).map_or_else(std::env::temp_dir, |(_, d)| d.clone())
}

/// For the tests: a socket name of the test's own (`prefix`, the process and the time in it),
/// given afresh on each call, as `claim_at` takes it by value. Its lock, and its socket where that is a
/// file, are in a folder of their own, which goes with the last of it: each run left some 30 of them in
/// the temp folder for good (#1748).
#[cfg(test)]
fn test_name(prefix: &str) -> impl Fn() -> Name<'static> + Clone + Send + 'static {
    // (a short name: a socket's path has room for about 100 letters)
    let dir = std::sync::Arc::new(crate::test_dir::TestDir::new("s"));
    let at = dir.path().to_path_buf();
    let name = name_in(prefix, dir);
    TEST_FOLDERS.lock().unwrap_or_else(|p| p.into_inner()).push((format!("{:?}", name()), at));
    name
}

/// For the tests: `test_name` itself, which keeps `dir`.
#[cfg(test)]
fn name_in(prefix: &str, dir: std::sync::Arc<crate::test_dir::TestDir>) -> impl Fn() -> Name<'static> + Clone + Send + 'static {
    let tag = format!("{prefix}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() % 1_000_000_000).unwrap_or(0));
    move || {
        #[cfg(windows)]
        {
            use interprocess::local_socket::GenericNamespaced;
            let _ = &dir;
            format!("ablecraft-test-{tag}").to_ns_name::<GenericNamespaced>().map(|n| n.into_owned()).unwrap()
        }
        #[cfg(not(windows))]
        {
            use interprocess::local_socket::GenericFilePath;
            let _ = &tag;
            dir.join("s").to_fs_name::<GenericFilePath>().map(|n| n.into_owned()).unwrap()
        }
    }
}

/// For the tests: what reaches `intake` within 3 seconds (asked every 10 ms), once anything does.
#[cfg(test)]
fn wait_for(intake: &FileIntake) -> Vec<craft_platform::open::Intake> {
    let mut got = vec![];
    for _ in 0..300 {
        got.extend(intake.take());
        if !got.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Connections that can't be taken are passed over one at a time, with a pause after each: with too
    /// many files open the thread asked again at once, for ever (#1783).
    #[test]
    fn a_connection_that_fails_is_passed_over_slowly() {
        let paused = std::cell::Cell::new(0);
        let full = || Err(std::io::Error::other("too many open files"));
        let got: Vec<u8> = taken([Ok(1), full(), full(), Ok(2), full(), Ok(3)].into_iter(), || paused.set(paused.get() + 1)).collect();
        assert_eq!((got, paused.get()), (vec![1, 2, 3], 3));
    }

    /// Taken by the tests whose connections set `FRONT` (a launch with no Set, or a connection
    /// closed with nothing said) or that read it: the flag is one for the whole process.
    pub(super) static FRONT_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Before a test gives up its turn: a connection it closed with nothing said asks for the
    /// window a moment later, on the listener's thread - that is let land, then cleared.
    fn settle_front() {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = wants_front();
    }

    /// A window with no intake from `claim` (beside another copy, ABLECRAFT_MULTI) gets one of
    /// its own, so what macOS hands it as an Apple event reaches the window; one with an intake
    /// keeps using it (#700).
    #[test]
    fn a_window_without_a_listener_still_takes_opened_sets() {
        let make = || FileIntake::new(craft_host::Wake::new(|| {}));
        let set = std::env::temp_dir().join("from-finder.ablecraft");
        // none yet: one is made, and a Set sent to it arrives
        let mut slot: Option<FileIntake> = None;
        sender_into(&mut slot, make).open(vec![set.clone()]);
        let got = slot.as_ref().expect("an intake of its own").take();
        assert!(matches!(got.as_slice(), [craft_platform::open::Intake::Open(p)] if p == &vec![set.clone()]), "the Set reaches the window: {got:?}");
        // one already there (the first copy's): it is the one fed
        let (first, _) = make();
        let mut slot = Some(first);
        sender_into(&mut slot, || panic!("no second intake")).open(vec![set.clone()]);
        assert_eq!(slot.unwrap().take().len(), 1, "into the first copy's intake");
    }

    /// The lock and the socket of a test are in a folder of its own, and go with it (#1748).
    #[test]
    fn the_tests_leave_nothing_in_the_temp_folder() {
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("left");
        let first = claim_at(name(), &[], true);
        assert!(matches!(first, Start::First(Some(_))));
        let dir = test_folder(&name());
        let held: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        assert!(dir != std::env::temp_dir() && held.iter().any(|f| f.ends_with(".lock")) && held.len() == if cfg!(windows) { 1 } else { 2 }, "{held:?}");
        drop((first, name));
        assert!(!dir.exists());
    }

    /// A second launch reaches the first over the socket: its Sets arrive in the intake, made
    /// absolute; a launch with no Set only asks for the window.
    #[test]
    fn a_second_launch_hands_its_sets_over() {
        // (the window-forward flag is the process's own: tests that set or read it take turns)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("handover");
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

    /// A Set path holding a line break isn't handed over to the running copy (which split it in
    /// two, acknowledged it and opened nothing while this launch went away): this launch runs
    /// beside it and opens the Set itself (#913).
    #[test]
    fn a_path_that_cant_go_as_one_line_isnt_handed_over() {
        // (in turn with the tests that read the window-forward flag)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("nl");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let odd = std::env::temp_dir().join("Two\nLines.ablecraft");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&odd), true), Start::Beside), "not handed over");
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(intake.take().is_empty(), "nothing half-opened on the running copy");
    }

    /// The running copy's pipe busy for a moment (no free instance: between hand-overs): a launch
    /// waits and hands its Set over, not taking the busy pipe for "nothing running" and starting
    /// a second copy (#974).
    #[test]
    fn a_launch_waits_out_a_busy_pipe_and_hands_over() {
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("busy");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let set = std::env::temp_dir().join("Busy.ablecraft");
        BUSY_FOR.with(|b| b.set(3));
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed), "handed over after the pipe was busy");
        let got = wait_for(&intake);
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &vec![set.clone()])), "{got:?}");
    }

    /// A launch that opens its Sets itself beside the running copy (a path that can't be handed
    /// over), or any program that connects to the pipe and closes, leaves the running copy's
    /// window where it is; a launch with nothing to open still brings it forward (#964).
    #[test]
    fn a_launch_that_opens_its_sets_beside_leaves_the_window_alone() {
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("beside");
        let Start::First(Some(_intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        settle_front();
        let odd = std::env::temp_dir().join("Two\nLines.ablecraft");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&odd), true), Start::Beside), "opens beside");
        drop(Stream::connect(name()).expect("the pipe answers"));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!wants_front(), "the running copy's window stays where it is");
        assert!(matches!(claim_at(name(), &[], true), Start::Handed));
        let mut front = false;
        for _ in 0..200 {
            front |= wants_front();
            if front {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(front, "a launch with nothing to open brings it forward");
    }

    /// Two launches at the same moment with no copy running: one becomes the first, the other
    /// hands its Set over to it - both opened a window, and the second took over the first's
    /// socket (#846). A few rounds, each started together.
    #[test]
    fn two_launches_at_once_make_one_first() {
        // (its connections can set the window-forward flag: it takes turns with the tests that read it)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        for round in 0..6 {
            let name = test_name(&format!("race-{round}"));
            let set = std::env::temp_dir().join("Race.ablecraft");
            let go = std::sync::Arc::new(std::sync::Barrier::new(2));
            let launches: Vec<_> = (0..2)
                .map(|_| {
                    let (go, set, name) = (go.clone(), set.clone(), name.clone());
                    std::thread::spawn(move || {
                        go.wait();
                        claim_at(name(), std::slice::from_ref(&set), true)
                    })
                })
                .collect();
            let got: Vec<Start> = launches.into_iter().map(|j| j.join().unwrap()).collect();
            let firsts: Vec<&Start> = got.iter().filter(|s| matches!(s, Start::First(_))).collect();
            assert_eq!(firsts.len(), 1, "round {round}: one first launch");
            assert!(matches!(firsts[0], Start::First(Some(_))), "round {round}: and it listens");
            assert!(got.iter().any(|s| matches!(s, Start::Handed)), "round {round}: the other hands its Set over");
        }
    }

    /// A hand-over pipe served by another account's process gets nothing: the launch opens
    /// its Set itself, beside it - another account could make a pipe of the listed name and take
    /// the Sets (#772); served by this user's own AbleCraft, the Set is handed over as before.
    #[cfg(windows)]
    #[test]
    fn a_pipe_of_another_user_gets_nothing() {
        // (the window-forward flag is the process's own: tests that set or read it take turns)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("owner");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let set = std::env::temp_dir().join("Owner.ablecraft");
        // (the System process - another account's - taken as the pipe's server)
        SERVER_PID.with(|s| s.set(Some(4)));
        let other = claim_at(name(), std::slice::from_ref(&set), true);
        SERVER_PID.with(|s| s.set(None));
        assert!(matches!(other, Start::Beside), "nothing handed to another user's pipe");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(intake.take().is_empty(), "and nothing arrived");
        // this user's own AbleCraft: handed over
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed));
        settle_front();
    }

    /// The owner check decides by the pipe server's account: a server taken to run as another
    /// account of this machine (this user's SID, its number one more) or as LocalSystem gets
    /// nothing and the launch opens its Set beside it; one taken to run as this user gets the Set
    /// (#772: the earlier test's server could not be looked into at all, so the comparison
    /// itself was never reached).
    #[cfg(windows)]
    #[test]
    fn a_pipe_of_another_users_sid_gets_nothing() {
        // (the window-forward flag is the process's own: tests that set or read it take turns)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("sid");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let set = std::env::temp_dir().join("Sid.ablecraft");
        let own = owner::own_sid().expect("this user's SID");
        for (theirs, who) in [(owner::next_account(&own), "another account"), (owner::SYSTEM.to_vec(), "LocalSystem")] {
            SERVER_SID.with(|s| *s.borrow_mut() = Some(theirs));
            let start = claim_at(name(), std::slice::from_ref(&set), true);
            SERVER_SID.with(|s| *s.borrow_mut() = None);
            assert!(matches!(start, Start::Beside), "nothing handed to {who}'s pipe");
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(intake.take().is_empty(), "and nothing arrived");
        SERVER_SID.with(|s| *s.borrow_mut() = Some(own));
        let start = claim_at(name(), std::slice::from_ref(&set), true);
        SERVER_SID.with(|s| *s.borrow_mut() = None);
        assert!(matches!(start, Start::Handed), "this user's own pipe gets the Set");
        settle_front();
    }

    /// The copy a Set is handed to may bring its window to the front - Windows refuses that to a
    /// program behind others unless the launch the person made says so (#1356) - and one only asked
    /// whether it runs, or run by another user, may not.
    #[cfg(windows)]
    #[test]
    fn the_running_copy_may_come_to_the_front() {
        // (the window-forward flag is the process's own: tests that set or read it take turns)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("forward");
        let Start::First(Some(_intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let set = std::env::temp_dir().join("Forward.ablecraft");
        let let_forward = || LET_FORWARD.with(|l| l.borrow_mut().split_off(0));
        assert!(matches!(claim_at(name(), &[], false), Start::Beside));
        SERVER_PID.with(|s| s.set(Some(4)));
        let other = claim_at(name(), std::slice::from_ref(&set), true);
        SERVER_PID.with(|s| s.set(None));
        assert!(matches!(other, Start::Beside) && let_forward().is_empty(), "neither only asked nor another user's");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed));
        assert_eq!(let_forward(), [std::process::id()], "the process serving the pipe, here this one");
        settle_front();
    }

    /// Connections that never send or close give their places up after a while, so a later
    /// launch's Set still arrives.
    #[test]
    fn idle_connections_dont_stop_the_hand_overs() {
        // (the window-forward flag is the process's own: tests that set or read it take turns)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("idle");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let idle: Vec<Stream> = (0..HANDOVERS_AT_ONCE).filter_map(|_| Stream::connect(name()).ok()).collect();
        assert_eq!(idle.len(), HANDOVERS_AT_ONCE);
        std::thread::sleep(HANDOVER_WAIT + std::time::Duration::from_millis(500));
        let set = std::env::temp_dir().join("Idle.ablecraft");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed));
        let mut got = vec![];
        got.extend(wait_for(&intake));
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &vec![set.clone()])), "{got:?}");
        drop(idle);
        settle_front();
    }

    /// A copy that is closing takes no hand-over: no ACK, so the launch opens its Set itself
    /// (#1095); an open one acknowledges the same lines.
    #[test]
    fn a_closing_copy_takes_no_hand_over() {
        for closing in [true, false] {
            let name = test_name(if closing { "closing" } else { "open" });
            let listener = ListenerOptions::new().name(name()).create_sync().expect("listens");
            let reader = std::thread::spawn(move || read_handover_unless(listener.accept().expect("a launch"), &std::sync::atomic::AtomicBool::new(closing)));
            let mut conn = Stream::connect(name()).expect("connects");
            conn.write_all(format!("a.ablecraft\n{END}\n").as_bytes()).and_then(|_| conn.flush()).expect("writes");
            let mut line = String::new();
            if !closing {
                BufReader::new(&mut conn).read_line(&mut line).expect("answered");
            }
            let got = reader.join().unwrap();
            assert_eq!((got.is_none(), line.trim() == ACK), (closing, !closing));
        }
    }

    /// A hand-over cut off partway - a path line sent, then nothing until the wait is over - is
    /// not opened by the running copy: the launch gets no ACK and opens its Set itself, so the
    /// Set opens once (#806: the running copy opened the part that had come, and the launch
    /// opened it too).
    #[test]
    fn a_hand_over_cut_off_partway_opens_nothing() {
        // (its connections can set the window-forward flag: it takes turns with the tests that read it)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("cut");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let set = std::env::temp_dir().join("Cut Off.ablecraft");
        let mut conn = Stream::connect(name()).expect("connects");
        conn.write_all(format!("{}\n", set.display()).as_bytes()).and_then(|_| conn.flush()).expect("writes");
        // (the launch stalls past the wait, sending no END - then, with no ACK, it gives up, opens
        // its Set itself and goes: its end of the connection closes. Closed once the running
        // copy's reader of it has waited its HANDOVER_WAIT out - that reader's own start, waited
        // for, not a fixed time from here: on a loaded machine the reader started late, and a close
        // still inside its wait read as an older launch's hand-over - #1035)
        let line = set.display().to_string();
        let t0 = std::time::Instant::now();
        let began = loop {
            if let Some(&(_, b)) = READ_BEGAN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(l, _)| *l == line) {
                break b;
            }
            assert!(t0.elapsed() < std::time::Duration::from_secs(60), "the running copy never read the hand-over");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        std::thread::sleep((began + HANDOVER_WAIT + std::time::Duration::from_millis(300)).saturating_duration_since(std::time::Instant::now()));
        drop(conn);
        let mut got = vec![];
        for _ in 0..100 {
            got.extend(intake.take());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(_))), "nothing cut off is opened: {got:?}");
        // an older AbleCraft's hand-over - written and closed at once, with no END - still opens
        let old = std::env::temp_dir().join("Older Launch.ablecraft");
        let mut conn = Stream::connect(name()).expect("connects");
        conn.write_all(format!("{}\n", old.display()).as_bytes()).and_then(|_| conn.flush()).expect("writes");
        drop(conn);
        let mut got = vec![];
        got.extend(wait_for(&intake));
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &vec![old.clone()])), "an older launch's hand-over opens: {got:?}");
    }

    /// A launch with more Sets than one hand-over opens (100 chosen in Explorer) gets no ACK and
    /// opens them all itself; one with 64 is handed over whole (#828: 100 were acknowledged and
    /// the 36 past the 64th dropped without a word).
    #[test]
    fn a_hand_over_of_too_many_sets_is_not_taken() {
        // (its connections can set the window-forward flag: it takes turns with the tests that read it)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("many");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        let sets = |n: usize| -> Vec<PathBuf> { (0..n).map(|k| std::env::temp_dir().join(format!("Set {k}.ablecraft"))).collect() };
        let many = sets(100);
        assert!(matches!(claim_at(name(), &many, true), Start::Beside), "100 Sets: the launch opens them itself");
        let ok = sets(64);
        assert!(matches!(claim_at(name(), &ok, true), Start::Handed), "64 Sets are handed over");
        let mut got = vec![];
        got.extend(wait_for(&intake));
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &ok)), "the 64 arrive whole: {} intakes", got.len());
        assert!(!got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p.len() > 64 || p.contains(&many[99]))), "nothing of the 100");
    }

    /// More silent connections over time than there may be readers (HANDOVER_THREADS), all
    /// kept open: each stalled reader's read is ended after the wait, so a later launch's Set
    /// still arrives. On Windows, where a pipe read has no time limit, the readers piled up and
    /// every hand-over after them was dropped for good (#773).
    #[test]
    fn many_silent_connections_dont_stop_the_hand_overs_for_good() {
        // (the window-forward flag is the process's own: tests that set or read it take turns)
        let _front = FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("silent");
        let Start::First(Some(intake)) = claim_at(name(), &[], true) else { panic!("the first launch listens") };
        // (8 are read at once: rounds of 8 kept open past the wait, until more readers have
        // been started than HANDOVER_THREADS)
        let mut idle: Vec<Stream> = vec![];
        let rounds = HANDOVER_THREADS / HANDOVERS_AT_ONCE + 1;
        for _ in 0..rounds {
            idle.extend((0..HANDOVERS_AT_ONCE).filter_map(|_| Stream::connect(name()).ok()));
            std::thread::sleep(HANDOVER_WAIT + std::time::Duration::from_millis(300));
        }
        let set = std::env::temp_dir().join("Silent.ablecraft");
        let mut got = vec![];
        // (a launch or two may come while ended readers finish)
        for _ in 0..3 {
            if matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Handed) {
                got.extend(wait_for(&intake));
                break;
            }
        }
        assert!(got.iter().any(|r| matches!(r, craft_platform::open::Intake::Open(p) if p == &vec![set.clone()])), "{} silent connections stopped the hand-over: {got:?}", idle.len());
        drop(idle);
        settle_front();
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

    /// Each home gets a secret of its own, from the system's random source: another account
    /// can't work it out to make the pipe first (#126).
    #[test]
    fn each_home_gets_its_own_secret() {
        let base = crate::test_dir::TestDir::new("keys");
        let (a, b) = (super::secret_in(&base.join("a")), super::secret_in(&base.join("b")));
        assert_eq!(a.len(), 32);
        assert_ne!(a, b, "two homes, two secrets");
    }

    /// An empty or damaged key is replaced by a good one that is then kept (#502).
    #[test]
    fn a_damaged_key_is_replaced_and_kept() {
        let dir = crate::test_dir::TestDir::new("key");
        for bad in ["", "not a key", "0123"] {
            std::fs::write(dir.join("instance.key"), bad).unwrap();
            let a = super::secret_in(&dir);
            assert_eq!(a.len(), 32, "{a}");
            assert_eq!(std::fs::read_to_string(dir.join("instance.key")).unwrap(), a, "written whole");
            assert_eq!(super::secret_in(&dir), a, "the same next time");
        }
        // (no work files left beside it)
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }
}

/// A running copy that doesn't answer (all its readers busy) leaves the Sets with the launch,
/// which opens them itself beside it: they are never lost (#505).
#[cfg(test)]
mod ack_tests {
    use super::*;

    #[test]
    fn a_hand_over_not_taken_stays_with_the_launch() {
        // (its connections can set the window-forward flag: it takes turns with the tests that read it)
        let _front = super::tests::FRONT_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let name = test_name("ack");
        // a copy that takes the connection and never answers
        let listener = ListenerOptions::new().name(name()).create_sync().expect("a listener");
        let silent = std::thread::spawn(move || {
            let conn = listener.incoming().flatten().next();
            std::thread::sleep(HANDOVER_WAIT + std::time::Duration::from_secs(2));
            drop(conn);
        });
        let set = std::env::temp_dir().join("Song.ablecraft");
        assert!(matches!(claim_at(name(), std::slice::from_ref(&set), true), Start::Beside), "not handed: opened by this launch");
        let _ = silent.join();
    }
}

/// Without hard links the key is still made once and kept: every launch finds the same pipe
/// (#606).
#[cfg(test)]
mod no_link_tests {
    #[test]
    fn the_key_is_kept_without_hard_links() {
        let dir = crate::test_dir::TestDir::new("nolink");
        let no_links = |_: &std::path::Path, _: &std::path::Path| Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no hard links here"));
        let first = super::secret_linked_with(&dir, no_links);
        let second = super::secret_linked_with(&dir, no_links);
        assert_eq!(first.len(), 32);
        assert_eq!(first, second, "the same key on the next launch");
    }
}

/// A running copy that answers the connect but breaks off the hand-over leaves its socket in
/// place: the launch opens its Sets itself beside it and never takes the socket over (#506).
#[cfg(test)]
mod broken_handover_tests {
    use super::*;

    #[test]
    fn a_hand_over_broken_off_leaves_the_running_copys_socket() {
        let name = test_name("broken");
        // a copy that takes the connection and closes it unread, then waits for the next one
        let listener = ListenerOptions::new().name(name()).create_sync().expect("a listener");
        let (tx, rx) = std::sync::mpsc::channel();
        let running = std::thread::spawn(move || {
            let mut incoming = listener.incoming();
            drop(incoming.next());
            // (still the one answering: a later connect reaches this listener)
            if let Some(Ok(_c)) = incoming.next() {
                let _ = tx.send(());
            }
        });
        // more than any pipe buffer holds, so the write fails once the copy closes
        let sets: Vec<PathBuf> = (0..4000).map(|i| std::env::temp_dir().join(format!("{}-{i}.ablecraft", "x".repeat(200)))).collect();
        let got = claim_at(name(), &sets, true);
        assert!(matches!(got, Start::Beside), "the launch runs beside the copy, not as the first ({})", match got { Start::First(Some(_)) => "First(Some)", Start::First(None) => "First(None)", Start::Handed => "Handed", Start::Beside => "Beside" });
        // the running copy still answers on its socket
        let _ = Stream::connect(name());
        assert!(rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok(), "the running copy's socket still answers");
        let _ = running.join();
    }
}
