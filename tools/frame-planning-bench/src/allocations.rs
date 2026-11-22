//! Counts heap allocations, so each stage reports how many it made per frame.
//!
//! Every allocation and reallocation of the process counts, the engine's and
//! the benchmark's alike; the benchmark's frame loop allocates nothing once
//! its sample buffers are reserved, so what a stage counts is the engine's.
//! Engine-gl's own counter (`allocation_counter.rs`) is compiled for its
//! tests only, so this tool brings its own.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub struct CountingAllocator;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

// SAFETY: forwards every call to `System` unchanged; the counter only observes.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout)
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Relaxed);
        System.realloc(pointer, layout, size)
    }
}

/// Allocations and reallocations made so far by the whole process.
pub fn allocations_so_far() -> u64 {
    ALLOCATIONS.load(Relaxed)
}
