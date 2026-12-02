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
