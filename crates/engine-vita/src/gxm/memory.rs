//! Memory the GPU reads and draws into.

use std::ffi::c_void;

use anyhow::Result;

use crate::sys;

/// Where a block lives. Video memory is faster for the GPU and comes in
/// 256 KiB steps; main memory comes in 4 KiB steps. Both are uncached for the
/// CPU: writing in order is fast, reading is very slow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Main,
    Video,
}

impl Place {
    const fn step(self) -> usize {
        match self {
            Self::Main => 4 * 1024,
            Self::Video => 256 * 1024,
        }
    }

    const fn kind(self) -> u32 {
        match self {
            Self::Main => sys::MEMORY_MAIN_UNCACHED,
            Self::Video => sys::MEMORY_VIDEO,
        }
    }
}

/// A block of memory mapped for the GPU, freed when dropped. Whoever drops
/// one first makes sure the GPU is done with it.
pub(crate) struct GpuMemory {
    block: sys::Uid,
    base: *mut c_void,
    size: usize,
    mapped: bool,
}

impl GpuMemory {
    /// At least `size` bytes the GPU can read and write, zeroed.
    pub(crate) fn new(place: Place, size: usize) -> Result<Self> {
        let mut memory = Self::unmapped(place, size)?;
        // SAFETY: the block is `size` bytes at `base`.
        sys::check("sceGxmMapMemory", unsafe {
            sys::sceGxmMapMemory(memory.base, memory.size as u32, sys::GXM_READ_WRITE)
        })?;
        memory.mapped = true;
        Ok(memory)
    }

    /// The same, preferring video memory for what fills its large steps and
    /// falling back to main memory when it is full.
    pub(crate) fn for_texture(size: usize) -> Result<Self> {
        if size >= Place::Video.step() {
            if let Ok(memory) = Self::new(Place::Video, size) {
                return Ok(memory);
            }
        }
        Self::new(Place::Main, size)
    }

    /// A block the caller maps itself: shader code has its own mapping
    /// calls.
    pub(crate) fn unmapped(place: Place, size: usize) -> Result<Self> {
        let size = size.max(1).next_multiple_of(place.step());
        // SAFETY: the name is a C string and no options are given.
        let block = sys::check("sceKernelAllocMemBlock", unsafe {
            sys::sceKernelAllocMemBlock(
                c"rge".as_ptr(),
                place.kind(),
                size as u32,
                std::ptr::null(),
            )
        })?;
        let mut memory = Self {
            block,
            base: std::ptr::null_mut(),
            size,
            mapped: false,
        };
        // SAFETY: `block` was just allocated; the call writes one pointer.
        sys::check("sceKernelGetMemBlockBase", unsafe {
            sys::sceKernelGetMemBlockBase(block, &mut memory.base)
        })?;
        memory.bytes_mut().fill(0);
        Ok(memory)
    }

    /// The block's address, never to be freed: for what the GPU and the screen
    /// use until the process ends, and the system then takes back.
    pub(crate) fn leak(self) -> *mut c_void {
        std::mem::ManuallyDrop::new(self).base
    }

    pub(crate) fn base(&self) -> *mut c_void {
        self.base
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    /// The bytes, for writing. The GPU must not be reading the part written.
    pub(crate) fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: the block is `size` bytes at `base`, owned by `self`.
        unsafe { std::slice::from_raw_parts_mut(self.base.cast(), self.size) }
    }
}

impl Drop for GpuMemory {
    fn drop(&mut self) {
        // SAFETY: both calls undo what `new` did, once.
        unsafe {
            if self.mapped {
                sys::sceGxmUnmapMemory(self.base);
            }
            sys::sceKernelFreeMemBlock(self.block);
        }
    }
}
