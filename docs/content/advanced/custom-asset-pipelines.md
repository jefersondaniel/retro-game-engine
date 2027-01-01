+++
title = "Your Own File Formats"
weight = 30
+++

## Why Write A Loader

Games soon have files of their own: level layouts, dialogue scripts, enemy
stats, sprite sheet descriptions from TexturePacker or Aseprite. You can read
them yourself, by loading the bytes with `load_binary` and parsing them in
`frame`. A **loader** does it better:

- it can parse on a load thread. In a browser a large parse can slow a
  frame;
- it can request the files the format mentions, such as the picture a level
  uses, so they load in parallel;
- the game then loads your format like any other:
  `ctx.assets.load::<Level>("levels/castle.json")`.

## A Level Loader

A level file in JSON names its tileset picture and its music, and lists its
tiles and enemies:

```json
{
  "name": "Castle",
  "tileset": "tiles.png",
  "music": "castle.ogg",
  "tiles": [[1, 1, 1, 1], [0, 0, 2, 0]],
  "enemies": [{ "kind": "bat", "x": 120.0, "y": 40.0 }]
}
```

The loader turns it into a `Level` value. Three pieces:

```rust
use engine::prelude::*;
use serde::Deserialize;

/// The file as written, read with serde.
#[derive(Deserialize)]
struct LevelFile {
    name: String,
    tileset: String,
    music: String,
    tiles: Vec<Vec<u16>>,
    enemies: Vec<EnemySpawn>,
}

#[derive(Deserialize, Clone)]
pub struct EnemySpawn {
    pub kind: String,
    pub x: f32,
    pub y: f32,
}

/// What the game gets: the data, plus handles for the files it names.
pub struct Level {
    pub name: String,
    pub tileset: Image,
    pub music: Sound,
    pub tiles: Vec<Vec<u16>>,
    pub enemies: Vec<EnemySpawn>,
}

impl Asset for Level {}

/// Reads `.json` files as levels.
pub struct LevelLoader;

impl Loader for LevelLoader {
    type Output = Level;

    fn extensions(&self) -> &'static [&'static str] {
        &["json"]
    }

    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<Level> {
        let file: LevelFile = serde_json::from_reader(stream)?;
        Ok(Level {
            // Files named by the level load from beside it: a level at
            // "levels/castle.json" gets "levels/tiles.png".
            tileset: deps.load_image(AssetPath::relative(file.tileset))?,
            music: deps.load_audio(AssetPath::relative(file.music))?,
            name: file.name,
            tiles: file.tiles,
            enemies: file.enemies,
        })
    }
}
```

- **`StreamPayload`** is the file's contents as a reader (`std::io::Read`
  and `Seek`), so `serde_json::from_reader` reads it directly.
- **`deps`** asks for the files the level names. It returns handles at once,
  like `ctx.assets`; the files load in parallel, and the level can be ready
  before its picture is.
- **`AssetPath::relative`** finds the file beside the level file;
  `AssetPath::root` finds it from the game's content folder instead.
- **The loader gets the file and `LoadDeps`**, without a `FrameContext`.
  Request other assets through `LoadDeps` so their paths work on every
  host. The game builds sprites from the result.

## Register It And Load Levels

Register the loader in `Game::loaders`, then load levels by path:

```rust
impl Game for MyGame {
    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(LevelLoader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let level = ctx.assets.load::<Level>("game/levels/castle.json");
        Ok(Self { level, world: None })
    }

    // frame below
}
```

A loader is picked by the file's extension and the type you ask for, so a
game can have several `.json` loaders for different types.

## Build The Level When It Is Ready

Each frame, check the level; once it is ready, build the level's sprites
once:

```rust
fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    if self.world.is_none() {
        // Copy what you need out of the level, then let go of it.
        let ready = match ctx.assets.readiness(self.level)? {
            AssetReadiness::Loading => None,
            AssetReadiness::Failed(error) => anyhow::bail!("level failed to load: {error}"),
            AssetReadiness::Ready(level) => {
                Some((level.tileset, level.music, level.tiles.clone(), level.enemies.clone()))
            }
        };
        if let Some((tileset, music, tiles, enemies)) = ready {
            self.world = Some(World::build(ctx, tileset, &tiles, &enemies)?);
            ctx.audio.play(music, PlayParams::default().looped())?;
        }
    }
    Ok(())
}
```

The tileset picture may still be loading when the level is ready; that is
fine, its sprites appear when it arrives.

The `Level` value lives in the engine's store until you call
`ctx.assets.unload(self.level)`. That frees the parsed data only: the
tileset image, the music, and the sprites built from them are freed
separately ([Freeing resources](@/concepts/resource-lifetime.md)).

## In The Browser

On desktop and phones loaders run on background threads. In a browser a
custom loader runs on the main thread between frames. The queue can wait
between files, but one call to your loader can still hold up a frame.
For very heavy parsing,
load the bytes with `load_binary` and parse them in a
[background job](@/concepts/background-work.md) instead.

The [Custom Loader Sprite Sheet example](@/examples/custom-loader-sprite-sheet.md) is a
complete loader for sprite sheet XML. [Data-driven games](@/advanced/content-driven-games.md)
builds a whole game around loaders like this one.
