//! Test-only allocation counting helper for wasm host tests.
//!
//! Counting is thread-local so tests can verify retained input paths without
//! observing allocations from other test threads.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

pub struct CountingAllocator;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ENABLED.with(|enabled| {
            if enabled.get() {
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
    ENABLED.with(|enabled| enabled.set(false));
    ALLOCATIONS.with(|allocations| allocations.set(0));
    ENABLED.with(|enabled| enabled.set(true));
    let _guard = CountingGuard;
    f();
    drop(_guard);
    ALLOCATIONS.with(Cell::get)
}
