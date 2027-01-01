+++
title = "Mesh Basics"
description = "Draws textured meshes from image, sprite-region, and palette-variant sources, and a card turned in perspective."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "mesh-basics"
wasm = true
+++

Draws textured meshes from image, sprite-region, and palette-variant sources, and a card turned in perspective.

## What To Expect

Three skewed textured meshes compare image, sprite-region, and palette-variant sources; a repeating strip below them waves.

## What This Teaches

- Validated indexed triangle geometry
- Mesh UV and wrap rules
- Shared draw state across mesh source kinds
- Editing mesh vertices in place each frame

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="mesh-basics">
  <canvas id="engine-canvas" tabindex="0" aria-label="Mesh Basics canvas"></canvas>
</div>

Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p mesh-basics --features native
cargo build -p mesh-basics --features libretro --lib
cargo rge apk -p mesh-basics --run
cargo rge ios -p mesh-basics --run
cargo rge web -p mesh-basics --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libmesh_basics.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/mesh-basics/src/lib.rs`

```rust
//! Draws textured meshes from image, sprite-region, and palette-variant sources, and a card turned in perspective.

#![allow(dead_code)]

use engine::prelude::*;

/// Columns in the waving strip; it has a top and a bottom vertex per column.
const WAVE_COLUMNS: u32 = 32;
const WAVE_LEFT: f32 = 72.0;
const WAVE_TOP: f32 = 270.0;
/// The card turning in depth: its centre, half its size, and how far the eye
/// is in front of the screen, all in pixels. A nearer eye shows more
/// perspective.
const CARD_CENTRE: Vec2 = Vec2::new(160.0, 236.0);
const CARD_HALF_SIZE: f32 = 28.0;
const CARD_EYE_DISTANCE: f32 = 160.0;
/// The card's corners as (x, y) from its centre and (u, v), in the order its
/// triangles name them.
const CARD_CORNERS: [[f32; 4]; 4] = [
    [-1.0, -1.0, 0.0, 0.0],
    [1.0, -1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0, 1.0],
];

pub struct MeshBasics {
    /// A strip whose top edge waves. Its vertices are edited in place each
    /// frame; its triangles never change.
    wave: ItemId,
    /// A card turning about its vertical axis, seen in perspective: each
    /// frame moves its corners and sets each one's `w` for its depth.
    card: ItemId,
    time: f32,
}

impl Game for MeshBasics {
    fn config() -> GameConfig {
        GameConfig {
            title: "Mesh Basics",
            internal_resolution: uvec2(640, 360),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.04, 0.08));

        let image = ctx
            .renderer
            .create_image(ImageData::rgba8(32, 32, checker_rgba())?)?;
        let sheet = ctx.renderer.create_sprite_sheet(image)?;
        let region = ctx
            .renderer
            .sprite_region(&sheet, SpriteRegionRect::new(0, 0, 16, 16)?)?;

        let indexed =
            ctx.renderer
                .create_indexed_image(IndexedImageData::new(16, 16, indexed_diamond())?)?;
        let palette = ctx.renderer.palette_variant(
            indexed,
            Palette::from_colors(vec![
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgb(0.20, 0.85, 0.42),
                Color::rgb(0.96, 0.98, 0.64),
            ])?,
            MaskPolicy::Index0Transparent,
        )?;

        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        ctx.renderer.create_mesh(
            MeshInit::new(
                layer,
                MeshSource::Image(image),
                skewed_quad(vec2(72.0, 80.0))?,
            )
            .wrap(TextureWrap::Repeat),
        )?;
        ctx.renderer.create_mesh(MeshInit::new(
            layer,
            MeshSource::SpriteRegion(region),
            atlas_quad(vec2(250.0, 90.0))?,
        ))?;
        ctx.renderer.create_mesh(
            MeshInit::new(
                layer,
                MeshSource::PaletteVariant(palette),
                skewed_quad(vec2(430.0, 82.0))?,
            )
            .origin(vec2(430.0, 82.0))
            .scale_uniform(1.5),
        )?;
        let wave = ctx.renderer.create_mesh(
            MeshInit::new(layer, MeshSource::Image(image), wave_strip()?).wrap(TextureWrap::Repeat),
        )?;
        let card = ctx.renderer.create_mesh(MeshInit::new(
            layer,
            MeshSource::Image(image),
            MeshGeometry::indexed_triangles(
                CARD_CORNERS
                    .map(|_| MeshVertex::new(CARD_CENTRE, Vec2::ZERO, Color::WHITE))
                    .to_vec(),
                vec![0, 1, 2, 2, 1, 3],
            )?,
        ))?;

