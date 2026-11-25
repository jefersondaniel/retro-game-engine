//! Mapped loads (ADR 0098): what each `take_*` hands over for each way a
//! binary asset was loaded, how mapped loads share handles, and what a
//! directory does with an empty file or a mapping that fails.
//!
//! The mapping here is a stand-in that reads the file into a buffer marked
//! mapped, so these tests run on every host; the native hosts' real
//! mappings are tested in their own crates.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;
use crate::host::{serve_request, RuntimeBuilder, ServedSources};
use crate::{
    AssetSource, Assets, BinaryAsset, BinaryAssetData, BinaryAssetMapped, BinaryAssetTaken,
    FileBytes, LoadDeps, Loader, MappedFile, ResourceStatus, StreamPayload,
};

const FILE: &[u8] = b"0123456789";

/// Mappings `counted_map` made that are alive now; only one test maps with
/// it, as tests run at once.
static LIVE_MAPPINGS: AtomicUsize = AtomicUsize::new(0);

struct StandInMapping {
    bytes: Vec<u8>,
    counted: bool,
}

impl MappedFile for StandInMapping {
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl Drop for StandInMapping {
    fn drop(&mut self) {
        if self.counted {
            LIVE_MAPPINGS.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

fn map_into_buffer(
    file: &std::fs::File,
    offset: u64,
    length: usize,
    counted: bool,
) -> std::io::Result<FileBytes> {
    let mut file = file;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)?;
    if counted {
        LIVE_MAPPINGS.fetch_add(1, Ordering::Relaxed);
    }
    Ok(FileBytes::from_mapping(Arc::new(StandInMapping {
        bytes,
        counted,
    })))
}

fn stand_in_map(file: &std::fs::File, offset: u64, length: usize) -> std::io::Result<FileBytes> {
    map_into_buffer(file, offset, length, false)
}

fn counted_map(file: &std::fs::File, offset: u64, length: usize) -> std::io::Result<FileBytes> {
    map_into_buffer(file, offset, length, true)
}

fn out_of_address_space(_: &std::fs::File, _: u64, _: usize) -> std::io::Result<FileBytes> {
    Err(std::io::ErrorKind::OutOfMemory.into())
}

fn cannot_map(_: &std::fs::File, _: u64, _: usize) -> std::io::Result<FileBytes> {
    Err(std::io::Error::other("this file system can't map"))
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rge-mapped-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("Data")).unwrap();
        std::fs::write(path.join("Data/data.pak"), FILE).unwrap();
        std::fs::write(path.join("Data/empty.pak"), b"").unwrap();
        Self(path)
    }

    fn mapped(&self) -> DirectorySource {
        DirectorySource::new(&self.0, AssetPathCase::Insensitive).mapping_files_with(stand_in_map)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Loads {
    assets: Assets,
    channels: crate::LoadChannels,
}

impl Loads {
    fn new() -> Self {
        let mut assets = RuntimeBuilder::new().unwrap().take_assets().unwrap();
        // As the directories below match paths.
        assets.set_path_case(AssetPathCase::Insensitive);
        let channels = assets.load_channels().unwrap();
        Self { assets, channels }
    }

    /// Answer every request so far from `content`, and settle them.
    fn pump(&mut self, content: &dyn AssetSource) -> usize {
        let mut served = 0;
        while let Ok(request) = self.channels.requests.try_recv() {
            let deps = LoadDeps::new(request.path.clone(), self.assets.dependency_requester());
            let completed = serve_request(&request, ServedSources::content(content), deps);
            self.channels.completions.send(completed).unwrap();
            served += 1;
        }
        self.assets.prepare().unwrap();
        served
    }
}

/// One load of `data.pak` each way.
#[derive(Clone, Copy)]
enum Load {
    Whole,
    Range,
    Mapped,
}

fn load(loads: &mut Loads, content: &dyn AssetSource, how: Load) -> BinaryAsset {
    let binary = match how {
        Load::Whole => loads.assets.load_binary("data/data.pak"),
        Load::Range => loads.assets.load_binary_range("data/data.pak", 2..5),
        Load::Mapped => loads.assets.load_binary_mapped("data/data.pak"),
    };
    loads.pump(content);
    assert_eq!(
        loads.assets.binary_status(binary).unwrap(),
        ResourceStatus::Ready
    );
    binary
}

#[test]
fn every_load_is_taken_as_the_table_says() -> Result<()> {
    let dir = TempDir::new("table");
    let content = dir.mapped();
    let mut loads = Loads::new();

    // take_binary
    let whole = load(&mut loads, &content, Load::Whole);
    assert_eq!(loads.assets.take_binary(whole)?, FILE);
    let range = load(&mut loads, &content, Load::Range);
    assert_eq!(loads.assets.take_binary(range)?, b"234");
    let mapped = load(&mut loads, &content, Load::Mapped);
    let error = loads.assets.take_binary(mapped).unwrap_err();
    assert!(error.is::<BinaryAssetMapped>(), "{error:#}");
    // Loads of a path share a handle until it is unloaded.
    loads.assets.unload_binary(whole)?;
    loads.assets.unload_binary(range)?;

    // take_binary_range
    let whole = load(&mut loads, &content, Load::Whole);
    let read = loads.assets.take_binary_range(whole)?;
    assert!(read.is_whole_file());
    assert_eq!(read.bytes, FILE);
    let range = load(&mut loads, &content, Load::Range);
    let read = loads.assets.take_binary_range(range)?;
    assert_eq!((read.start, &read.bytes[..]), (2, &b"234"[..]));
    // The refused take left the mapped load in place.
    let error = loads.assets.take_binary_range(mapped).unwrap_err();
    assert!(error.is::<BinaryAssetMapped>(), "{error:#}");
    loads.assets.unload_binary(whole)?;
    loads.assets.unload_binary(range)?;

    // take_binary_mapped
    let whole = load(&mut loads, &content, Load::Whole);
    let bytes = loads.assets.take_binary_mapped(whole)?;
    assert!(
        !bytes.is_mapped(),
        "a whole read stays the heap buffer it was"
    );
    assert_eq!(&bytes[..], FILE);
    let range = load(&mut loads, &content, Load::Range);
    let bytes = loads.assets.take_binary_mapped(range)?;
    assert!(!bytes.is_mapped());
    assert_eq!(&bytes[..], b"234", "exactly the range, as take_binary");
    let bytes = loads.assets.take_binary_mapped(mapped)?;
    assert!(bytes.is_mapped());
    assert_eq!(&bytes[..], FILE);

    // Each is taken once, whichever way.
    for binary in [whole, range, mapped] {
        let error = loads.assets.take_binary_mapped(binary).unwrap_err();
        assert!(error.is::<BinaryAssetTaken>(), "{error:#}");
    }
    let error = loads.assets.take_binary(mapped).unwrap_err();
    assert!(error.is::<BinaryAssetTaken>(), "{error:#}");
    Ok(())
}

#[test]
fn a_mapped_load_that_could_not_map_is_refused_the_same() -> Result<()> {
    // Without a mapping, a directory reads the file, as the web and a
    // compressed APK asset do: the game takes it the same way everywhere.
    let dir = TempDir::new("unmapped");
    let content = DirectorySource::new(&dir.0, AssetPathCase::Insensitive);
    let mut loads = Loads::new();
    let mapped = load(&mut loads, &content, Load::Mapped);
    let error = loads.assets.take_binary(mapped).unwrap_err();
    assert!(error.is::<BinaryAssetMapped>(), "{error:#}");
    let bytes = loads.assets.take_binary_mapped(mapped)?;
    assert!(!bytes.is_mapped());
    assert_eq!(&bytes[..], FILE);
    Ok(())
}

#[test]
fn mapped_loads_share_a_handle_apart_from_whole_and_ranged_ones() -> Result<()> {
    let dir = TempDir::new("shared");
    let content = dir.mapped();
    let mut loads = Loads::new();
    let first = loads.assets.load_binary_mapped("data/data.pak");
    let again = loads.assets.load_binary_mapped("DATA/data.PAK");
    let optional = loads.assets.load_optional_binary_mapped("data/data.pak");
    let whole = loads.assets.load_binary("data/data.pak");
    let range = loads.assets.load_binary_range("data/data.pak", 0..10);
    assert_eq!(first, again, "the path case is ignored here");
    assert_eq!(first, optional);
    assert_ne!(first, whole);
    assert_ne!(first, range);
    assert_eq!(loads.pump(&content), 3, "one read each way");
    assert!(loads.assets.take_binary_mapped(first)?.is_mapped());
    assert_eq!(loads.assets.take_binary(whole)?, FILE);
    assert_eq!(loads.assets.take_binary(range)?, FILE);
    // Unloaded, the path loads again.
    loads.assets.unload_binary(first)?;
    let next = loads.assets.load_binary_mapped("data/data.pak");
    assert_ne!(next, first);
    assert_eq!(loads.pump(&content), 1);
    Ok(())
}

/// A loader for raw bytes that a whole read of a `.pak` would run.
struct RefusingLoader;

impl Loader for RefusingLoader {
    type Output = BinaryAssetData;

    fn extensions(&self) -> &'static [&'static str] {
        &["pak"]
    }

    fn load(&self, _: StreamPayload, _: &LoadDeps) -> Result<BinaryAssetData> {
        anyhow::bail!("the loader ran")
    }
}

#[test]
fn a_mapped_load_runs_no_loader() -> Result<()> {
    let dir = TempDir::new("loader");
    let content = dir.mapped();
    let mut loads = Loads::new();
    loads.assets.register_loader(RefusingLoader)?;
    let whole = loads.assets.load_binary("data/data.pak");
    let mapped = loads.assets.load_binary_mapped("data/data.pak");
    loads.pump(&content);
    assert_eq!(loads.assets.binary_status(whole)?, ResourceStatus::Failed);
    assert_eq!(&loads.assets.take_binary_mapped(mapped)?[..], FILE);
    Ok(())
}

#[test]
fn an_empty_file_loads_as_empty_bytes_without_a_mapping() -> Result<()> {
    let dir = TempDir::new("empty");
    // Every mapping fails, so nothing may have tried one.
    let content =
        DirectorySource::new(&dir.0, AssetPathCase::Exact).mapping_files_with(out_of_address_space);
    let mut loads = Loads::new();
    let empty = loads.assets.load_binary_mapped("Data/empty.pak");
    loads.pump(&content);
    let bytes = loads.assets.take_binary_mapped(empty)?;
    assert!(bytes.is_empty());
    assert!(!bytes.is_mapped());
    Ok(())
}

#[test]
fn a_mapping_refused_for_want_of_address_space_fails_the_load() -> Result<()> {
    let dir = TempDir::new("no-space");
    let content =
        DirectorySource::new(&dir.0, AssetPathCase::Exact).mapping_files_with(out_of_address_space);
    let mut loads = Loads::new();
    let binary = loads.assets.load_binary_mapped("Data/data.pak");
    loads.pump(&content);
    assert_eq!(loads.assets.binary_status(binary)?, ResourceStatus::Failed);
    let error = loads.assets.binary_error(binary)?.expect("failed");
    assert!(
        format!("{error:#}").contains("not enough address space to map"),
        "{error:#}"
    );
    Ok(())
}

#[test]
fn a_file_that_cannot_be_mapped_otherwise_is_read() -> Result<()> {
    let dir = TempDir::new("unmappable");
    let content = DirectorySource::new(&dir.0, AssetPathCase::Exact).mapping_files_with(cannot_map);
    let mut loads = Loads::new();
    let binary = loads.assets.load_binary_mapped("Data/data.pak");
    loads.pump(&content);
    let bytes = loads.assets.take_binary_mapped(binary)?;
    assert!(!bytes.is_mapped());
    assert_eq!(&bytes[..], FILE);
    Ok(())
}

#[test]
fn a_missing_file_fails_with_asset_not_found_and_quietly_when_optional() -> Result<()> {
    let dir = TempDir::new("missing");
    let content = dir.mapped();
    let mut loads = Loads::new();
    let required = loads.assets.load_binary_mapped("data/missing.pak");
    let optional = loads.assets.load_optional_binary_mapped("data/other.pak");
    loads.pump(&content);
    for binary in [required, optional] {
        let error = loads.assets.binary_error(binary)?.expect("failed");
        assert!(error.is::<AssetNotFound>(), "{error:#}");
    }
    let warnings = loads.assets.take_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("missing.pak"), "{warnings:?}");
    Ok(())
}

#[test]
fn a_mounted_source_without_a_mapping_of_its_own_reads_the_file() -> Result<()> {
    struct Pack;
    impl AssetSource for Pack {
        fn read(&self, _: &str) -> Result<Vec<u8>> {
            Ok(FILE.to_vec())
        }
        fn probe(&self, _: &str) -> Result<Option<AssetEntry>> {
            Ok(None)
        }
        fn list(&self, _: &str) -> Result<Vec<AssetEntry>> {
            Ok(Vec::new())
        }
    }
    let mut loads = Loads::new();
    loads.assets.mount("pack", Pack)?;
    let binary = loads.assets.load_binary_mapped("pack://data.pak");
    loads.pump(&Pack);
    let bytes = loads.assets.take_binary_mapped(binary)?;
    assert!(!bytes.is_mapped());
    assert_eq!(&bytes[..], FILE);
    Ok(())
}

#[test]
fn the_mapping_lives_as_long_as_its_last_holder() -> Result<()> {
    let dir = TempDir::new("lifetime");
    let content =
        DirectorySource::new(&dir.0, AssetPathCase::Insensitive).mapping_files_with(counted_map);
    let mut loads = Loads::new();
    let before = LIVE_MAPPINGS.load(Ordering::Relaxed);

    // Unloading an untaken mapped load releases its mapping.
    let unloaded = loads.assets.load_binary_mapped("data/data.pak");
    loads.pump(&content);
    assert_eq!(LIVE_MAPPINGS.load(Ordering::Relaxed), before + 1);
    loads.assets.unload_binary(unloaded)?;
    assert_eq!(LIVE_MAPPINGS.load(Ordering::Relaxed), before);

    // A taken one lives in the game's clones, past the asset's unload.
    let taken = loads.assets.load_binary_mapped("data/data.pak");
    loads.pump(&content);
    let bytes = loads.assets.take_binary_mapped(taken)?;
    let clone = bytes.clone();
    loads.assets.unload_binary(taken)?;
    drop(bytes);
    assert_eq!(&clone[..], FILE);
    assert_eq!(LIVE_MAPPINGS.load(Ordering::Relaxed), before + 1);
    drop(clone);
    assert_eq!(LIVE_MAPPINGS.load(Ordering::Relaxed), before);
    Ok(())
}
