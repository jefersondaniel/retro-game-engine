+++
title = "Mesh Basics"
description = "Draws textured meshes from image, atlas-region, and palette-variant sources."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "mesh-basics"
wasm = true
+++

Draws textured meshes from image, atlas-region, and palette-variant sources.

## What To Expect

Three skewed textured meshes compare image, atlas-region, and palette-variant sources.

## What This Teaches

- Validated indexed triangle geometry
- Mesh UV and wrap rules
- Shared draw state across mesh source kinds

## Portable Source

The shared `Game` implementation uses only `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="mesh-basics">
  <canvas id="engine-canvas" tabindex="0" aria-label="Mesh Basics canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh mesh-basics</code> or use the shared shell commands below.</p>
</div>

Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p mesh-basics --features native
cargo build -p mesh-basics --features libretro --lib
scripts/android/build_apk.sh -p mesh-basics --assets examples/assets --run
scripts/ios/build_app.sh -p mesh-basics --assets examples/assets --run
cargo build --target wasm32-unknown-unknown -p mesh-basics --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/mesh_basics.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

For libretro, load `target/debug/libmesh_basics.so` in RetroArch on Linux. Use an `.rge` marker at the workspace root so example assets resolve. See [Libretro platform support](/advanced/libretro/) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; the script installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](/advanced/android/) for requirements and touch and Back key behavior.

For iOS, run the script on a Mac with Xcode; it builds the app, then boots the iOS Simulator, installs, and launches it. See [iOS app support](/advanced/ios/) for physical devices, touch, and console output.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/mesh-basics/src/lib.rs`

```rust
//! Draws textured meshes from image, atlas-region, and palette-variant sources.

#![allow(dead_code)]

use engine::prelude::*;

pub struct MeshBasics;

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
        let atlas = ctx.renderer.create_atlas(image)?;
        let region = ctx
            .renderer
            .atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;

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
            MeshSource::AtlasRegion(region),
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

        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

fn skewed_quad(origin: Vec2) -> anyhow::Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: origin + vec2(0.0, 24.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(96.0, 0.0),
                uv: vec2(2.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(16.0, 112.0),
                uv: vec2(0.0, 2.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(112.0, 88.0),
                uv: vec2(2.0, 2.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

fn atlas_quad(origin: Vec2) -> anyhow::Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: origin + vec2(0.0, 24.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(96.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(16.0, 112.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(112.0, 88.0),
                uv: vec2(1.0, 1.0),
                color: Color::WHITE,
            },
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