        Ok(Self {
            wave,
            card,
            time: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.time += ctx.dt.as_secs_f32().min(0.1);
        let time = self.time;
        // Move only the top vertex of each column; the edit reuses the
        // mesh's vertex buffers, so it allocates nothing.
        ctx.renderer.update_mesh_vertices(self.wave, |vertices| {
            for (column, pair) in vertices.chunks_exact_mut(2).enumerate() {
                let phase = column as f32 * 0.5 + time * 3.0;
                pair[0].position.y = WAVE_TOP + phase.sin() * 8.0;
            }
        })?;
        ctx.renderer.update_mesh_vertices(self.card, |vertices| {
            turn_card(vertices, time * 1.5);
        })?;
        Ok(())
    }
}

/// Places the card's corners turned `angle` radians about its vertical axis,
/// as an eye `CARD_EYE_DISTANCE` pixels in front of the screen sees them. Each
/// corner gets `w` for its depth, so the texture is mapped in perspective
/// instead of bending along the diagonal the two triangles share.
fn turn_card(vertices: &mut [MeshVertex], angle: f32) {
    for (vertex, [x, y, u, v]) in vertices.iter_mut().zip(CARD_CORNERS) {
        let x = x * CARD_HALF_SIZE;
        let y = y * CARD_HALF_SIZE;
        // Towards the viewer is positive: the left edge comes forward.
        let depth = -x * angle.sin();
        let w = (CARD_EYE_DISTANCE - depth) / CARD_EYE_DISTANCE;
        *vertex = MeshVertex::new(
            CARD_CENTRE + vec2(x * angle.cos(), y) / w,
            vec2(u, v),
            Color::WHITE,
        )
        .w(w);
    }
}

/// A 496 x 40 pixel strip: one top and one bottom vertex per column, two
/// triangles between neighboring columns.
fn wave_strip() -> anyhow::Result<MeshGeometry> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for column in 0..=WAVE_COLUMNS {
        let x = WAVE_LEFT + column as f32 * 15.5;
        let u = column as f32 / 4.0;
        for (y, v) in [(WAVE_TOP, 0.0), (WAVE_TOP + 40.0, 1.0)] {
            vertices.push(MeshVertex::new(
                vec2(x, y),
                vec2(u, v),
                Color::rgb(0.55, 0.75, 1.0),
            ));
        }
        if column < WAVE_COLUMNS {
            let top_left = column * 2;
            indices.extend([
                top_left,
                top_left + 2,
                top_left + 1,
                top_left + 1,
                top_left + 2,
                top_left + 3,
            ]);
        }
    }
    MeshGeometry::indexed_triangles(vertices, indices)
}

fn skewed_quad(origin: Vec2) -> anyhow::Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(origin + vec2(0.0, 24.0), vec2(0.0, 0.0), Color::WHITE),
            MeshVertex::new(origin + vec2(96.0, 0.0), vec2(2.0, 0.0), Color::WHITE),
            MeshVertex::new(origin + vec2(16.0, 112.0), vec2(0.0, 2.0), Color::WHITE),
            MeshVertex::new(origin + vec2(112.0, 88.0), vec2(2.0, 2.0), Color::WHITE),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

fn atlas_quad(origin: Vec2) -> anyhow::Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(origin + vec2(0.0, 24.0), vec2(0.0, 0.0), Color::WHITE),
            MeshVertex::new(origin + vec2(96.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(origin + vec2(16.0, 112.0), vec2(0.0, 1.0), Color::WHITE),
            MeshVertex::new(origin + vec2(112.0, 88.0), vec2(1.0, 1.0), Color::WHITE),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

fn checker_rgba() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            let bright = ((x / 8) + (y / 8)) % 2 == 0;
            let color = if bright {
                [230, 230, 255, 255]
            } else {
                [60, 90, 160, 255]
            };
            pixels.extend_from_slice(&color);
        }
    }
    pixels
}

fn indexed_diamond() -> Vec<u8> {
    let mut indices = Vec::with_capacity(16 * 16);
    for y in 0..16_i32 {
        for x in 0..16_i32 {
            let dx = (x - 8).abs();
            let dy = (y - 8).abs();
            indices.push(if dx + dy < 4 {
                2
            } else if dx + dy < 8 {
                1
            } else {
                0
            });
        }
    }
    indices
}

engine::run!(MeshBasics);

```

### Source File: Thin native wrapper

`examples/mesh-basics/src/main.rs`

```rust
//! Native launcher for the shared mesh-basics example.

engine::run!(mesh_basics::MeshBasics);

```
