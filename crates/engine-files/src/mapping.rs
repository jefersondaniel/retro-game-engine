//! A read-only `memmap2` mapping behind `engine_core::FileBytes`.
//!
//! The mapping outlives the file handle it was made from: POSIX and Windows
//! both keep a mapped file's data reachable after its descriptor closes, so
//! a host closes the file at once and holds no descriptor per mapped file.

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;

use engine_core::host::sources::DirectorySource;
use engine_core::{AssetPathCase, FileBytes, MappedFile};
use memmap2::{Mmap, MmapOptions};

/// A mapping of part of a file.
struct Mapping(Mmap);

impl MappedFile for Mapping {
    fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Map `length` bytes of `file` from `offset`, read-only. The offset need
/// not be a multiple of the page size: `memmap2` maps from the page that
/// holds it and starts the bytes there. A failure for want of address
/// space comes back as `std::io::ErrorKind::OutOfMemory`, as the system
/// reports it (`ENOMEM`, `ERROR_NOT_ENOUGH_MEMORY`).
pub fn map_file(file: &File, offset: u64, length: usize) -> std::io::Result<FileBytes> {
    // SAFETY: the bytes stay valid while the mapping lives, but another
    // program writing or truncating the file changes or removes them under
    // the reader, which Rust can't guard. That is the documented contract
    // of `load_binary_mapped` (ADR 0098): only content that stays as it is
    // is mapped, and files the game rewrites are read with `load_binary`.
    let mapping = unsafe { MmapOptions::new().offset(offset).len(length).map(file)? };
    read_ahead(&mapping);
    Ok(FileBytes::from_mapping(Arc::new(Mapping(mapping))))
}

/// Ask the system to read the mapped bytes in ahead of the game. A load
/// used to leave the whole file in memory; a mapping alone leaves it on the
/// disk, so the first read of each page would wait for the disk in whatever
/// frame decodes from it. Read ahead, the pages are in the system's cache
/// by the time the game reads them, and stay ones it can drop when memory
/// runs short.
///
/// The call is made where the file is mapped, on a load worker, never in a
/// frame; the system may make that worker wait while it queues the reads,
/// and a file larger than the memory left is read all the same, pushing
/// out other cache. The request is advice: a system that refuses it
/// changes nothing but when the pages arrive, so its error is not one.
/// Windows has no call this simple, and reads pages as they are touched.
#[cfg(unix)]
fn read_ahead(mapping: &Mmap) {
    let _ = mapping.advise(memmap2::Advice::WillNeed);
}

#[cfg(not(unix))]
fn read_ahead(_mapping: &Mmap) {}

/// A `DirectorySource` of `root` whose `read_mapped` maps with
/// [`map_file`].
pub fn directory_source(root: impl Into<PathBuf>, case: AssetPathCase) -> DirectorySource {
    DirectorySource::new(root, case).mapping_files_with(map_file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::AssetSource;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("rge-files-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_is_mapped_whole_and_outlives_its_handle() {
        let dir = TempDir::new("whole");
        std::fs::write(dir.0.join("data.pak"), b"0123456789").unwrap();
        let bytes = directory_source(&dir.0, AssetPathCase::Exact)
            .read_mapped("data.pak")
            .unwrap();
        assert!(bytes.is_mapped());
        assert_eq!(&bytes[..], b"0123456789");
    }

    #[test]
    fn a_part_at_an_offset_off_the_page_size_maps() {
        let dir = TempDir::new("offset");
        let contents: Vec<u8> = (0..20_000u32).map(|n| n as u8).collect();
        std::fs::write(dir.0.join("archive"), &contents).unwrap();
        let file = File::open(dir.0.join("archive")).unwrap();
        // As an APK asset stored at an odd offset in its package.
        let bytes = map_file(&file, 4_099, 10_000).unwrap();
        drop(file);
        assert!(bytes.is_mapped());
        assert_eq!(&bytes[..], &contents[4_099..14_099]);
    }

    #[test]
    fn an_empty_file_is_empty_bytes_and_not_mapped() {
        let dir = TempDir::new("empty");
        std::fs::write(dir.0.join("empty"), b"").unwrap();
        let bytes = directory_source(&dir.0, AssetPathCase::Exact)
            .read_mapped("empty")
            .unwrap();
        assert!(bytes.is_empty());
        assert!(!bytes.is_mapped());
    }

    #[test]
    fn a_missing_file_is_not_found() {
        let dir = TempDir::new("missing");
        let error = directory_source(&dir.0, AssetPathCase::Exact)
            .read_mapped("missing.pak")
            .unwrap_err();
        assert!(error.is::<engine_core::AssetNotFound>(), "{error:#}");
    }
}
