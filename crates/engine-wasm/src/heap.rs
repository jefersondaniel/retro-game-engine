//! Reserving the WebAssembly memory a game asked for (`GameConfig::web_heap`).
//!
//! Called once, from `runtime::run` on the page's thread, before anything else
//! allocates much. Engine Web Workers instantiate the same module with memories
//! of their own and never reach `runtime::run`, so they reserve nothing: a size
//! set at link time would be paid by every one of them.
//!
//! The memory is grown through the allocator, not with `memory.grow` directly:
//! one allocation as large as what is missing, freed at once. The allocator of
//! `wasm32-unknown-unknown` (dlmalloc, through `std`) grows the memory by what
//! a request needs, in 64 KiB pages, and puts the new pages at the end of the
//! space it hands out; freeing the allocation gives them back to that space,
//! from which later allocations are cut before it grows again. It never
//! returns pages to the memory, which WebAssembly can't shrink. Pages grown
//! past the allocator's knowledge would be lost to it.
//!
//! Browsers map new pages without writing them, so untouched pages cost
//! address space, not RAM. Where the memory can't grow in place (32-bit
//! browsers), the one growth here copies the small startup memory.

use engine_core::WebHeap;

/// Bytes in a WebAssembly memory page.
#[cfg(target_arch = "wasm32")]
const WASM_PAGE_BYTES: u64 = 64 * 1024;

/// What reserving did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeapReserve {
    /// Nothing was asked for, or the memory already held as much.
    NotNeeded,
    /// The memory grew from `from_bytes` to `to_bytes`.
    Grown { from_bytes: u64, to_bytes: u64 },
    /// The browser refused to grow the memory by `missing_bytes`.
    Refused { missing_bytes: u64 },
}

/// Grow the memory to the size `heap` asks for, if it is smaller.
pub(crate) fn reserve(heap: WebHeap) -> HeapReserve {
    let current = memory_bytes();
    let Some(missing) = bytes_to_reserve(heap.reserved_bytes(), current) else {
        return HeapReserve::NotNeeded;
    };
    // More than an allocation can ask for is refused like any other size
    // the browser won't give.
    let allocated = usize::try_from(missing).is_ok_and(allocate_and_free);
    if allocated {
        HeapReserve::Grown {
            from_bytes: current,
            to_bytes: memory_bytes(),
        }
    } else {
        HeapReserve::Refused {
            missing_bytes: missing,
        }
    }
}

/// How much to allocate so the memory holds `wanted` bytes, when it holds
/// `current`: `None` when it already does.
fn bytes_to_reserve(wanted: u64, current: u64) -> Option<u64> {
    wanted.checked_sub(current).filter(|missing| *missing > 0)
}

/// Allocate `bytes` and free them at once, leaving the space to the
/// allocator; false when the allocation failed.
fn allocate_and_free(bytes: usize) -> bool {
    let Ok(layout) = std::alloc::Layout::from_size_align(bytes, 1) else {
        return false;
    };
    // SAFETY: the layout has a nonzero size (`bytes_to_reserve` gives none
    // under one), and the block is freed with the same layout, unread.
    unsafe {
        let block = std::alloc::alloc(layout);
        if block.is_null() {
            return false;
        }
        // Keeps the compiler from removing an allocation nothing reads.
        let block = std::hint::black_box(block);
        std::alloc::dealloc(block, layout);
    }
    true
}

#[cfg(target_arch = "wasm32")]
fn memory_bytes() -> u64 {
    core::arch::wasm32::memory_size(0) as u64 * WASM_PAGE_BYTES
}

/// Native builds of this crate exist for its tests only; their memory never
/// needs reserving.
#[cfg(not(target_arch = "wasm32"))]
fn memory_bytes() -> u64 {
    u64::MAX
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEBIBYTE: u64 = 1024 * 1024;

    #[test]
    fn reserves_what_the_memory_lacks() {
        assert_eq!(
            bytes_to_reserve(64 * MEBIBYTE, 2 * MEBIBYTE),
            Some(62 * MEBIBYTE)
        );
    }

    #[test]
    fn reserves_nothing_when_the_memory_holds_enough_or_nothing_is_asked() {
        assert_eq!(bytes_to_reserve(2 * MEBIBYTE, 64 * MEBIBYTE), None);
        assert_eq!(bytes_to_reserve(64 * MEBIBYTE, 64 * MEBIBYTE), None);
        assert_eq!(bytes_to_reserve(0, 2 * MEBIBYTE), None);
    }

    #[test]
    fn a_size_past_what_one_allocation_can_ask_is_still_missing() {
        // On the web an allocation's size is 32 bits: the reserve is then
        // refused, with its warning, not taken for unneeded.
        assert_eq!(
            bytes_to_reserve(8192 * MEBIBYTE, 2 * MEBIBYTE),
            Some(8190 * MEBIBYTE)
        );
    }

    #[test]
    fn nothing_is_reserved_off_the_web() {
        assert_eq!(
            reserve(WebHeap::reserve_mebibytes(64)),
            HeapReserve::NotNeeded
        );
    }
}
