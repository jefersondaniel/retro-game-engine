//! Asset index and directory source behavior, and the request path from
//! `Assets` through `serve_request` for probes, listings, ranges, and
//! mounted sources.

use std::collections::HashMap;
use std::ops::Range;

use super::*;
use crate::host::{serve_request, RuntimeBuilder, ServedSources};
use crate::{
    AssetEntryKind, AssetListing, AssetProbe, AssetSource, Assets, LoadDeps, ResourceStatus,
};

const INDEX: &str = "# generated\n\
    12 mods/CASTLE/castle.json\n\
    300 mods/CASTLE/castle.pak\n\
    5 data/system.json\n\
    \n\
    7 readme.txt\n";

#[test]
fn index_resolves_exact_and_folded_paths() -> Result<()> {
    let index = AssetIndex::parse(INDEX)?;
    assert_eq!(index.len(), 4);
    let exact = AssetPathCase::Exact;
    let insensitive = AssetPathCase::Insensitive;
    assert_eq!(
        index.resolve("mods/CASTLE/castle.json", exact)?,
        Some("mods/CASTLE/castle.json")
    );
    assert_eq!(index.resolve("mods/castle/CASTLE.JSON", exact)?, None);
    assert_eq!(
        index.resolve("mods/castle/CASTLE.JSON", insensitive)?,
        Some("mods/CASTLE/castle.json")
    );

    let probe = index.probe("mods/castle", insensitive)?.expect("directory");
    assert_eq!(probe, AssetEntry::directory("CASTLE"));
    assert_eq!(index.probe("mods/castle", exact)?, None);
    assert_eq!(
        index.probe("readme.txt", exact)?,
        Some(AssetEntry::file("readme.txt", 7))
    );

    let root = index.list("", exact)?;
    let names: Vec<_> = root.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["data", "mods", "readme.txt"]);
    assert_eq!(index.list("MODS/castle", insensitive)?.len(), 2);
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
        std::fs::create_dir_all(path.join("Mods/CASTLE")).unwrap();
        std::fs::write(path.join("Mods/CASTLE/CASTLE.json"), b"[Info]").unwrap();
        std::fs::write(path.join("Mods/CASTLE/castle.pak"), b"0123456789").unwrap();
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
    assert_eq!(insensitive.read("mods/castle/castle.JSON")?, b"[Info]");
    assert!(insensitive.probe("mods/castle/missing.json")?.is_none());
    // Exact lookups only fold on case-insensitive filesystems.
    if !dir.0.join("mods").exists() {
        assert!(exact.read("mods/castle/castle.json").is_err());
        assert!(exact.probe("mods")?.is_none());
    }
    assert_eq!(
        insensitive
            .read_range("MODS/castle/CASTLE.PAK", 2..5)?
            .bytes,
        b"234"
    );
    assert_eq!(
        insensitive
            .read_range("Mods/CASTLE/castle.pak", 8..99)?
            .bytes,
        b"89"
    );
    assert!(insensitive
        .read_range("Mods/CASTLE/castle.pak", 11..12)
        .is_err());

    let probe = insensitive.probe("mods/castle")?.expect("directory");
    assert_eq!(probe.kind, AssetEntryKind::Directory);
    assert_eq!(probe.name, "CASTLE");
    let listing = AssetListing::new(exact.list("Mods/CASTLE")?);
    let names: Vec<_> = listing.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["CASTLE.json", "castle.pak"]);
    assert_eq!(listing.entries()[1].size, 10);
    Ok(())
}

// Asks for the name directly, so a filesystem that folds case isn't needed to
// run it: `directory_source_folds_case_when_asked` only reaches this path on
// Windows and macOS.
#[test]
fn stored_name_is_the_spelling_in_the_directory() -> Result<()> {
    let dir = TempDir::new("stored-name");
    let name = |path: &str| directory::stored_name(&dir.0.join(path));
    assert_eq!(name("Mods/castle"), "CASTLE");
    assert_eq!(name("Mods/CASTLE/castle.JSON"), "CASTLE.json");
    assert_eq!(name("Mods/missing"), "missing");

    std::fs::write(dir.0.join("Mods/CASTLE/castle.JSON"), b"other")?;
    if std::fs::read(dir.0.join("Mods/CASTLE/CASTLE.json"))? == b"[Info]" {
        // A case-sensitive filesystem kept both, so the exact name wins.
        assert_eq!(name("Mods/CASTLE/castle.JSON"), "castle.JSON");
        assert_eq!(name("Mods/CASTLE/CASTLE.json"), "CASTLE.json");
    }
    Ok(())
}

#[test]
fn directory_source_reports_ambiguous_names() -> Result<()> {
    let dir = TempDir::new("ambiguous");
    std::fs::write(dir.0.join("Mods/CASTLE/castle.JSON"), b"other")?;
    if std::fs::read(dir.0.join("Mods/CASTLE/CASTLE.json"))? != b"[Info]" {
        return Ok(()); // a case-insensitive filesystem merged the names
    }
    let source = DirectorySource::new(&dir.0, AssetPathCase::Insensitive);
    assert!(source.read("mods/castle/castle.json").is_err());
    assert_eq!(
        source.read("mods/castle/CASTLE.json")?,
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
        let completed = serve_request(&request, ServedSources::content(content), deps);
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

    let probe = assets.probe("mods/castle/castle.json");
    let missing = assets.probe("mods/castle/../none.json");
    let listing = assets.list("Mods/CASTLE/");
    let range = assets.load_binary_range("Mods/CASTLE/castle.pak", 0..4);
    let same_range = assets.load_binary_range("mods/castle/CASTLE.pak", 0..4);
    assert_eq!(range, same_range, "folded paths share a handle");
    assert_ne!(
        assets.probe("mods/castle/castle.json"),
        probe,
        "probes are fresh"
    );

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
    assert_eq!(assets.take_binary(range)?, b"0123");
    assert_eq!(assets.take_binary(packed)?, b"hello");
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
    let tail = assets.load_binary_range("Mods/CASTLE/castle.pak", 7..100);
    let late: crate::BinaryAsset = assets.load_binary_range("Mods/CASTLE/castle.pak", 50..60);
    pump(&mut assets, &channels, &content);
    assert_eq!(assets.take_binary(tail)?, b"789");
    assert_eq!(assets.binary_status(late)?, ResourceStatus::Failed);
    let _: Range<u64> = 0..1;
    Ok(())
}

use crate::Handle;
