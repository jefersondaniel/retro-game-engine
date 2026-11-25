//! `FileBytes`: a whole file as `Assets::load_binary_mapped` loads it
//! (ADR 0098).
//!
//! Where a host can memory-map the file, the bytes are a read-only mapping:
//! the system reads them in when they are touched and can drop them again
//! under memory pressure, since the file still holds them, so they are not
//! the program's heap. Elsewhere (the web, a compressed Android asset, a
//! game's own source) they are the heap buffer the read produced, moved in
//! without a copy.
//!
//! `engine-core` maps nothing itself: it has no native-only dependency
//! (ADR 0003). Hosts implement [`MappedFile`] over their own mapping and
//! hand it to [`FileBytes::from_mapping`]; `host::sources::DirectorySource`
//! takes a host's mapping function, and [`map_or_read`] (exported as
//! `host::map_or_read`) is the rule every host follows when a mapping fails.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use crate::Result;

/// The bytes of a whole file: a read-only memory mapping where the host
/// could map it, else a heap buffer.
///
/// Cloning shares the bytes; the mapping is released when the last clone
/// drops. Read them as a `&[u8]` (it derefs to one), and ask
/// [`is_mapped`](Self::is_mapped) to count what the game really holds.
///
/// A mapped file must not change while it is mapped: a file another program
/// truncates makes the next read of the lost part crash the game on Unix,
/// and Windows refuses to delete or replace a mapped file while any clone
/// lives. Map only content that stays as it is; read files the game itself
/// rewrites with `Assets::load_binary`.
#[derive(Clone)]
pub struct FileBytes {
    storage: Storage,
}

#[derive(Clone)]
enum Storage {
    /// `Arc<Vec<u8>>`, not `Arc<[u8]>`: the read's buffer moves in, where an
    /// `Arc<[u8]>` would copy it after its counts.
    Heap(Arc<Vec<u8>>),
    Mapped(Arc<dyn MappedFile>),
}

/// A host's read-only mapping of a file, behind [`FileBytes`].
///
/// The bytes must stay valid, at the same address and length, for as long
/// as the value lives.
#[doc(hidden)]
pub trait MappedFile: Send + Sync + 'static {
    /// The mapped bytes.
    fn bytes(&self) -> &[u8];
}

impl FileBytes {
    /// Whether the bytes are a memory mapping rather than heap memory. The
    /// browser never maps; see ADR 0098 for each host.
    pub fn is_mapped(&self) -> bool {
        matches!(self.storage, Storage::Mapped(_))
    }

    /// Bytes a host mapped.
    #[doc(hidden)]
    pub fn from_mapping(mapping: Arc<dyn MappedFile>) -> Self {
        Self {
            storage: Storage::Mapped(mapping),
        }
    }
}

impl From<Vec<u8>> for FileBytes {
    /// Heap bytes, moved in without a copy.
    fn from(bytes: Vec<u8>) -> Self {
        Self {
            storage: Storage::Heap(Arc::new(bytes)),
        }
    }
}

impl Default for FileBytes {
    /// No bytes: an empty file, which is never mapped.
    fn default() -> Self {
        Self::from(Vec::new())
    }
}

impl Deref for FileBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match &self.storage {
            Storage::Heap(bytes) => bytes,
            Storage::Mapped(mapping) => mapping.bytes(),
        }
    }
}

impl AsRef<[u8]> for FileBytes {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl fmt::Debug for FileBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FileBytes")
            .field("len", &self.len())
            .field("mapped", &self.is_mapped())
            .finish()
    }
}

