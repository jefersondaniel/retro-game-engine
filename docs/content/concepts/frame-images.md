+++
title = "Keep and repeat frames"
weight = 135
+++

Move a white stamp and leave its old prints behind. Pause between moves,
dim the game picture, then bring back the original colors. You'll use one sprite
for the stamp, however many prints you leave.

In a copy of the [Quick Start](@/quick-start/_index.md) project, replace
`src/lib.rs` with the [complete program](#complete-program). Keep the
launcher and dependencies. The program makes all its pictures in memory.
Run `cargo run --features native` and wait for two crosses, four colored
squares and one white stamp.

## Make one print at a time

A sprite remembers **what to draw**. A frame image remembers **the pixels
already drawn**. Moving a sprite normally leaves no trace because the
renderer clears the picture before drawing all the sprites again.

Follow the changes in `new` and `frame` below. Tap and release each key.

| Action | What the renderer does | What to check |
| --- | --- | --- |
| Start | `FrameImage::Kept` saves the cleared drawing too. | The first stamp starts at x = 28. |
| Right | `ClearMode::Never` draws the scene over the saved pixels. | A second stamp starts at x = 68. The first print remains. |
| Wait | `repeat_frame()` shows the previous image for one render. | The four squares should hold their colors. |
| Right again | Draw the entire scene once more. | Count three prints. Compare the squares with their [starting colors](@/concepts/blending-clipping.md#blend-modes). |
| Space twice | Halve the displayed red, green and blue, then restore them. | Check that the prints survive both changes. |
| Enter | `ClearMode::Always` clears before drawing again. | Only the first stamp remains. Enter leaves the brightness setting alone. |

The stamp wraps to the start after x = 268. Up cycles through the
[screen fits](@/concepts/viewport-projection.md).

## Why the squares change too

Every drawing pass includes the translucent squares. Each blends with the
result of the last pass. Even a stationary square can change color. To see
why the wait matters, remove the call to `repeat_frame()`, restart and tap
Right once. Each render now adds another coat while you wait. Restore the
call before comparing colors.

For a freeze during loading, request a repeat on **every** frame you want
to hold. Prewarmed uploads can continue. For a fade, vary the three
multipliers in `PresentColor::tint` from one toward zero. The display step
leaves alpha and the saved pixels alone. Restore `PresentColor::identity()`
to remove the tint.

The tint affects only the game picture. The bars around it keep the clear
color. At 800 × 600 with integer scaling, tap Space once. Look for the
640 × 360 game area to darken while the surrounding gray stays unchanged.

## If the first print disappears

Ask for `Kept` **before** drawing the picture you want to save. With the
default `WhenNeeded`, the host can draw a cleared frame straight to the
screen. The first uncleared frame can then start from the clear color.
Keeping an image can cost an extra image and a copy to the output each frame.

A newly created or resized frame image has no history. If the host cannot
repeat, it draws the scene as usual. Keep the print positions in your
game too if you need to rebuild the drawing after a resize. For a short
trail that fades one print at a time, keep separate
[sprites](@/concepts/typed-mutations-diagnostics.md) so you can remove each one.

## Complete program

<!-- BEGIN COMPILED: paint-game -->

```rust
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
];

pub struct Course {
    stamp: ItemId,
    x: f32,
    dim: bool,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Paint",
            internal_resolution: uvec2(320, 180),
            projection: Projection::IntegerScale,
            render_resolution: RenderResolution::Logical,
            present_filter: PresentFilter::Nearest,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.5, 0.5, 0.5));
        ctx.renderer.set_frame_image(FrameImage::Kept);
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        let dots = IndexedImageData::new(3, 3, vec![0, 1, 0, 1, 2, 1, 0, 1, 0])?;
        let picture = ctx.renderer.create_indexed_image(dots)?;
        let blue = Color::rgb(0.1, 0.3, 1.0);
        let red = Color::rgb(1.0, 0.2, 0.1);
        for (x, ink) in [(100.0, blue), (184.0, red)] {
            let colors = Palette::from_colors(vec![Color::BLACK, ink, Color::WHITE])?;
            let variant =
                ctx.renderer
                    .palette_variant(picture, colors, MaskPolicy::Index0Transparent)?;
            ctx.renderer.create_sprite(
                SpriteSource::PaletteVariant(variant),
                SpriteInit::new(layer)
                    .position(vec2(x, 16.0))
                    .scale(vec2(12.0, 12.0)),
            )?;
        }

        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
        let modes = [
            BlendMode::Alpha,
            BlendMode::Add,
            BlendMode::Subtract,
            BlendMode::Multiply,
        ];
        for (i, mode) in modes.into_iter().enumerate() {
            ctx.renderer.create_sprite(
                SpriteSource::Image(pixel),
                SpriteInit::new(layer)
                    .position(vec2(28.0 + 72.0 * i as f32, 68.0))
                    .scale(vec2(48.0, 48.0))
                    .color_mod(Color::rgba(1.0, 0.5, 0.0, 0.5))
                    .blend(mode),
            )?;
        }

        let stamp = ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(vec2(28.0, 136.0))
                .scale(vec2(48.0, 24.0))
                .clip(ItemClip::local_xywh(0.0, 0.0, 0.5, 1.0)?),
        )?;
        Ok(Self {
            stamp,
            x: 28.0,
            dim: false,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let player = ctx.input.players().p1();
        if player.up().pressed() {
            let view = ctx.renderer.viewport();
            let next = match view.projection {
                Projection::IntegerScale => Projection::Letterbox,
                Projection::Letterbox => Projection::Stretch,
                Projection::Stretch => Projection::IntegerScale,
            };
            ctx.renderer
                .set_logical_viewport(view.with_projection(next))?;
        }
        if player.a().pressed() {
            self.dim = !self.dim;
            let color = if self.dim {
                PresentColor::tint(Color::rgb(0.5, 0.5, 0.5))
            } else {
                PresentColor::identity()
            };
            ctx.renderer.set_present_color(color);
        }

        if player.start().pressed() {
            ctx.renderer.set_clear_mode(ClearMode::Always);
            self.x = 28.0;
        } else if player.right().pressed() {
            ctx.renderer.set_clear_mode(ClearMode::Never);
            self.x = if self.x < 268.0 { self.x + 40.0 } else { 28.0 };
        } else {
            if ctx.renderer.clear_mode() == ClearMode::Never {
                ctx.renderer.repeat_frame();
            }
            return Ok(());
        }
        ctx.renderer.update_sprite(
            self.stamp,
            SpriteMutation::new().position(vec2(self.x, 136.0)),
        )?;
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: paint-game -->

Next, [recolor the two crosses](@/concepts/images-palettes.md).
