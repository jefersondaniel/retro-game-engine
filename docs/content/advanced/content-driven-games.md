+++
title = "Data-Driven Games"
weight = 20
+++

## Describe The Game In Files

As a game grows, writing every level, enemy, and animation in Rust gets
slow: each change needs a rebuild, and only programmers can make them. A
**data-driven** game describes its content in files instead (levels as
JSON, enemy stats in a table, animations as lists of frames) and the Rust
code becomes the rules that bring those files to life. Designers and
players can then add content without touching code, and a game can even let
players install new levels.

This page builds on [Your own file formats](@/advanced/custom-asset-pipelines.md),
where a level names one map. A larger level could describe several
resources and the places to use them in a single JSON file:

```json
{
  "name": "Castle",
  "tileset": "tiles.png",
  "music": "castle.ogg",
  "tiles": [[1, 1, 1, 1], [0, 0, 2, 0]],
  "enemies": [{ "kind": "bat", "x": 120.0, "y": 40.0 }]
}
```

## Enemies And Animations As Data

The level only says "a bat at (120, 40)". What a bat is lives in another
file the game loads once:

```json
{
  "bat": {
    "speed": 60.0,
    "health": 2,
    "sheet": "enemies.png",
    "animations": {
      "fly": { "frames": [[0, 0, 32, 32], [32, 0, 32, 32]], "seconds_per_frame": 0.1, "looping": true },
      "hit": { "frames": [[64, 0, 32, 32]], "seconds_per_frame": 0.3, "looping": false }
    }
  }
}
```

The Rust side has one `Enemy` type that reads its numbers from that table,
instead of one Rust type per enemy. Put the next two Rust blocks in
the same module so they share the map import. Enable the `derive` feature
of `serde` in your game's dependencies.

<!-- BEGIN COMPILED: data-0 -->

```rust
use std::collections::HashMap;

#[derive(serde::Deserialize)]
struct EnemyKind {
    speed: f32,
    health: u32,
    sheet: String,
    animations: HashMap<String, Animation>,
}

#[derive(serde::Deserialize)]
struct Animation {
    frames: Vec<[u32; 4]>, // x, y, width, height in the sheet
    seconds_per_frame: f32,
    looping: bool,
}
```
<!-- END COMPILED: data-0 -->

At load time, turn each animation's rectangles into sprite regions once
(`ctx.renderer.sprite_regions(&sheet, rects)`) and keep them with the
animation. Playing an animation is then the timer from
[Sprites and sprite sheets](@/concepts/atlases-sprites.md#animation), reading
`seconds_per_frame` and `looping` from the data. Collision boxes and attack
timings can be added to each frame the same way.

## Sounds By Name

Data files refer to sounds by name ("hit", "coin"), so the game keeps a
small map from names to loaded sounds. Add this below the types above.

<!-- BEGIN COMPILED: data-1 -->

```rust
use engine::prelude::*;

struct SoundBank {
    sounds: HashMap<String, Sound>,
}

impl SoundBank {
    fn load(ctx: &mut FrameContext<'_>, names: &[&str]) -> Self {
        let sounds = names
            .iter()
            .map(|name| {
                (
                    name.to_string(),
                    ctx.assets.load_audio(&format!("game/sounds/{name}.ogg")),
                )
            })
            .collect();
        Self { sounds }
    }

    fn play(&self, ctx: &mut FrameContext<'_>, name: &str) -> engine::Result<()> {
        match self.sounds.get(name) {
            Some(&sound) => ctx.audio.play(sound, PlayParams::default()).map(|_| ()),
            None => {
                engine::log::warn!("no sound named {name}");
                Ok(())
            }
        }
    }
}
```
<!-- END COMPILED: data-1 -->

The same place can hold rules such as "at most three coin sounds at once" or
"a new voice line stops the previous one", by keeping the `PlaybackHandle`s
it started.

## Levels Players Add

Because levels are files, players can add their own. Put the built-in
levels in your game's folder and let players drop theirs into
`user://levels/`, one folder per level. A level menu lists both:

```rust
// When the menu opens: ask for the player's level folders.
self.listing = Some(ctx.assets.list("user://levels"));

// Later frames: each folder is one level.
if let Some(handle) = self.listing {
    let done = match ctx.assets.readiness(handle)? {
        AssetReadiness::Loading => false,
        AssetReadiness::Ready(listing) => {
            for folder in listing.directories() {
                self.menu.push(format!("user://levels/{}/level.json", folder.name));
            }
            true
        }
        AssetReadiness::Failed(error) if error.is::<AssetNotFound>() => true,
        AssetReadiness::Failed(error) => anyhow::bail!("listing levels: {error:#}"),
    };
    if done {
        ctx.assets.unload(handle)?;
        self.listing = None;
    }
}
```

Picking a menu entry loads that path with `ctx.assets.load::<Level>(...)`,
exactly like a built-in level; the level's tileset and music load from its
own folder. [Assets and loading](@/concepts/assets-loading.md#player-content-user)
explains where `user://` is on each platform and how browser players import
folders. If your content comes packed in zip files, mount each one as a
source ([Your own archives](@/concepts/assets-loading.md#your-own-archives-mounting-a-source)).

Content made on Windows often mixes upper and lower case in file names; set
`asset_path_case: AssetPathCase::Insensitive` in `config` so it loads on
every platform.

## Recolors From Data

Retro content often stores sprites as indexed images with several palettes,
for alternate costumes or enemy variants. Decode each picture once into an
`IndexedImageData`, then make one palette variant per palette the data
lists. Keep them in a map such as `(enemy kind, palette name) -> PaletteVariant`
so two enemies of the same kind and color share one; see
[Images and palettes](@/concepts/images-palettes.md).

## One Owner Per Screen

A data-driven level creates many things: layers, sprites, sprite sheets, atlases, palette
variants, sounds. Keep everything a level created in one struct, and free it
all together when the player leaves, as the
[Change screens](@/tutorials/release-a-scene.md) tutorial does. Keep the rules'
state (positions, health, timers) apart from those engine IDs, so a level
can be saved and restored ([Quick-save and rewind](@/advanced/state-snapshots.md)).

The [Custom Loader Sprite Sheet example](@/examples/custom-loader-sprite-sheet.md) reads
sprite sheet data, the [Palette Sprite example](@/examples/palette-sprite.md)
builds palette variants, and the [Platform Scene example](@/examples/platform-scene.md)
combines layers, a HUD, input, and sound.
