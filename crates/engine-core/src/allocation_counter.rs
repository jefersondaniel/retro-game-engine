//! Test-only allocation counting helper.
//!
//! Unit tests use this to verify hot paths reuse preallocated storage after a
//! warm-up pass, and that large buffers are allocated once rather than built
//! and copied. Counting is thread-local so concurrent tests on other threads
//! do not affect the measured closure.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

pub struct CountingAllocator;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Allocations of at least this many bytes are counted; 0 counts all.
    static SMALLEST_COUNTED: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ENABLED.with(|enabled| {
            if enabled.get() && layout.size() >= SMALLEST_COUNTED.with(Cell::get) {
                ALLOCATIONS.with(|allocations| allocations.set(allocations.get() + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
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
    count_allocations_of_at_least(0, f)
}

/// How many allocations of at least `bytes` bytes `f` makes. A `Vec` that
/// grows by reallocating counts once per new buffer.
pub(crate) fn count_allocations_of_at_least<F: FnOnce()>(bytes: usize, f: F) -> usize {
    ENABLED.with(|enabled| enabled.set(false));
    SMALLEST_COUNTED.with(|smallest| smallest.set(bytes));
    ALLOCATIONS.with(|allocations| allocations.set(0));
    ENABLED.with(|enabled| enabled.set(true));
    let _guard = CountingGuard;
    f();
    drop(_guard);
    ALLOCATIONS.with(Cell::get)
}
