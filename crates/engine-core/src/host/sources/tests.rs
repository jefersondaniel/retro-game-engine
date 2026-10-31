//! Asset index and directory source behavior, and the request path from
//! `Assets` through `serve_request` for probes, listings, ranges, and
//! mounted sources.

use std::collections::HashMap;
use std::io::Read;
use std::ops::Range;

use super::*;
use crate::host::{serve_request, RuntimeBuilder};
use crate::{
    AssetEntryKind, AssetListing, AssetProbe, AssetSource, Assets, LoadDeps, ResourceStatus,
};

const INDEX: &str = "# generated\n\
    12 chars/KFM/kfm.def\n\
    300 chars/KFM/kfm.sff\n\
    5 data/system.def\n\
    \n\
    7 readme.txt\n";

#[test]
fn index_resolves_exact_and_folded_paths() -> Result<()> {
    let index = AssetIndex::parse(INDEX)?;
    assert_eq!(index.len(), 4);
    let exact = AssetPathCase::Exact;
    let insensitive = AssetPathCase::Insensitive;
    assert_eq!(
        index.resolve("chars/KFM/kfm.def", exact)?,
        Some("chars/KFM/kfm.def")
    );
    assert_eq!(index.resolve("chars/kfm/KFM.DEF", exact)?, None);
    assert_eq!(
        index.resolve("chars/kfm/KFM.DEF", insensitive)?,
        Some("chars/KFM/kfm.def")
    );

    let probe = index.probe("chars/kfm", insensitive)?.expect("directory");
    assert_eq!(probe, AssetEntry::directory("KFM"));
    assert_eq!(index.probe("chars/kfm", exact)?, None);
    assert_eq!(
        index.probe("readme.txt", exact)?,
        Some(AssetEntry::file("readme.txt", 7))
    );

    let root = index.list("", exact)?;
    let names: Vec<_> = root.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["chars", "data", "readme.txt"]);
    assert_eq!(index.list("CHARS/kfm", insensitive)?.len(), 2);
    assert!(index.list("missing", exact).is_err());
    Ok(())
}

#[test]
fn index_reports_case_ambiguity_and_bad_lines() {
    let index = AssetIndex::parse("1 a/Hero.png\n1 a/HERO.png\n").unwrap();
    assert!(index
        .resolve("a/hero.png", AssetPathCase::Insensitive)
        .is_err());
    assert_eq!(
        index
            .resolve("a/HERO.png", AssetPathCase::Insensitive)
            .unwrap(),
        Some("a/HERO.png"),
        "an exact match wins"
    );
    assert!(AssetIndex::parse("nosize\n").is_err());
    assert!(AssetIndex::parse("x a.png\n").is_err());
    assert!(AssetIndex::parse("1 /abs.png\n").is_err());
}

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rge-sources-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("Chars/KFM")).unwrap();
        std::fs::write(path.join("Chars/KFM/KFM.def"), b"[Info]").unwrap();
        std::fs::write(path.join("Chars/KFM/kfm.sff"), b"0123456789").unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn directory_source_folds_case_when_asked() -> Result<()> {
    let dir = TempDir::new("case");
    let exact = DirectorySource::new(&dir.0, AssetPathCase::Exact);
    let insensitive = DirectorySource::new(&dir.0, AssetPathCase::Insensitive);
    assert_eq!(insensitive.read("chars/kfm/kfm.DEF")?, b"[Info]");
    assert!(insensitive.probe("chars/kfm/missing.def")?.is_none());
    // Exact lookups only fold on case-insensitive filesystems.
    if !dir.0.join("chars").exists() {
        assert!(exact.read("chars/kfm/kfm.def").is_err());
        assert!(exact.probe("chars")?.is_none());
    }
    assert_eq!(insensitive.read_range("CHARS/kfm/KFM.SFF", 2..5)?, b"234");
    assert_eq!(insensitive.read_range("Chars/KFM/kfm.sff", 8..99)?, b"89");
    assert!(insensitive.read_range("Chars/KFM/kfm.sff", 11..12).is_err());

    let probe = insensitive.probe("chars/kfm")?.expect("directory");
    assert_eq!(probe.kind, AssetEntryKind::Directory);
    assert_eq!(probe.name, "KFM");
    let listing = AssetListing::new(exact.list("Chars/KFM")?);
    let names: Vec<_> = listing.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["KFM.def", "kfm.sff"]);
    assert_eq!(listing.entries()[1].size, 10);
    Ok(())
}

