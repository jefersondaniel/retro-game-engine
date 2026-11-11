//! What a ranged read really fetched (ADR 0048): `take_binary` returns exactly
//! the range, `take_binary_range` everything fetched, and the end of a file
//! behaves the same through every source.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;
use crate::host::{serve_request, RuntimeBuilder, ServedSources};
use crate::{
    AssetRangePastEnd, AssetSource, Assets, BinaryAsset, BinaryAssetData, BinaryAssetTaken,
    BinaryRange, HeldFile, LoadDeps, ResourceStatus,
};

const FILE: &[u8] = b"0123456789";

/// Can only read whole files, so it takes the default `read_range`.
struct WholeFiles;

impl AssetSource for WholeFiles {
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        match path {
            "data.pak" => Ok(FILE.to_vec()),
            _ => Err(AssetNotFound::new(path).into()),
        }
    }

    fn probe(&self, _: &str) -> Result<Option<AssetEntry>> {
        Ok(None)
    }

    fn list(&self, _: &str) -> Result<Vec<AssetEntry>> {
        Ok(Vec::new())
    }
}

struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rge-range-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("Data")).unwrap();
        std::fs::write(path.join("Data/data.pak"), FILE).unwrap();
        Self(path)
    }
}

impl Drop for TempFile {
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
        let channels = assets.load_channels().unwrap();
        Self { assets, channels }
    }

    fn pump(&mut self, content: &dyn AssetSource) {
        while let Ok(request) = self.channels.requests.try_recv() {
            let deps = LoadDeps::new(request.path.clone(), self.assets.dependency_requester());
            let completed = serve_request(&request, ServedSources::content(content), deps);
            self.channels.completions.send(completed).unwrap();
        }
        self.assets.prepare().unwrap();
    }

    fn read(&mut self, content: &dyn AssetSource, path: &str, range: Range<u64>) -> BinaryAsset {
        let binary = self.assets.load_binary_range(path, range);
        self.pump(content);
        binary
    }
}

fn past_end(assets: &Assets, binary: BinaryAsset) -> Option<AssetRangePastEnd> {
    assets
        .binary_error(binary)
        .unwrap()?
        .downcast_ref::<AssetRangePastEnd>()
        .cloned()
}

#[test]
fn a_source_that_read_the_whole_file_hands_it_over_when_asked() -> Result<()> {
    let mut loads = Loads::new();
    let exact = loads.read(&WholeFiles, "data.pak", 2..5);
    assert_eq!(loads.assets.take_binary(exact)?, b"234");

    let all = loads.read(&WholeFiles, "data.pak", 6..8);
    let read = loads.assets.take_binary_range(all)?;
    assert!(read.is_whole_file());
    assert_eq!((read.start, read.file_length), (0, Some(10)));
    assert_eq!(read.bytes, FILE);
    assert_eq!(read.get(6..8), Some(&b"67"[..]));

    // Taking it either way counts as the one take.
    let once = loads.read(&WholeFiles, "data.pak", 0..1);
    loads.assets.take_binary(once)?;
    let error = loads.assets.take_binary_range(once).unwrap_err();
    assert!(error.is::<BinaryAssetTaken>());
    Ok(())
}

#[test]
fn a_source_that_seeks_fetches_only_the_range() -> Result<()> {
    let dir = TempFile::new("seek");
    let content = DirectorySource::new(&dir.0, AssetPathCase::Exact);
    let mut loads = Loads::new();
    let part = loads.read(&content, "Data/data.pak", 2..5);
    let read = loads.assets.take_binary_range(part)?;
    assert!(!read.is_whole_file());
    assert_eq!(
        read,
        BinaryRange::new(2, b"234".to_vec()).with_file_length(10)
    );
    Ok(())
}

#[test]
fn a_whole_load_can_be_taken_as_a_range_too() -> Result<()> {
    let mut loads = Loads::new();
    let whole = loads.assets.load_binary("data.pak");
    loads.pump(&WholeFiles);
    assert!(loads.assets.take_binary_range(whole)?.is_whole_file());
    Ok(())
}

#[test]
fn the_end_of_a_file_behaves_the_same_on_every_source() -> Result<()> {
    let dir = TempFile::new("end");
    let directory = DirectorySource::new(&dir.0, AssetPathCase::Insensitive);
    let sources: [(&dyn AssetSource, &str); 2] =
        [(&directory, "data/DATA.pak"), (&WholeFiles, "data.pak")];
    for (content, path) in sources {
        let mut loads = Loads::new();

        let shortened = loads.read(content, path, 8..99);
        assert_eq!(loads.assets.take_binary(shortened)?, b"89", "{path}");

        let at_the_end = loads.read(content, path, 10..20);
        assert_eq!(loads.assets.take_binary(at_the_end)?, b"", "{path}");

        let past = loads.read(content, path, 11..20);
        assert_eq!(
            loads.assets.binary_status(past)?,
            ResourceStatus::Failed,
            "{path}"
        );
        assert_eq!(
            past_end(&loads.assets, past),
            Some(AssetRangePastEnd {
                path: path.to_string(),
                range: 11..20,
                file_length: Some(10),
            }),
            "{path}"
        );
    }
    Ok(())
}

