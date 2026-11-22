//! How much memory a game expects to need when it runs in a browser.
//!
//! A WebAssembly program's memory only grows, and the allocator grows it a
//! little at a time, as allocations ask. Where the browser can't grow the
//! memory in place (32-bit devices give it no room to grow into), each growth
//! copies the whole memory, so a game that loads tens of megabytes in small
//! pieces pays for many copies of an ever larger memory. Reserving what the
//! game expects to need, once at startup, pays for one growth of a small
//! memory instead (ADR 0083). Only the web host reads it; native hosts have
//! virtual memory and libretro has its frontend's.

/// How much WebAssembly memory the web host reserves when the game starts.
///
/// The default grows the memory as the game allocates. A game that knows how
/// much it needs asks for it with [`WebHeap::reserve_mebibytes`]: the host
/// grows the memory to that size before anything else runs, and the
/// allocator hands out that space before it grows the memory again. Memory
/// the game never touches costs address space, not RAM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebHeap {
    reserved_bytes: u64,
}

/// One mebibyte, the unit [`WebHeap::reserve_mebibytes`] counts in.
const MEBIBYTE: u64 = 1024 * 1024;

impl WebHeap {
    /// Grow the memory only as the game allocates.
    pub const GROWS_AS_NEEDED: Self = Self { reserved_bytes: 0 };

    /// Grow the memory to `mebibytes` MiB at startup. Values under what the
    /// program already holds at startup reserve nothing more.
    pub const fn reserve_mebibytes(mebibytes: u32) -> Self {
        Self {
            reserved_bytes: mebibytes as u64 * MEBIBYTE,
        }
    }

    /// The size the memory is grown to at startup, in bytes; zero when it
    /// grows as needed.
    pub const fn reserved_bytes(self) -> u64 {
        self.reserved_bytes
    }
}

impl Default for WebHeap {
    fn default() -> Self {
        Self::GROWS_AS_NEEDED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_reserves_nothing() {
        assert_eq!(WebHeap::default(), WebHeap::GROWS_AS_NEEDED);
        assert_eq!(WebHeap::default().reserved_bytes(), 0);
    }

    #[test]
    fn a_reserve_is_counted_in_mebibytes() {
        assert_eq!(WebHeap::reserve_mebibytes(64).reserved_bytes(), 67_108_864);
    }
}
