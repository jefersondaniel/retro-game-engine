+++
title = "Sprite Animation"
description = "Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet."
template = "example.html"
[extra]
package = "sprite-animation"
wasm = true
native = true
mobile = false
libretro = false
+++

Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet.

## Host Support

| Host | Status |
|---|---|
| Web / wasm | Supported by current verification |
| Native desktop | Supported by current verification |
| Mobile | Not a visible runtime yet: The mobile host runner is compile-only in plan 0005. |
| Libretro | Not a visible runtime yet: The libretro host runner is compile-only in plan 0005. |

## Run In Browser

<div class="example-runner" data-example="sprite-animation">
  <canvas id="engine-canvas" tabindex="0" aria-label="Sprite Animation canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with `./scripts/build_wasm_gallery.sh sprite-animation` or use the shared shell commands below.</p>
</div>

Browser audio and keyboard input require a user gesture. Click or focus the canvas before testing controls. Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p sprite-animation --features native
cargo build --target wasm32-unknown-unknown -p sprite-animation --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/sprite_animation.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Silent browser audio: interact with the page/canvas and trigger the sound again; pre-unlock sounds are suppressed rather than queued.
- Mobile and libretro entries are compile seams until those runtimes have visible verification.

## Source Tabs

The shared `Game` implementation is listed first. Thin host wrappers and helper modules are separated so game logic is not confused with packaging code.

### Source Tab: Shared game logic

`examples/sprite-animation/src/lib.rs`

```rust
//! Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SHEET_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png";

const FRAME_RECTS: &[(u32, u32, u32, u32)] = &[
    // character_yellow_idle, character_yellow_walk_a, character_yellow_walk_b.
    (774, 645, 128, 128),
    (129, 774, 128, 128),
    (258, 774, 128, 128),
];

pub struct SpriteAnimation {
    _atlas: Atlas,
    frames: Vec<AtlasRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
}

impl Game for SpriteAnimation {
    fn config() -> GameConfig {
        GameConfig {
            title: "Sprite Animation",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.06, 0.05, 0.10));

        let sheet = ctx.assets.load_image(SHEET_PATH);
        let atlas = ctx.renderer.create_atlas(sheet)?;
        let frames = FRAME_RECTS
            .iter()
            .map(|&(x, y, width, height)| {
                let rect = AtlasRegionRect::new(x, y, width, height)?;
                ctx.renderer.atlas_region(&atlas, rect)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::AtlasRegion(frames[0]),
            SpriteInit::new(layer).position(vec2(256.0, 116.0)),
        )?;

        Ok(Self {
            _atlas: atlas,
            frames,
            sprite,
            frame_index: 0,
            frame_time: Duration::ZERO,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.frame_time += ctx.dt.min(Duration::from_millis(100));
        if self.frame_time >= Duration::from_millis(160) {
            self.frame_time = Duration::ZERO;
            self.frame_index = (self.frame_index + 1) % self.frames.len();

            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new()
                    .source(SpriteSource::AtlasRegion(self.frames[self.frame_index])),
            )?;
        }

        Ok(())
    }
}

engine::run!(SpriteAnimation);

```

### Source Tab: Thin native wrapper

`examples/sprite-animation/src/main.rs`

```rust
//! Native launcher for the shared sprite-animation example.

engine::run!(sprite_animation::SpriteAnimation);

```
