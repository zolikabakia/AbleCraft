//! For tests: an allocator that counts the allocations and frees made on one thread while it is
//! asked to (`count`), so a test can show that code meant for the audio thread asks for no
//! memory and gives none back. Everything else goes straight to the system allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static FREES: Cell<usize> = const { Cell::new(0) };
    /// the largest single allocation (bytes) while counting
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

fn note_size(bytes: usize) {
    if ON.try_with(|o| o.get()).unwrap_or(false) {
        let _ = LARGEST.try_with(|n| n.set(n.get().max(bytes)));
    }
}

fn note(which: &'static std::thread::LocalKey<Cell<usize>>) {
    // (`try_with`: a thread being torn down has no locals left, and isn't counted)
    if ON.try_with(|o| o.get()).unwrap_or(false) {
        let _ = which.try_with(|n| n.set(n.get() + 1));
    }
}

// SAFETY: every call is passed on unchanged to the system allocator; the counting only touches
// this thread's own `Cell`s, which ask for no memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(&ALLOCS);
        note_size(layout.size());
        // SAFETY: the caller's layout, as `GlobalAlloc::alloc` requires
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(&ALLOCS);
        note_size(layout.size());
        // SAFETY: as above
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note(&FREES);
        // SAFETY: `ptr` came from this allocator (that is, the system's) with this layout
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note(&ALLOCS);
        note_size(new_size);
        // SAFETY: as above
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Runs `f`, and how many allocations (growing one counts) and frees it made on this thread.
pub fn count<R>(f: impl FnOnce() -> R) -> (usize, usize, R) {
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    ON.with(|o| o.set(true));
    let r = f();
    ON.with(|o| o.set(false));
    (ALLOCS.with(|n| n.get()), FREES.with(|n| n.get()), r)
}

/// Runs `f`, and the largest single allocation (bytes) it made on this thread: a test can show
/// that something big - a clip's notes, the whole Set - isn't copied.
pub fn largest<R>(f: impl FnOnce() -> R) -> (usize, R) {
    LARGEST.with(|n| n.set(0));
    ON.with(|o| o.set(true));
    let r = f();
    ON.with(|o| o.set(false));
    (LARGEST.with(|n| n.get()), r)
}

#[cfg(test)]
mod tests {
    /// The counter sees what this thread asks for and gives back, and nothing when not asked.
    #[test]
    fn allocations_are_counted() {
        let (a, f, ()) = super::count(|| drop(std::hint::black_box(vec![1u8; 64])));
        assert_eq!((a, f), (1, 1));
        let (a, f, ()) = super::count(|| {});
        assert_eq!((a, f), (0, 0));
        let (big, ()) = super::largest(|| drop(std::hint::black_box(vec![1u8; 100_000])));
        assert!(big >= 100_000);
    }
}
