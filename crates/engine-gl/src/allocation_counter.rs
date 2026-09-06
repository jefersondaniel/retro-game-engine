//! Test-only allocation counter for renderer hot-path checks.
//!
//! Tests use this to verify pre-reserved batch scratch can rebuild stable frames
//! without allocating. Counting is thread-local to avoid observing allocations
//! from other test threads.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};

pub struct CountingAllocator;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    static GUARD: RefCell<()> = const { RefCell::new(()) };
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNTING.with(|counting| {
            if counting.get() {
                ALLOCATIONS.with(|allocations| allocations.set(allocations.get() + 1));
            }
        });
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

pub(crate) fn count_allocations<F: FnOnce()>(f: F) -> usize {
    GUARD.with(|guard| {
        let _guard = guard.borrow_mut();
        ALLOCATIONS.with(|allocations| allocations.set(0));
        COUNTING.with(|counting| counting.set(true));
        f();
        COUNTING.with(|counting| counting.set(false));
        ALLOCATIONS.with(Cell::get)
    })
}
