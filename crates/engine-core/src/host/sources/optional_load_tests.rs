//! Optional loads (ADR 0061): a missing file asked for as one place of a
//! search is not a warning, while required loads, other failures, and a
//! required load reusing a quiet miss still are.

use super::*;
use crate::host::{serve_request, RuntimeBuilder, ServedSources};
use crate::{AssetNotFound, AssetSource, Assets, LoadChannels, LoadDeps, ResourceStatus};

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rge-optional-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("data")).unwrap();
        std::fs::write(path.join("data/fight.def"), b"[Files]").unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A mounted source whose reads fail for a reason other than a missing file.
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

struct Host {
    _dir: TempDir,
    content: DirectorySource,
    assets: Assets,
    channels: LoadChannels,
    _builder: RuntimeBuilder,
}

impl Host {
    fn new(name: &str) -> Result<Self> {
        let dir = TempDir::new(name);
        let content = DirectorySource::new(&dir.0, AssetPathCase::Exact);
        let mut builder = RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let channels = assets.load_channels().unwrap();
        assets.mount("broken", BrokenPack)?;
        Ok(Self {
            _dir: dir,
            content,
            assets,
            channels,
            _builder: builder,
        })
    }

    /// Answer every request, then settle the answers.
    fn pump(&mut self) {
        while let Ok(request) = self.channels.requests.try_recv() {
            let deps = LoadDeps::new(request.path.clone(), self.assets.dependency_requester());
            let completed = serve_request(&request, ServedSources::content(&self.content), deps);
            self.channels.completions.send(completed).unwrap();
        }
        self.assets.prepare().unwrap();
    }
}

#[test]
fn a_search_that_finds_a_later_place_logs_no_warning() -> Result<()> {
    let mut host = Host::new("search")?;
    let first = host.assets.load_optional_binary("data/skin/fight.def");
    host.pump();
    let error = host.assets.binary_error(first)?.expect("missing");
    assert!(error.is::<AssetNotFound>(), "the typed miss is kept");
    let second = host.assets.load_optional_binary("data/fight.def");
    host.pump();
    assert_eq!(host.assets.binary_status(second)?, ResourceStatus::Ready);
    assert_eq!(host.assets.take_warnings(), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_required_load_of_a_missing_file_warns() -> Result<()> {
    let mut host = Host::new("required")?;
    host.assets.load_binary("data/skin/fight.def");
    host.pump();
    let warnings = host.assets.take_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("data/skin/fight.def"), "{warnings:?}");
    Ok(())
}

#[test]
fn an_optional_load_that_fails_for_another_reason_warns() -> Result<()> {
    let mut host = Host::new("broken")?;
    let broken = host.assets.load_optional_binary("broken://fight.def");
    host.pump();
    assert!(!host
        .assets
        .binary_error(broken)?
        .unwrap()
        .is::<AssetNotFound>());
    assert_eq!(host.assets.take_warnings().len(), 1);
    Ok(())
}

#[test]
fn a_required_load_reusing_a_quiet_miss_reports_it_once() -> Result<()> {
    let mut host = Host::new("reuse")?;
    let optional = host.assets.load_optional_binary("data/skin/fight.def");
    host.pump();
    assert!(host.assets.take_warnings().is_empty());
    let required = host.assets.load_binary("data/skin/fight.def");
    assert_eq!(required, optional, "the same handle");
    let warnings = host.assets.take_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("data/skin/fight.def"), "{warnings:?}");
    host.assets.load_binary("data/skin/fight.def");
    host.assets.load_optional_binary("data/skin/fight.def");
    assert!(host.assets.take_warnings().is_empty(), "reported once");
    Ok(())
}

#[test]
fn a_required_load_joining_an_optional_one_in_flight_warns_when_it_fails() -> Result<()> {
    let mut host = Host::new("join")?;
    host.assets.load_optional_binary("data/skin/fight.def");
    host.assets.load_binary("data/skin/fight.def");
    host.pump();
    assert_eq!(host.assets.take_warnings().len(), 1);
    Ok(())
}

#[test]
fn an_optional_load_after_a_required_one_does_not_quiet_it() -> Result<()> {
    let mut host = Host::new("required-first")?;
    host.assets.load_binary("data/skin/fight.def");
    host.assets.load_optional_binary("data/skin/fight.def");
    host.pump();
    assert_eq!(host.assets.take_warnings().len(), 1);
    Ok(())
}

#[test]
fn optional_ranged_and_custom_loads_are_quiet_too() -> Result<()> {
    let mut host = Host::new("ranges")?;
    let range = host
        .assets
        .load_optional_binary_range("chars/one/one.sff", 0..512);
    let custom = host
        .assets
        .load_optional::<crate::BinaryAssetData>("chars/one/one.def");
    host.pump();
    assert!(host
        .assets
        .binary_error(range)?
        .unwrap()
        .is::<AssetNotFound>());
    assert!(host.assets.error(custom)?.unwrap().is::<AssetNotFound>());
    assert!(host.assets.take_warnings().is_empty());
    host.assets.load_binary_range("chars/one/one.sff", 0..512);
    assert_eq!(
        host.assets.take_warnings().len(),
        1,
        "a required range reuses it"
    );
    Ok(())
}

#[test]
fn a_required_load_after_unloading_a_quiet_miss_asks_again_and_warns() -> Result<()> {
    let mut host = Host::new("unloaded")?;
    let optional = host.assets.load_optional_binary("data/skin/fight.def");
    host.pump();
    host.assets.unload_binary(optional)?;
    host.assets.load_binary("data/skin/fight.def");
    assert!(host.assets.take_warnings().is_empty(), "nothing is reused");
    host.pump();
    assert_eq!(host.assets.take_warnings().len(), 1);
    Ok(())
}

/// A format whose every file fails to decode.
struct Unreadable;
impl crate::Asset for Unreadable {}

struct UnreadableLoader;

impl crate::Loader for UnreadableLoader {
    type Output = Unreadable;

    fn extensions(&self) -> &'static [&'static str] {
        &["def"]
    }

    fn load(&self, _: crate::StreamPayload, _: &LoadDeps) -> Result<Unreadable> {
        anyhow::bail!("the definition does not parse")
    }
}

#[test]
fn an_optional_load_that_does_not_decode_or_reads_past_the_end_warns() -> Result<()> {
    let mut host = Host::new("decode")?;
    host.assets.register_loader(UnreadableLoader)?;
    let unreadable = host.assets.load_optional::<Unreadable>("data/fight.def");
    host.pump();
    assert!(!host
        .assets
        .error(unreadable)?
        .unwrap()
        .is::<AssetNotFound>());
    assert_eq!(host.assets.take_warnings().len(), 1, "a decode failure");
    let past_end = host
        .assets
        .load_optional_binary_range("data/fight.def", 4096..4100);
    host.pump();
    let error = host.assets.binary_error(past_end)?.unwrap();
    assert!(error.is::<crate::AssetRangePastEnd>(), "{error:#}");
    assert_eq!(host.assets.take_warnings().len(), 1, "a range past the end");
    Ok(())
}
