//! A two-file archive and level loader. Tests drive the queue without host I/O.

// ANCHOR: tiny-pack
use engine::prelude::*;

pub struct Pack {
    bytes: Vec<u8>,
    split: usize,
}

impl Pack {
    pub fn open(bytes: Vec<u8>) -> engine::Result<Self> {
        let Some(split) = bytes.iter().position(|&b| b == b'\n') else {
            anyhow::bail!("Missing line break after the map name");
        };
        Ok(Self { bytes, split })
    }

    fn file(&self, path: &str) -> engine::Result<&[u8]> {
        match path {
            "start.level" => Ok(&self.bytes[..self.split]),
            "map.bin" => Ok(&self.bytes[self.split + 1..]),
            _ => Err(AssetNotFound::new(path).into()),
        }
    }
}

impl AssetSource for Pack {
    fn read(&self, path: &str) -> engine::Result<Vec<u8>> {
        Ok(self.file(path)?.to_vec())
    }

    fn read_range(&self, path: &str, range: std::ops::Range<u64>) -> engine::Result<BinaryRange> {
        BinaryRange::from_slice(path, self.file(path)?, range)
    }

    fn probe(&self, path: &str) -> engine::Result<Option<AssetEntry>> {
        if path.is_empty() {
            return Ok(Some(AssetEntry::directory("")));
        }
        Ok(self
            .file(path)
            .ok()
            .map(|data| AssetEntry::file(path, data.len() as u64)))
    }

    fn list(&self, dir: &str) -> engine::Result<Vec<AssetEntry>> {
        if !dir.is_empty() {
            return Err(AssetNotFound::new(dir).into());
        }
        ["map.bin", "start.level"]
            .into_iter()
            .map(|name| Ok(AssetEntry::file(name, self.file(name)?.len() as u64)))
            .collect()
    }
}
// ANCHOR_END: tiny-pack

// ANCHOR: pack-test
#[test]
fn check_pack() -> engine::Result<()> {
    let pack = Pack::open(b"map.bin\nABCD".to_vec())?;
    assert_eq!(pack.list("")?.len(), 2);
    assert_eq!(pack.read("start.level")?, b"map.bin");
    assert_eq!(pack.probe("map.bin")?.unwrap().size, 4);
    assert!(pack.probe("lost.bin")?.is_none());
    assert!(pack.read("lost.bin").unwrap_err().is::<AssetNotFound>());
    assert!(pack.list("lost").unwrap_err().is::<AssetNotFound>());
    let tail = pack.read_range("map.bin", 2..8)?;
    assert_eq!((tail.start, tail.file_length), (2, Some(4)));
    assert_eq!(tail.bytes, b"CD");
    assert!(pack.read_range("map.bin", 4..6)?.bytes.is_empty());
    assert!(pack
        .read_range("map.bin", 5..6)
        .unwrap_err()
        .is::<AssetRangePastEnd>());
    Ok(())
}
// ANCHOR_END: pack-test

// ANCHOR: pack-loader
pub struct Level {
    pub map: BinaryAsset,
}
impl Asset for Level {}

pub struct LevelLoader;

impl Loader for LevelLoader {
    type Output = Level;

    fn extensions(&self) -> &'static [&'static str] {
        &["level"]
    }

    fn load(&self, mut stream: StreamPayload, deps: &LoadDeps) -> engine::Result<Level> {
        use std::io::Read;
        let mut name = String::new();
        stream.read_to_string(&mut name)?;
        anyhow::ensure!(
            matches!(name.as_str(), "map.bin" | "bonus.bin"),
            "Unknown map name"
        );
        let map = deps.load_binary(AssetPath::relative(name))?;
        Ok(Level { map })
    }
}
// ANCHOR_END: pack-loader

// ANCHOR: pack-game
pub struct Course {
    level: Option<Handle<Level>>,
    tiles: Vec<u8>,
}

impl Game for Course {
    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(LevelLoader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        let pack = Pack::open(b"map.bin\nABCD".to_vec())?;
        ctx.assets.mount("hill", pack)?;
        Ok(Self {
            level: Some(ctx.assets.load::<Level>("hill://start.level")),
            tiles: Vec::new(),
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let Some(level) = self.level else {
            return Ok(());
        };
        let map = match ctx.assets.readiness(level)? {
            AssetReadiness::Loading => return Ok(()),
            AssetReadiness::Failed(error) => anyhow::bail!("Cannot read level: {error}"),
            AssetReadiness::Ready(data) => data.map,
        };
        match ctx.assets.binary_status(map)? {
            ResourceStatus::Loading | ResourceStatus::Installing => return Ok(()),
            ResourceStatus::Failed => {
                anyhow::bail!("Cannot read map: {:?}", ctx.assets.binary_error(map)?)
            }
            ResourceStatus::Stale => anyhow::bail!("Map was unloaded"),
            ResourceStatus::Ready => self.tiles = ctx.assets.take_binary(map)?,
        }
        ctx.assets.unload(level)?;
        ctx.assets.unload_binary(map)?;
        ctx.assets.unmount("hill");
        self.level = None;
        Ok(())
    }
}
// ANCHOR_END: pack-game

// ANCHOR: pack-queue
#[test]
fn load_from_mount() -> engine::Result<()> {
    use engine::host::{serve_request, RuntimeBuilder, ServedSources};
    for name in ["map.bin", "bonus.bin", "bad"] {
        let mut assets = RuntimeBuilder::new()?.take_assets()?;
        for loader in Course::loaders() {
            assets.register_boxed(loader)?;
        }
        let queue = assets.load_channels().unwrap();
        let content = Pack::open(b"map.bin\nwrong root".to_vec())?;
        let answer = |assets: &mut Assets, path: &str| -> engine::Result<()> {
            let request = queue.requests.try_recv()?;
            assert_eq!(request.path, path);
            let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
            let result = serve_request(&request, ServedSources::content(&content), deps);
            queue.completions.send(result).unwrap();
            assets.prepare()
        };
        assets.mount("hill", Pack::open(format!("{name}\nABCD").into_bytes())?)?;
        let level = assets.load::<Level>("hill://start.level");
        answer(&mut assets, "hill://start.level")?;
        if name == "bad" {
            assert!(matches!(
                assets.readiness(level)?,
                AssetReadiness::Failed(_)
            ));
            assert!(queue.requests.try_recv().is_err());
            continue;
        }
        let AssetReadiness::Ready(data) = assets.readiness(level)? else {
            anyhow::bail!("Expected a ready level")
        };
        let map = data.map;
        assert_eq!(assets.binary_status(map)?, ResourceStatus::Loading);
        // The loader has already queued the map against this mount.
        assert!(assets.unmount("hill"));
        answer(&mut assets, &format!("hill://{name}"))?;
        if name == "bonus.bin" {
            assert!(assets.binary_error(map)?.unwrap().is::<AssetNotFound>());
        } else {
            assert_eq!(assets.take_binary(map)?, b"ABCD");
        }
        assert_eq!(assets.load::<Level>("hill://start.level"), level);
        assets.unload(level)?;
        assets.unload_binary(map)?;
        let fresh = assets.load::<Level>("hill://start.level");
        assert!(matches!(
            assets.readiness(fresh)?,
            AssetReadiness::Failed(_)
        ));
    }
    Ok(())
}
// ANCHOR_END: pack-queue
