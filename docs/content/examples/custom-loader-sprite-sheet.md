+++
title = "Custom Loader Sprite Sheet"
description = "Loads Kenney TextureAtlas XML through an example-owned custom loader."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "custom-loader-sprite-sheet"
wasm = true
+++

Loads Kenney TextureAtlas XML through an example-owned custom loader.

## What To Expect

A character animates from sprite sheet rectangles parsed by an example-owned XML loader.

## What This Teaches

- Registering a typed custom loader
- Relative dependent image loading
- Building pending sprite sheet resources after pure metadata is ready

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="custom-loader-sprite-sheet">
  <canvas id="engine-canvas" tabindex="0" aria-label="Custom Loader Sprite Sheet canvas"></canvas>
</div>

Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p custom-loader-sprite-sheet --features native
cargo build -p custom-loader-sprite-sheet --features libretro --lib
cargo rge apk -p custom-loader-sprite-sheet --run
cargo rge ios -p custom-loader-sprite-sheet --run
cargo rge web -p custom-loader-sprite-sheet --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libcustom_loader_sprite_sheet.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/custom-loader-sprite-sheet/src/lib.rs`

```rust
//! Loads Kenney TextureAtlas XML through an example-owned custom loader.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

mod kenney;

use kenney::{KenneyAtlasData, KenneyAtlasLoader};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const ATLAS_XML: &str =
    "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.xml";
const FRAME_NAMES: &[&str] = &[
    "character_yellow_idle",
    "character_yellow_walk_a",
    "character_yellow_walk_b",
];

pub struct CustomLoaderSpriteSheet {
    sheet_data: Handle<KenneyAtlasData>,
    sheet_animation: Option<SheetAnimationResources>,
}

struct SheetAnimationResources {
    _sprite_sheet: SpriteSheet,
    frames: Vec<SpriteRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
    regions_ready: bool,
}

impl Game for CustomLoaderSpriteSheet {
    fn config() -> GameConfig {
        GameConfig {
            title: "Custom Loader Sprite Sheet",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(KenneyAtlasLoader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.05, 0.07, 0.10));
        Ok(Self {
            sheet_data: ctx.assets.load::<KenneyAtlasData>(ATLAS_XML),
            sheet_animation: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.sheet_animation.is_none() {
            self.try_create_sheet_animation(ctx)?;
        }

        if let Some(animation) = &mut self.sheet_animation {
            animation.check_regions(ctx.renderer)?;
            animation.frame_time += ctx.dt.min(Duration::from_millis(100));
            if animation.frame_time >= Duration::from_millis(160) {
                animation.frame_time = Duration::ZERO;
                animation.frame_index = (animation.frame_index + 1) % animation.frames.len();
                ctx.renderer.update_sprite(
                    animation.sprite,
                    SpriteMutation::new().source(SpriteSource::SpriteRegion(
                        animation.frames[animation.frame_index],
                    )),
                )?;
            }
        }

        Ok(())
    }
}

impl CustomLoaderSpriteSheet {
    fn try_create_sheet_animation(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some((image, rects)) = ({
            match ctx.assets.readiness(self.sheet_data)? {
                AssetReadiness::Loading => None,
                AssetReadiness::Failed(error) => {
                    anyhow::bail!("failed to load Kenney sheet XML: {error}");
                }
                AssetReadiness::Ready(data) => Some((
                    data.image,
                    FRAME_NAMES
                        .iter()
                        .map(|name| data.rect(name))
                        .collect::<anyhow::Result<Vec<_>>>()?,
                )),
            }
        }) else {
            return Ok(());
        };
        if let Some(error) = ctx.renderer.image_error(image)? {
            anyhow::bail!("failed to load Kenney sheet image: {error}");
        }

        // The XML/custom asset is ready. Do not wait for the sheet image to be
        // ready: renderer resources accept pending image handles and become
        // drawable after the host-owned prepare path installs the image.
        self.sheet_animation = Some(create_sheet_animation(ctx, image, rects)?);
        Ok(())
    }
}

fn create_sheet_animation(
    ctx: &mut FrameContext<'_>,
    image: Image,
    rects: Vec<SpriteRegionRect>,
) -> anyhow::Result<SheetAnimationResources> {
    let sprite_sheet = ctx.renderer.create_sprite_sheet(image)?;
    let frames = ctx.renderer.sprite_regions(&sprite_sheet, rects)?;
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let sprite = ctx.renderer.create_sprite(
        SpriteSource::SpriteRegion(frames[0]),
        SpriteInit::new(layer).position(vec2(256.0, 116.0)),
    )?;

    Ok(SheetAnimationResources {
        _sprite_sheet: sprite_sheet,
        frames,
        sprite,
        frame_index: 0,
        frame_time: Duration::ZERO,
        regions_ready: false,
    })
}

impl SheetAnimationResources {
    fn check_regions(&mut self, renderer: &engine::Renderer) -> anyhow::Result<()> {
        if self.regions_ready {
            return Ok(());
        }

        let mut all_ready = true;
        for region in &self.frames {
            if let Some(error) = renderer.sprite_region_error(*region)? {
                anyhow::bail!("failed to create Kenney sprite region: {error}");
            }
            all_ready &= renderer.sprite_region_status(*region)? == ResourceStatus::Ready;
        }
        self.regions_ready = all_ready;
        Ok(())
    }
}

engine::run!(CustomLoaderSpriteSheet);

```

### Source File: Thin native wrapper

`examples/custom-loader-sprite-sheet/src/main.rs`

```rust
//! Native launcher for the shared custom-loader-sprite-sheet example.

engine::run!(custom_loader_sprite_sheet::CustomLoaderSpriteSheet);

```

### Source File: Helper module `kenney.rs`

`examples/custom-loader-sprite-sheet/src/kenney.rs`

```rust
//! Example-owned Kenney TextureAtlas XML loader.
//!
//! Kenney calls its sheet description a "TextureAtlas": an XML list of named
//! rectangles in one image. In this engine that is a sprite sheet (named
//! rectangles of one image), not an `Atlas` (separate images the engine
//! packs), so the loader turns it into sprite regions.
//!
//! This module intentionally lives in the example crate. It demonstrates the
//! custom loader contract without making Kenney XML a built-in engine format.

use std::io::Read;

use engine::prelude::*;
use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug)]
pub struct KenneyAtlasData {
    pub image: Image,
    pub frames: Vec<KenneyFrame>,
}

