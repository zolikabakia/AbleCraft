//! Spreading heavy work that isn't the live audio over the processor's cores: rendering stems
//! and frozen clips, loading many samples, analysing audio. `map` runs a function on every
//! item over up to `perf::threads()` threads and returns the results in order. Work started
//! from inside it runs its own audio engine on one thread (so stems rendered side by side don't
//! each start a crowd of workers).

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    static INSIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A lock that is ready: on macOS the system's own one is made, in memory of its own, the first time a
/// lock is taken or tried. For every lock the audio thread can be the first to take: it must ask for no
/// memory there (#1736).
pub fn ready<T>(v: T) -> Mutex<T> {
    let m = Mutex::new(v);
    drop(m.lock());
    m
}

/// Whether this thread is one of `map`'s workers.
pub fn inside() -> bool {
    INSIDE.with(|c| c.get())
}

/// `f` on every item, over several threads; the results in the items' order.
pub fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    let threads = crate::engine::perf::threads().min(n);
    if threads <= 1 || inside() {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<R>>> = (0..n).map(|_| Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                INSIDE.with(|c| c.set(true));
                crate::engine::flush_denormals();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let r = f(&items[i]);
                    if let Ok(mut s) = slots[i].lock() {
                        *s = Some(r);
                    }
                }
            });
        }
    });
    slots.into_iter().map(|m| m.into_inner().ok().flatten().expect("every item was done")).collect()
}

#[cfg(test)]
mod tests {
    /// The locks on the audio's way are made ready (`ready`): in AbleCraft's own code and in its copies of
    /// the two plug-in hosts. (Only macOS asks for memory at the first lock, so only the tests that count
    /// it there - `engine::restart`'s, the Convolution Reverb's - fail for one that isn't.)
    #[test]
    fn the_audio_threads_locks_are_ready() {
        let (clap, vst3) = ("vendor/soundcraft-clap-host/src/ffi", "vendor/soundcraft-vst3-host/src/ffi");
        // (the file, how many it makes ready, and what it makes that only the interface's thread takes)
        for (file, n, ui) in [
            ("src/engine.rs".to_string(), 2, &[][..]),
            ("src/engine/restart.rs".into(), 1, &[]),
            ("src/convo.rs".into(), 1, &[]),
            ("src/fft.rs".into(), 1, &[]),
            (format!("{clap}/host.rs"), 1, &["timers: ", "fds: "]),
            (format!("{vst3}/host.rs"), 1, &["HostMessage { id: "]),
            (format!("{vst3}/process.rs"), 1, &["MemoryStream { inner: "]),
        ] {
            let Some(text) = crate::test_dir::repo_text(&file) else { return };
            // (without the tests, wherever they stand: a module ends with the first brace at the line's start)
            let mut parts = text.split("#[cfg(test)]\nmod ");
            let code: String = parts.next().into_iter().chain(parts.map(|m| m.split_once("\n}\n").map_or("", |x| x.1))).collect();
            let bare: Vec<&str> = code.lines().filter(|l| l.contains(concat!("Mutex::", "new(")) && !ui.iter().any(|u| l.contains(u))).collect();
            // (the hosts' own `ready` makes one)
            assert_eq!(bare.len(), usize::from(code.contains("fn ready<T>(")), "{file}: made ready where it is built? {bare:?}");
            assert_eq!(code.matches("ready(").count(), n, "{file}");
        }
    }

    #[test]
    fn results_come_back_in_order() {
        let items: Vec<u64> = (0..1000).collect();
        let out = super::map(&items, |x| x * x);
        assert_eq!(out, items.iter().map(|x| x * x).collect::<Vec<_>>());
        // nested: work inside a worker runs there, one by one
        let nested = super::map(&[1u32, 2, 3], |x| super::map(&[*x, *x], |y| y + 1).iter().sum::<u32>());
        assert_eq!(nested, vec![4, 6, 8]);
    }
}
