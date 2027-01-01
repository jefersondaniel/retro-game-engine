+++
title = "Game lifecycle and settings"
weight = 20
+++

Build a clock that counts seconds of play. Press Space to reset it.
The clock uses the same callbacks as the course game, with one label
in place of the whole level.

Use a copy of the [Quick Start](@/quick-start/_index.md) project or
the finished course. Keep `Cargo.toml`, `src/main.rs` and the asset
pack. The only file you will replace is `src/lib.rs`.

## The Functions Of A Game

`engine::run!(Course)` gives the host a type to start. The host calls
functions from the [`Game` trait](@/reference/game.md). Only `new`
and `frame` are required.

| When | Callback | What the clock does |
| --- | --- | --- |
| Before there is a game | `config()` | Choose the title, picture size and reset key. |
| Once for each new game instance | `new(ctx)` | Request a font, create a label and start the counter at zero. |
| Each game frame | `frame(&mut self, ctx)` | Check the font and focus, read Start, then reset or advance the clock. |
| After the host rebuilds graphics | `on_graphics_reset(&mut self, ctx)` | Use the empty default. The renderer already keeps the label. |

The first two functions have no `self`. The value you return inside
`Ok` from `new` becomes `self` for later calls. Returning to a title
screen or starting another round does not call `new` again. Reset the
values that belong to the round yourself.

Three more optional functions describe startup without a frame
context. Use `loaders()` for [custom file formats](@/advanced/custom-asset-pipelines.md),
`workers(registry)` for [background work](@/concepts/background-work.md)
and `storage()` to replace the [save backend](@/concepts/saving-data.md).
Keep worker registration free of side effects. A browser worker can
run it again in its own copy of the program.

When storage is enabled, the host tries to load saved data before
`new`. Check `ctx.storage.status()` there. A failed read can leave
you with an empty store, just like a first run.

## A Complete Small Game

Put this whole file in `src/lib.rs`. It uses
`assets/fonts/kenney_pixel.ttf` from the pack. The public type is
still `Course`, so the launcher stays as it was.

<!-- BEGIN COMPILED: clock -->

```rust
use engine::prelude::*;
use std::time::Duration;

const FONT: &str = "assets/fonts/kenney_pixel.ttf";
const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::Space,
    PlayerId::P1,
    PlayerButton::Start,
)];

pub struct Course {
    font: Font,
    label: ItemId,
    elapsed: Duration,
}

fn font_ready(ctx: &FrameContext<'_>, font: Font) -> engine::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Play time",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.06, 0.10));
        engine::log::info!("Clock requesting {FONT}");
        let font = ctx.assets.load_ttf(FONT);
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .text("0 s")
                .position(vec2(24.0, 24.0))
                .font_size_px(40),
        )?;
        Ok(Self {
            font,
            label,
            elapsed: Duration::ZERO,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        let before = self.elapsed.as_secs();
        if ctx.input.players().p1().start().pressed() {
            self.elapsed = Duration::ZERO;
            engine::log::info!("Clock reset on frame {}", ctx.frame);
        } else {
            self.elapsed += ctx.dt;
        }

        let seconds = self.elapsed.as_secs();
        if seconds != before {
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(format!("{seconds} s")))?;
        }
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: clock -->

From the folder containing `Cargo.toml`, run the clock.

```sh
cargo run --features native
```

Look for the seconds near the top left. Wait until the number reaches
two. Press Space and keep it down. The number should go back to zero
**once** and then start climbing again. `pressed()` catches the start
of a press. Try `is_down()` in its place to see why the clock would
stay at zero until you let go. Restore `pressed()` afterwards.

If the background stays empty, check the font path and the
[error from the load](@/concepts/errors-logging.md#break-one-thing-at-a-time).
If Space does nothing, check that the game has focus and that `config`
still connects `KEYS` to `input`.

## Choose Startup Settings

`..GameConfig::default()` fills every field you left out. Here is how
to decide which settings to change in `config`.

| Goal | Setting | If you leave it out |
| --- | --- | --- |
| Name the window or page | `title` | The host gets the engine's default title. Text drawn inside your game is separate. |
| Pick coordinates for layout | `internal_resolution` | 640 × 480 logical pixels. Both dimensions must be positive and fit the renderer's limits. |
| Fit a different screen shape | `projection` | `Letterbox` keeps the shape and leaves bars where needed. |
| Choose how many pixels to draw | `render_resolution` | `Output` targets the output size. The clock requests `Logical` to draw at its own size before scaling. |
| Connect keys to player buttons | `input` | One player and no keyboard or named action bindings. |
| Keep progress between runs | `storage_id` | Writes are disabled. Pick a [stable ID](@/reference/storage-id.md) to enable them. |

Try changing `uvec2(640, 360)` to `uvec2(320, 180)`. The same
40-pixel text now takes twice the fraction of the picture's height.
You have changed the game's coordinates. The host still controls the
physical screen.

Use [GameConfig](@/reference/game-config.md) for the other settings,
including audio, file name matching and texture limits. During play,
change the [viewport](@/concepts/viewport-projection.md) through
`ctx.renderer` or [rebind keys](@/concepts/input.md#change-bindings-while-running)
through `ctx.input_bindings`. Constructing another `GameConfig` has
no effect on a running game.

## What Belongs In Your Game Struct

`elapsed` holds your rule for time. Keep the fractions of a second
even though the label shows only whole seconds. If you added
`ctx.dt.as_secs()` each frame, a step shorter than a second would
add zero every time.

`font` is the handle you need to check the load. `label` is the ID
you need to change the text. The renderer keeps drawing the last
value, so the clock only builds a new string when the number changes.
Keep both identifiers between calls. Borrow `ctx` again on the next
call.

## One Frame Function

You decide how to divide the work inside `frame`. The clock can use
one time step directly. For rules that need equal steps, see
[fixed-step simulation](@/advanced/time-and-simulation.md).

There is no final `Game` callback for saving. Save when the player
finishes a round and check completion while the game can still run.

## When Something Goes Wrong

`Ok(())` can mean “nothing to change yet”. It lets the host continue.
An error returned from `new` rejects startup. An error returned from
`frame` ends normal play. Try [finding a failed load](@/concepts/errors-logging.md)
or continue to [time and focus](@/concepts/frame-context.md).
