//! Test-only allocation counter for software host hot-path assertions.
//!
//! Counting is thread-local so decoder, reaper, and concurrently running test
//! threads cannot contaminate a warmed game-thread `AudioBackend::fill` check.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

pub struct CountingAllocator;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    static FREES: Cell<usize> = const { Cell::new(0) };
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ENABLED.with(|enabled| {
            if enabled.get() {
                ALLOCATIONS.with(|allocations| allocations.set(allocations.get() + 1));
                LARGEST.with(|largest| largest.set(largest.get().max(layout.size())));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // Not `with`: a thread's own values are freed after these are gone.
        if ENABLED.try_with(Cell::get) == Ok(true) {
            FREES.with(|frees| frees.set(frees.get() + 1));
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}

struct CountingGuard;

impl Drop for CountingGuard {
    fn drop(&mut self) {
        ENABLED.with(|enabled| enabled.set(false));
    }
}

pub(crate) fn count_allocations<F: FnOnce()>(f: F) -> usize {
    ENABLED.with(|enabled| enabled.set(false));
    ALLOCATIONS.with(|allocations| allocations.set(0));
    ENABLED.with(|enabled| enabled.set(true));
    let guard = CountingGuard;
    f();
    drop(guard);
    ALLOCATIONS.with(Cell::get)
}

/// As [`count_allocations`], with what `f` freed on this thread.
pub(crate) fn count_allocations_and_frees<F: FnOnce()>(f: F) -> (usize, usize) {
    FREES.with(|frees| frees.set(0));
    (count_allocations(f), FREES.with(Cell::get))
}

/// Runs `f` and returns its result with the largest single allocation it
/// asked for on this thread, in bytes (growing a vector counts its new size).
pub(crate) fn largest_allocation<T>(f: impl FnOnce() -> T) -> (T, usize) {
    ENABLED.with(|enabled| enabled.set(false));
    LARGEST.with(|largest| largest.set(0));
    ENABLED.with(|enabled| enabled.set(true));
    let guard = CountingGuard;
    let result = f();
    drop(guard);
    (result, LARGEST.with(Cell::get))
}
