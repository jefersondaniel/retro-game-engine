+++
title = "Game Lifecycle"
weight = 20
+++

## The Functions Of A Game

Your game is one Rust type that implements the `Game` trait. The engine calls
its functions at fixed moments: once before startup, once at startup, then
once per frame until the game ends. Every game writes `new` and `frame`; the
others have defaults you override only when you need them.

| When | Function | What goes there |
|---|---|---|
| Before anything exists | `config()` | Window title, game resolution, scaling, key bindings, save name |
| Before startup, if you have your own file formats | `loaders()` | Code that reads your file formats ([Your own file formats](@/advanced/custom-asset-pipelines.md)) |
| Before startup, if you change where saves go | `storage()` | Rarely needed; the default saves to the platform's usual place ([Saving data](@/concepts/saving-data.md)) |
| Before startup, if you run background work | `workers(registry)` | The background workers your game can start ([Background work](@/concepts/background-work.md)) |
| Once, at startup | `new(ctx)` | Build the game's starting state: load files, create layers, sprites, and text |
| Every frame, about 60 times a second | `frame(ctx)` | Read input, update your state, tell the engine what changed |
| Rarely, after the graphics device was rebuilt | `on_graphics_reset(ctx)` | Almost never needed; skip it |

`config`, `loaders`, `storage`, and `workers` take no `ctx`: they run before
the engine has started, so they only describe what to set up.

## A Complete Small Game

This separate example counts seconds of game time and shows them.
Use the [Quick Start](@/quick-start/_index.md) package and asset pack.
Keep a copy of your course files first.

Replace `src/lib.rs` with the code below. In `src/main.rs`, replace
`engine::run!(my_game::Course);` with
`engine::run!(my_game::SecondsGame);`. Restore both files before
returning to the course.

```rust
use engine::prelude::*;

pub struct SecondsGame {
    elapsed: f32,
    label: ItemId,
}

impl Game for SecondsGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Seconds",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default() // every other setting at its default
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.06, 0.10));
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let hud = ctx.renderer.create_layer(LayerConfig::default())?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, hud).text("0 s").position(vec2(8.0, 8.0)),
        )?;
        Ok(Self { elapsed: 0.0, label })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let before = self.elapsed as u32;
        self.elapsed += ctx.dt.as_secs_f32();
        if self.elapsed as u32 != before {
            // Only change the text when the shown number changes.
            let text = format!("{} s", self.elapsed as u32);
            ctx.renderer.update_text(self.label, TextMutation::new().text(text))?;
        }
        Ok(())
    }
}

engine::run!(SecondsGame);
```

`engine::run!(SecondsGame)` supplies the library entry points. Desktop
and iOS also need the small `src/main.rs` launcher from the Quick Start.
It names the public game type through your library crate.

## What Belongs In Your Game Struct

The struct is everything your game remembers between frames:

- **Your game's values:** positions, speeds, health, score, timers, which
  screen is showing.
- **IDs of what you put on screen**, such as `ItemId`, so `frame` can change
  them later.
- **Handles of loaded files** you will use again, such as a `Sound` to play
  on every jump or a `Font` for new text.

```rust
struct Platformer {
    // Game values.
    player_position: Vec2,
    player_speed: Vec2,
    coins: u32,
    // What is on screen.
    player_sprite: ItemId,
    coin_text: ItemId,
    // Files used again later.
    jump_sound: Sound,
}
```

A game with several screens (title, levels, game over) keeps the current
screen in an `enum`, each variant holding that screen's state; the
[Change screens](@/tutorials/release-a-scene.md) tutorial shows how.

## When Something Goes Wrong

`new` and `frame` return `anyhow::Result`. Use `?` on engine calls, and
return an error when the game cannot go on, for example when a required data
file is damaged. Returning an error ends the game:

| Platform | What happens |
|---|---|
| Desktop | The window closes and the error is printed in the terminal |
| Browser | The game stops and the error appears in the developer console |
| Android, iOS | The app stops; the error is in the device log |
| RetroArch | The error is shown on screen and the core closes |

For problems the game can survive, such as an optional file that is missing,
log a warning with [`engine::log`](@/concepts/frame-context.md#logging) and carry
on instead.

## One Frame Function

There is exactly one per-frame function, and the time between calls varies:
it is shorter on a 144 Hz screen than on a 60 Hz one. Using `ctx.dt` for
movement and timers handles that. A game that needs every step to last
exactly the same time, for physics or replays, runs its own fixed steps inside
`frame`; [Fixed-step simulation](@/advanced/time-and-simulation.md) shows how.

**Next:** [The frame context](@/concepts/frame-context.md) lists everything `ctx`
gives your game. The [Clear Color example](@/examples/clear-color.md) is the
smallest complete game.