impl Asset for KenneyAtlasData {}

impl KenneyAtlasData {
    pub fn rect(&self, name: &str) -> anyhow::Result<SpriteRegionRect> {
        self.frames
            .iter()
            .find(|frame| frame.name == name)
            .map(|frame| frame.rect)
            .ok_or_else(|| anyhow::anyhow!("Kenney atlas frame {name:?} was not found"))
    }
}

#[derive(Debug, Clone)]
pub struct KenneyFrame {
    pub name: String,
    pub rect: SpriteRegionRect,
}

#[derive(Debug, Clone, Copy)]
pub struct KenneyAtlasLoader;

impl Loader for KenneyAtlasLoader {
    type Output = KenneyAtlasData;

    fn extensions(&self) -> &'static [&'static str] {
        &["xml"]
    }

    fn load(&self, mut stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<KenneyAtlasData> {
        let mut xml = String::new();
        stream.read_to_string(&mut xml)?;
        parse_kenney_atlas(&xml, deps)
    }
}

fn parse_kenney_atlas(xml: &str, deps: &LoadDeps) -> anyhow::Result<KenneyAtlasData> {
    let parsed = parse_kenney_metadata(xml)?;
    let image = deps.load_image(AssetPath::relative(parsed.image_path))?;
    Ok(KenneyAtlasData {
        image,
        frames: parsed.frames,
    })
}

struct ParsedKenneyAtlas {
    image_path: String,
    frames: Vec<KenneyFrame>,
}

fn parse_kenney_metadata(xml: &str) -> anyhow::Result<ParsedKenneyAtlas> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut image_path = None;
    let mut frames = Vec::new();

    loop {
        match reader.read_event()? {
            Event::Start(element) | Event::Empty(element)
                if element.name().as_ref() == b"TextureAtlas" =>
            {
                for attribute in element.attributes() {
                    let attribute = attribute?;
                    if attribute.key.as_ref() == b"imagePath" {
                        let path = attribute.decode_and_unescape_value(reader.decoder())?;
                        image_path = Some(path.into_owned());
                    }
                }
            }
            Event::Start(element) | Event::Empty(element)
                if element.name().as_ref() == b"SubTexture" =>
            {
                frames.push(parse_frame(&reader, &element)?);
            }
            Event::Eof => break,
            _ => {}
        }
    }

    let image_path =
        image_path.ok_or_else(|| anyhow::anyhow!("Kenney atlas XML is missing imagePath"))?;
    if frames.is_empty() {
        anyhow::bail!("Kenney atlas XML has no SubTexture entries");
    }
    Ok(ParsedKenneyAtlas { image_path, frames })
}

fn parse_frame(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
) -> anyhow::Result<KenneyFrame> {
    let mut name = None;
    let mut x = None;
    let mut y = None;
    let mut width = None;
    let mut height = None;

    for attribute in element.attributes() {
        let attribute = attribute?;
        let value = attribute.decode_and_unescape_value(reader.decoder())?;
        match attribute.key.as_ref() {
            b"name" => name = Some(value.into_owned()),
            b"x" => x = Some(value.parse::<u32>()?),
            b"y" => y = Some(value.parse::<u32>()?),
            b"width" => width = Some(value.parse::<u32>()?),
            b"height" => height = Some(value.parse::<u32>()?),
            _ => {}
        }
    }

    let name = name.ok_or_else(|| anyhow::anyhow!("SubTexture is missing name"))?;
    let rect = SpriteRegionRect::new(
        x.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing x"))?,
        y.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing y"))?,
        width.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing width"))?,
        height.ok_or_else(|| anyhow::anyhow!("SubTexture {name:?} is missing height"))?,
    )?;
    Ok(KenneyFrame { name, rect })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subtexture_rects() {
        let xml = r#"<TextureAtlas imagePath="sheet.png">
            <SubTexture name="idle" x="1" y="2" width="3" height="4"/>
        </TextureAtlas>"#;
        let parsed = parse_kenney_metadata(xml).expect("metadata parses");
        assert_eq!(parsed.image_path, "sheet.png");
        assert_eq!(parsed.frames[0].name, "idle");
        assert_eq!(
            parsed.frames[0].rect,
            SpriteRegionRect::new(1, 2, 3, 4).unwrap()
        );
    }
}

```
