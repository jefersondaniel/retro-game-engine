//! Memory-mapped files for the hosts that read plain files (ADR 0098).
//!
//! `Assets::load_binary_mapped` hands a game a `FileBytes`, which
//! `engine-core` can only fill from the heap: it has no native-only
//! dependency (ADR 0003). The hosts that read plain files (`engine-native`
//! on desktop, iOS and Android, `engine-libretro` and `engine-sunxi`) map
//! them through this crate instead:
//!
//! - [`map_file`] maps part of an open file read-only with `memmap2`; it
//!   is the `MapFile` a `DirectorySource` takes, and the Android host maps
//!   an APK asset stored uncompressed with it, from the descriptor, offset
//!   and length the asset manager gives;
//! - [`directory_source`] is a `DirectorySource` that maps with it.
//!
//! What to do when a mapping fails is `engine_core::host::map_or_read`'s
//! rule, the same on every host. The browser has nothing to map, so on the
//! web this crate is empty.

#[cfg(not(target_arch = "wasm32"))]
mod mapping;

#[cfg(not(target_arch = "wasm32"))]
pub use mapping::{directory_source, map_file};