#[test]
fn directory_source_reports_ambiguous_names() -> Result<()> {
    let dir = TempDir::new("ambiguous");
    std::fs::write(dir.0.join("Chars/KFM/kfm.DEF"), b"other")?;
    if std::fs::read(dir.0.join("Chars/KFM/KFM.def"))? != b"[Info]" {
        return Ok(()); // a case-insensitive filesystem merged the names
    }
    let source = DirectorySource::new(&dir.0, AssetPathCase::Insensitive);
    assert!(source.read("chars/kfm/kfm.def").is_err());
    assert_eq!(
        source.read("chars/kfm/KFM.def")?,
        b"[Info]",
        "exact match wins"
    );
    Ok(())
}

/// An in-memory archive standing in for a game's own pack format.
struct MemoryPack(HashMap<&'static str, Vec<u8>>);

impl AssetSource for MemoryPack {
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("{path:?} is not in the pack"))
    }

    fn probe(&self, path: &str) -> Result<Option<AssetEntry>> {
        Ok(self
            .0
            .get(path)
            .map(|bytes| AssetEntry::file(path, bytes.len() as u64)))
    }

    fn list(&self, _: &str) -> Result<Vec<AssetEntry>> {
        Ok(self
            .0
            .iter()
            .map(|(name, bytes)| AssetEntry::file(*name, bytes.len() as u64))
            .collect())
    }
}

/// Serve every queued request synchronously, as the native workers do.
fn pump(assets: &mut Assets, channels: &crate::LoadChannels, content: &DirectorySource) {
    while let Ok(request) = channels.requests.try_recv() {
        let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
        let completed = serve_request(&request, content, None, deps);
        channels.completions.send(completed).unwrap();
    }
    assets.prepare().unwrap();
}

#[test]
fn assets_route_queries_ranges_and_mounts() -> Result<()> {
    let dir = TempDir::new("assets");
    let content = DirectorySource::new(&dir.0, AssetPathCase::Insensitive);
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    assets.set_path_case(AssetPathCase::Insensitive);
    let channels = assets.load_channels().unwrap();

    let probe = assets.probe("chars/kfm/kfm.def");
    let missing = assets.probe("chars/kfm/../none.def");
    let listing = assets.list("Chars/KFM/");
    let range = assets.load_binary_range("Chars/KFM/kfm.sff", 0..4);
    let same_range = assets.load_binary_range("chars/kfm/KFM.sff", 0..4);
    assert_eq!(range, same_range, "folded paths share a handle");
    assert_ne!(assets.probe("chars/kfm/kfm.def"), probe, "probes are fresh");

    let pack = MemoryPack(HashMap::from([("intro.txt", b"hello".to_vec())]));
    assets.mount("pack", pack)?;
    let packed = assets.load_binary("pack://intro.txt");
    let unmounted = assets.load_binary("other://intro.txt");
    assert!(assets.mount("user", MemoryPack(HashMap::new())).is_err());
    assert!(assets.mount("Pack", MemoryPack(HashMap::new())).is_err());

    pump(&mut assets, &channels, &content);
    let read = |assets: &Assets, handle: Handle<AssetProbe>| {
        assets.get(handle).unwrap().map(|probe| probe.size())
    };
    assert_eq!(read(&assets, probe), Some(Some(6)));
    assert_eq!(read(&assets, missing), Some(None));
    assert_eq!(assets.get(listing)?.map(|l| l.entries().len()), Some(2));
    let mut bytes = String::new();
    assets.take_binary(range)?.read_to_string(&mut bytes)?;
    assert_eq!(bytes, "0123");
    bytes.clear();
    assets.take_binary(packed)?.read_to_string(&mut bytes)?;
    assert_eq!(bytes, "hello");
    assert_eq!(assets.binary_status(unmounted)?, ResourceStatus::Failed);
    Ok(())
}

#[test]
fn reads_past_the_end_shorten_and_late_starts_fail() -> Result<()> {
    let dir = TempDir::new("range");
    let content = DirectorySource::new(&dir.0, AssetPathCase::Exact);
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let channels = assets.load_channels().unwrap();
    let tail = assets.load_binary_range("Chars/KFM/kfm.sff", 7..100);
    let late: crate::BinaryAsset = assets.load_binary_range("Chars/KFM/kfm.sff", 50..60);
    pump(&mut assets, &channels, &content);
    let mut bytes = Vec::new();
    assets.take_binary(tail)?.read_to_end(&mut bytes)?;
    assert_eq!(bytes, b"789");
    assert_eq!(assets.binary_status(late)?, ResourceStatus::Failed);
    let _: Range<u64> = 0..1;
    Ok(())
}

use crate::Handle;