/// The rule every host follows to load a whole file of `length` bytes
/// mapped (ADR 0098), naming `path` in its errors:
///
/// - an empty file is empty bytes, never mapped, since `mmap` refuses an
///   empty range and Windows an empty file;
/// - a file larger than a slice can be (`isize::MAX` bytes: 2 GiB on a
///   32-bit host) fails, without mapping or reading;
/// - `map` maps it; when that fails for want of memory (on a 32-bit host,
///   most often address space), the load fails: reading the file to the
///   heap would need the same space;
/// - any other mapping failure (a file system that can't map, a file
///   handle the system won't map) reads it with `read` instead, as
///   `load_binary` would, and logs a warning.
#[doc(hidden)]
pub fn map_or_read(
    path: &str,
    length: u64,
    map: impl FnOnce(usize) -> std::io::Result<FileBytes>,
    read: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<FileBytes> {
    if length == 0 {
        return Ok(FileBytes::default());
    }
    // No slice is longer than `isize::MAX` bytes, so neither a mapping nor
    // the buffer a read would fill can hold more: on a 32-bit host that is
    // 2 GiB, half of what a `usize` counts.
    let Some(mapped_length) = usize::try_from(length)
        .ok()
        .filter(|&bytes| isize::try_from(bytes).is_ok())
    else {
        anyhow::bail!("asset {path:?} ({length} bytes) is larger than this host's address space");
    };
    match map(mapped_length) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::OutOfMemory => Err(anyhow::anyhow!(
            "not enough address space to map asset {path:?} ({length} bytes): {error}; \
             drop the mapped files no longer needed, or read this one in ranges"
        )),
        Err(error) => {
            log::warn!("could not map asset {path:?}, reading it to memory instead: {error}");
            read().map(FileBytes::from)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Vec<u8>);

    impl MappedFile for Fixed {
        fn bytes(&self) -> &[u8] {
            &self.0
        }
    }

    #[test]
    fn heap_bytes_are_the_buffer_moved_in() {
        let buffer = vec![1, 2, 3];
        let address = buffer.as_ptr();
        let bytes = FileBytes::from(buffer);
        assert_eq!(bytes.as_ptr(), address, "not copied");
        assert!(!bytes.is_mapped());
        let shared = bytes.clone();
        assert_eq!(shared.as_ptr(), address, "clones share");
    }

    #[test]
    fn mapped_bytes_read_through_the_mapping() {
        let bytes = FileBytes::from_mapping(Arc::new(Fixed(vec![4, 5])));
        assert!(bytes.is_mapped());
        assert_eq!(&bytes[..], [4, 5]);
        assert_eq!(format!("{bytes:?}"), "FileBytes { len: 2, mapped: true }");
    }

    fn mapped(length: usize) -> std::io::Result<FileBytes> {
        Ok(FileBytes::from_mapping(Arc::new(Fixed(vec![7; length]))))
    }

    fn unread() -> Result<Vec<u8>> {
        panic!("a file that maps is not read")
    }

    #[test]
    fn an_empty_file_is_never_mapped() {
        let bytes = map_or_read("empty", 0, |_| panic!("not mapped"), unread).unwrap();
        assert!(bytes.is_empty());
        assert!(!bytes.is_mapped());
    }

    #[test]
    fn a_file_maps_when_it_can() {
        let bytes = map_or_read("a.pak", 3, mapped, unread).unwrap();
        assert!(bytes.is_mapped());
        assert_eq!(&bytes[..], [7, 7, 7]);
    }

    #[test]
    fn a_mapping_refused_for_want_of_memory_fails_instead_of_reading() {
        let error = map_or_read(
            "big.pak",
            3,
            |_| Err(std::io::ErrorKind::OutOfMemory.into()),
            unread,
        )
        .unwrap_err();
        assert!(
            format!("{error:#}").contains("not enough address space"),
            "{error:#}"
        );
    }

    #[test]
    fn other_mapping_failures_read_the_file() {
        let bytes = map_or_read(
            "a.pak",
            2,
            |_| Err(std::io::ErrorKind::Unsupported.into()),
            || Ok(vec![1, 2]),
        )
        .unwrap();
        assert!(!bytes.is_mapped());
        assert_eq!(&bytes[..], [1, 2]);
    }

    #[test]
    fn a_file_longer_than_a_slice_can_be_fails_without_mapping_or_reading() {
        let longest_slice = isize::MAX as u64;
        for length in [longest_slice + 1, u64::MAX] {
            let error = map_or_read("huge", length, |_| panic!("mapped"), unread).unwrap_err();
            assert!(error.to_string().contains("larger than"), "{error:#}");
        }
    }
}