#[test]
fn a_mounted_source_reports_the_path_as_the_game_wrote_it() -> Result<()> {
    let mut loads = Loads::new();
    loads.assets.mount("pack", WholeFiles)?;
    let past = loads.read(&WholeFiles, "pack://data.pak", 11..12);
    let error = past_end(&loads.assets, past).expect("past the end");
    assert_eq!(error.path, "pack://data.pak");
    Ok(())
}

/// Answers with whatever a test sets, like a misbehaving server.
struct Answers(BinaryRange);

impl AssetSource for Answers {
    fn read(&self, _: &str) -> Result<Vec<u8>> {
        anyhow::bail!("only ranged reads")
    }

    fn read_range(&self, _: &str, _: Range<u64>) -> Result<BinaryRange> {
        Ok(self.0.clone())
    }

    fn probe(&self, _: &str) -> Result<Option<AssetEntry>> {
        Ok(None)
    }

    fn list(&self, _: &str) -> Result<Vec<AssetEntry>> {
        Ok(Vec::new())
    }
}

#[test]
fn an_answer_that_misses_the_range_fails_the_load() -> Result<()> {
    let bytes = |count: usize| vec![7; count];
    let wrong = [
        ("later offset", BinaryRange::new(50, bytes(8))),
        ("before the range", BinaryRange::new(0, bytes(8))),
        (
            "too few bytes",
            BinaryRange::new(10, bytes(2)).with_file_length(100),
        ),
    ];
    for (name, answer) in wrong {
        let mut loads = Loads::new();
        let binary = loads.read(&Answers(answer), "data.pak", 10..18);
        assert_eq!(
            loads.assets.binary_status(binary)?,
            ResourceStatus::Failed,
            "{name}"
        );
    }

    // More than asked is fine, and so is a short read of a file whose size
    // the source cannot tell: that is the end of the file.
    let mut loads = Loads::new();
    let answer = Answers(BinaryRange::new(4, FILE[4..].to_vec()));
    let wider = loads.read(&answer, "data.pak", 5..7);
    assert_eq!(loads.assets.take_binary(wider)?, b"56");
    let short = loads.read(&answer, "data.pak", 8..99);
    assert_eq!(loads.assets.take_binary(short)?, b"89");
    let short = loads.read(&answer, "data.pak", 9..99);
    let read = loads.assets.take_binary_range(short)?;
    assert_eq!(read.file_length, Some(10), "a short read found the end");
    assert_eq!(read.get(9..99), Some(&b"9"[..]));
    Ok(())
}

struct CountedFile(Arc<AtomicUsize>);

impl HeldFile for CountedFile {
    fn copy_out(&self) -> Result<Vec<u8>> {
        Ok(FILE.to_vec())
    }
}

impl Drop for CountedFile {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn a_held_file_is_copied_only_when_asked_for_and_then_released() -> Result<()> {
    let held_data = |released: &Arc<AtomicUsize>| {
        let read = BinaryRange::new(2, b"234".to_vec()).with_file_length(10);
        BinaryAssetData::from_range("data.pak", 2..5, read)
            .unwrap()
            .holding_file(Box::new(CountedFile(released.clone())))
    };
    let store = std::sync::Mutex::new(crate::generic_assets::GenericAssetStore::default());
    let insert = |data| {
        let handle = crate::generic_assets::with_store_mut(&store, |store| {
            store.insert_loading(std::any::TypeId::of::<BinaryAssetData>())
        });
        crate::generic_assets::set_ready(&store, crate::Handle::from_key(handle), data);
        BinaryAsset::from_handle(crate::Handle::from_key(handle))
    };

    let released = Arc::new(AtomicUsize::new(0));
    let exact = insert(held_data(&released));
    assert_eq!(crate::generic_assets::take_binary(&store, exact)?, b"234");
    assert_eq!(released.load(Ordering::Relaxed), 1, "the slice was enough");

    let released = Arc::new(AtomicUsize::new(0));
    let whole = insert(held_data(&released));
    let read = crate::generic_assets::take_binary_range(&store, whole)?;
    assert!(read.is_whole_file());
    assert_eq!(read.bytes, FILE);
    assert_eq!(released.load(Ordering::Relaxed), 1);
    Ok(())
}
