+++
title = "Your Own File Formats"
description = "Register a level loader, request a map beside the level and check both handles before using the bytes."
weight = 30
+++

## Why Write A Loader

Use `load_binary` if you only need bytes. Write a
[loader](@/reference/loader.md) when you want to ask for a Rust value
by path. Here a level contains the name of a second file, its **dependency**.
The loader reads the name and requests the map. The game keeps the map
bytes once both requests succeed.

Start with the passing test from [Mount an archive](@/advanced/archive-source.md).
Append the three blocks below to `src/lib.rs`. Keep the import at the top.
You need no extra files or dependencies.

## A Level Loader

The level is just the text `map.bin` without a trailing line break.
Our format allows two names so we can also try a valid name that's
missing from the pack. Check the name before making any request.
This keeps a file supplied by a player from choosing a different source.

<!-- BEGIN COMPILED: pack-loader -->

```rust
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
```
<!-- END COMPILED: pack-loader -->

`StreamPayload` lets you read and seek. Here `read_to_string` reads
the entire entry and fails on invalid UTF-8. Use this for short names.
For untrusted packs, limit the size of the pack and its entries before
allocating space for them.

[LoadDeps](@/reference/load-deps.md) knows which file you're reading.
`AssetPath::relative` starts beside that file. The same code can read
loose files or entries in a mounted pack.

| Level requested | Name inside | Map requested |
| --- | --- | --- |
| `hill://start.level` | `map.bin` | `hill://map.bin` |
| `levels/start.level` | `map.bin` | `levels/map.bin` |

Use `AssetPath::root` with an unprefixed path for a shared file at the
game's content root. An explicit source prefix selects that source.
See [asset paths](@/concepts/asset-paths.md) for the path rules.

## Register It And Load Levels

The engine calls `Game::loaders` before `Game::new`. It matches the
extension without the dot and the requested output type together.
If you get [MissingLoader](@/reference/missing-loader.md), check all
three places, the registration, the extension and the type in `load`.

<!-- BEGIN COMPILED: pack-game -->

```rust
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
```
<!-- END COMPILED: pack-game -->

This example stops at loading data and draws nothing. The last block
lets you check the requests without opening a window.

## Build The Level When It Is Ready

Follow the two handles separately. The level becomes ready as soon as
its loader succeeds and the engine applies that result. The loader
only needed a handle to the map. The map may still be loading.

| First line in the pack | Level result | Map result |
| --- | --- | --- |
| `map.bin` | Ready | The game takes `ABCD` |
| `bonus.bin` | Ready | The source reports `AssetNotFound` |
| `bad` | Loader rejects the name | No request |

A missing line break fails even earlier. `Pack::open` rejects the pack
before either request starts.

The example returns errors to the host. For a pack selection menu,
show the error, release any handles you own including failed ones,
remove the mount and let the player choose again. Unloading the level
leaves the map handle alone. Save it before unloading the level.

On success, build your world from `self.tiles` after taking the bytes.
A second take would fail. Clearing `self.level` keeps later frames
from repeating that work. If several levels share a map, give one
owner responsibility for taking and sharing its bytes.
See [Freeing resources](@/concepts/resource-lifetime.md).

## Test one request at a time

Append this test. It plays the part of the host so you can pause
between the two reads. Keep the host helpers inside the test. In a
running game the engine already handles this queue.

Each call to `answer` checks which path the game requested, serves it
and applies the result. The ordinary content folder has a map too,
with different bytes. That way even a successful read from the wrong
place would fail the test.

<!-- BEGIN COMPILED: pack-queue -->

```rust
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
```
<!-- END COMPILED: pack-queue -->

Run `cargo test --lib`. Expect both `check_pack` and `load_from_mount`
to pass. The second test tries all three names in the table. It also
removes the mount **after** the loader requests the map but **before**
the map read finishes. The queued read keeps its source and the cached
level still has the same handle. After unloading, a fresh level request
fails because the mount is gone.

Try changing `AssetPath::relative` to `AssetPath::root` in the loader.
The path check should catch a request for `map.bin` instead of
`hill://map.bin`. Restore `relative` and run the tests again.

## In The Browser

A custom loader can run on a load thread on desktop. In a browser
it runs on the main thread. The queue can wait between files, but
one long parse can hold up a frame. For expensive parsing consider
loading bytes first and sending them to a
[background job](@/concepts/background-work.md).

The [sprite sheet example](@/examples/custom-loader-sprite-sheet.md)
shows a complete game with an image dependency.
[Data-driven games](@/advanced/content-driven-games.md) expands the
level description to include enemies and scenery.
