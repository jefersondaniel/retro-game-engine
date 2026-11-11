//! Missing files fail with `AssetNotFound` (ADR 0047); other failures, and
//! a loader's missing dependency, stay `AssetLoadFailed`. Also that
//! `take_binary` hands over the loaded buffer itself.

use super::*;
use crate::host::{serve_request, RuntimeBuilder, ServedSources};
use crate::{
    AssetLoadFailed, AssetNotFound, AssetSource, Assets, BinaryAssetData, CompletedLoad, LoadDeps,
    LoadedAsset, ResourceStatus,
};

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("rge-not-found-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("stages")).unwrap();
        std::fs::write(path.join("stages/castle.def"), b"[Info]").unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn not_found_path(error: &anyhow::Error) -> Option<&str> {
    error
        .downcast_ref::<AssetNotFound>()
        .map(|missing| missing.path.as_str())
}

#[test]
fn directory_sources_report_missing_files_and_directories() {
    let dir = TempDir::new("directory");
    for case in [AssetPathCase::Exact, AssetPathCase::Insensitive] {
        let source = DirectorySource::new(&dir.0, case);
        let error = source.read("stages/forest.def").unwrap_err();
        assert_eq!(
            not_found_path(&error),
            Some("stages/forest.def"),
            "{case:?}"
        );
        let error = source.read_range("none/forest.def", 0..4).unwrap_err();
        assert_eq!(not_found_path(&error), Some("none/forest.def"), "{case:?}");
        let error = source.list("music").unwrap_err();
        assert_eq!(not_found_path(&error), Some("music"), "{case:?}");
        // A file where the path expects a directory.
        let error = source.read("stages/castle.def/inner.def").unwrap_err();
        assert!(error.is::<AssetNotFound>(), "{case:?}: {error:#}");
    }
    let index = AssetIndex::parse("6 stages/castle.def\n").unwrap();
    let error = index.list("music", AssetPathCase::Exact).unwrap_err();
    assert_eq!(not_found_path(&error), Some("music"));
}

#[cfg(unix)]
#[test]
fn unreadable_files_are_failures_not_missing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new("denied");
    let file = dir.0.join("stages/castle.def");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&file).is_ok() {
        return; // running as root reads it anyway
    }
    let source = DirectorySource::new(&dir.0, AssetPathCase::Exact);
    let error = source.read("stages/castle.def").unwrap_err();
    assert!(!error.is::<AssetNotFound>(), "{error:#}");
}

/// A mounted source that reports a missing file with added context.
struct EmptyPack;

impl AssetSource for EmptyPack {
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        Err(anyhow::Error::from(AssetNotFound::new(path)).context("the pack has no such entry"))
    }

    fn probe(&self, _: &str) -> Result<Option<AssetEntry>> {
        Ok(None)
    }

    fn list(&self, _: &str) -> Result<Vec<AssetEntry>> {
        Ok(Vec::new())
    }
}

/// A mounted source whose reads fail for another reason.
struct BrokenPack;

impl AssetSource for BrokenPack {
    fn read(&self, _: &str) -> Result<Vec<u8>> {
        anyhow::bail!("the pack is corrupt")
    }

    fn probe(&self, _: &str) -> Result<Option<AssetEntry>> {
        Ok(None)
    }

    fn list(&self, _: &str) -> Result<Vec<AssetEntry>> {
        Ok(Vec::new())
    }
}

fn pump(assets: &mut Assets, channels: &crate::LoadChannels, content: &DirectorySource) {
    while let Ok(request) = channels.requests.try_recv() {
        let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
        // No `user://` on this host.
        let completed = serve_request(&request, ServedSources::content(content), deps);
        channels.completions.send(completed).unwrap();
    }
    assets.prepare().unwrap();
}

#[test]
fn missing_files_fail_loads_with_the_path_the_game_wrote() -> Result<()> {
    let dir = TempDir::new("loads");
    let content = DirectorySource::new(&dir.0, AssetPathCase::Exact);
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let channels = assets.load_channels().unwrap();
    assets.mount("empty", EmptyPack)?;
    assets.mount("broken", BrokenPack)?;
    let missing = assets.load_binary("stages/forest.def");
    let user = assets.load_binary("user://saves/slot1.sav");
    let mounted = assets.load_binary("empty://intro.txt");
    let broken = assets.load_binary("broken://intro.txt");
    let found = assets.load_binary("stages/castle.def");
    pump(&mut assets, &channels, &content);

    let error = |binary| assets.binary_error(binary).unwrap().expect("failed");
    assert_eq!(not_found_path(&error(missing)), Some("stages/forest.def"));
    assert_eq!(not_found_path(&error(user)), Some("user://saves/slot1.sav"));
    assert_eq!(not_found_path(&error(mounted)), Some("empty://intro.txt"));
    assert!(error(broken).is::<AssetLoadFailed>());
    assert_eq!(assets.binary_status(found)?, ResourceStatus::Ready);
    Ok(())
}

#[test]
fn a_missing_dependency_fails_the_asset_that_needed_it() -> Result<()> {
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let channels = assets.load_channels().unwrap();
    let stage = assets.load_binary("stages/castle.def");
    let request = channels.requests.try_recv()?;
    // The loader read the stage, but its sprite file is missing.
    let dependency = AssetNotFound::new("stages/castle.sff").into();
    channels
        .completions
        .send(CompletedLoad::failed_error(&request, dependency))?;
    assets.prepare()?;
    let error = assets.binary_error(stage)?.expect("failed");
    let failed = error
        .downcast_ref::<AssetLoadFailed>()
        .expect("the stage itself exists");
    assert_eq!(failed.path, "stages/castle.def");
    Ok(())
}

#[test]
fn take_binary_hands_over_the_loaded_buffer() -> Result<()> {
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let channels = assets.load_channels().unwrap();
    let binary = assets.load_binary("music/theme.ogg");
    let request = channels.requests.try_recv()?;
    let bytes = vec![7u8; 4096];
    let buffer = bytes.as_ptr();
    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Binary(BinaryAssetData::new(bytes))),
    })?;
    assets.prepare()?;
    let taken = assets.take_binary(binary)?;
    assert_eq!(taken.as_ptr(), buffer, "no copy");
    assert_eq!(taken.len(), 4096);
    Ok(())
}
