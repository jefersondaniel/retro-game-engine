+++
title = "Retro Game Engine Documentation"
template = "index.html"
+++

Retro Game Engine is a Rust library for making 2D games: platformers,
fighting games, shoot-'em-ups, puzzle and arcade games, especially ones with a
pixel-art or retro look. You write one game in Rust, and the same code runs as
a desktop app (Linux, Windows, macOS), in a web browser, on Android and iOS
phones, and inside RetroArch.

## What The Engine Gives You

- **Drawing:** sprites, sprite sheet animation, layers with a camera, text with
  TrueType or pixel fonts, palette recoloring, glow and shadow blending, and
  color effects such as hit flashes.
- **Sound:** sound effects, music that loops after an intro, volume settings,
  and sound your game generates itself.
- **Input:** keyboard, gamepads, mouse, and touch, for several players, with
  key rebinding and exact timing for button combinations.
- **Files and saves:** loading that never freezes the game, loading screens,
  files players add themselves, and saved settings and progress.
- **Scaling:** pick a fixed game resolution such as 320 x 180 and the engine
  fits it to any window or phone, with crisp pixels if you want them.

## What You Write Yourself

The engine has no editor, physics engine, collision system, entity system, or
UI widgets. Your game is plain Rust: positions, speeds, and scores are fields
on your own struct, and the rules are your own functions. Small games need
nothing more; bigger ones can add crates such as
[rapier2d](https://rapier.rs) for physics or
[hecs](https://docs.rs/hecs) for entities.

## How You Build A Game

Your game is a Rust type that implements the `Game` trait. Its `new` function
sets the game up once. Its `frame` function runs about 60 times per second: it
reads input, updates your state, and tells the engine what changed on screen.

```rust
fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    if ctx.input.players().p1().right().is_down() {
        self.x += 120.0 * ctx.dt.as_secs_f32(); // 120 pixels per second
    }
    ctx.renderer.update_sprite(self.player, SpriteMutation::new().position(vec2(self.x, 100.0)))?;
    Ok(())
}
```

Things on screen stay there between frames: you create a sprite once, then
only send it changes, like the new position above. Files load in the
background: asking for an image returns a handle at once, and you can build a
sprite from it before the file has finished loading.

## Start Here

1. **[Quick Start](@/quick-start/_index.md):** install the engine's tools, create your own
   game in a folder of its own, and see it on desktop and in the browser. You
   need basic Rust: structs, traits, and `Result` with `?`.
2. **[Tutorials](@/tutorials/_index.md):** grow that game step by step: a walking,
   animated character, coins with a score and sound, and a title screen.
3. **[Concepts](@/concepts/_index.md):** how each part works and when you need it, in
   order. The [Glossary](@/concepts/glossary.md) explains the words.
4. **[Examples](@/examples/_index.md):** the engine's own small example games, to play in
   the browser and read.
5. **[Reference](@/reference/_index.md):** every type and function, with examples.

## Find A Task

| I want to… | Read this | See it working |
|---|---|---|
| Show a picture and move it | [Move a character](@/tutorials/move-a-sprite.md) | [Bouncing Sprite](@/examples/bouncing-sprite.md) |
| Animate a character | [Animate it](@/tutorials/animate-a-spritesheet.md) | [Sprite Animation](@/examples/sprite-animation.md) |
| Show a score or a menu | [Text and fonts](@/concepts/text-fonts.md) | [Text HUD](@/examples/text-hud.md) |
| Play sound effects and music | [Audio](@/concepts/audio.md) | [Platform Scene](@/examples/platform-scene.md) |
| Scroll a level with a camera | [Layers and camera](@/concepts/layers-transforms.md) | [Platform Scene](@/examples/platform-scene.md) |
| Switch between title, level, and game over | [Change screens](@/tutorials/release-a-scene.md) | |
| Let players rebind keys or use gamepads | [Input](@/concepts/input.md) | |
| Save settings or a high score | [Saving data](@/concepts/saving-data.md) | |
| Let a friend join my game | [Playing over a network (beta)](@/concepts/networking.md) | [Play with a friend](@/tutorials/play-with-a-friend.md) |
| Reach a friend in another home | [Playing over the Internet](@/concepts/network-internet.md) | |
| Find out why a connection fails | [When it doesn't connect](@/concepts/network-trouble.md) | |
| Keep two players in step | [Sending states or inputs](@/advanced/networked-games.md) | |
| Show a loading screen | [Assets and loading](@/concepts/assets-loading.md#loading-screens) | |
| Make glows, shadows, and hit flashes | [Blending, clipping, color effects](@/concepts/blending-clipping.md) | [Blend and Clip](@/examples/blend-clip.md) |
| Fit the game to any screen size | [Screen size and scaling](@/concepts/viewport-projection.md) | [Logical Viewport](@/examples/logical-viewport.md) |
| Print debug messages | [Logging](@/concepts/frame-context.md#logging) | |
| Run heavy work without slowing the game | [Background work](@/concepts/background-work.md) | [Background Worker](@/examples/background-worker.md) |

## Where It Runs

| Platform | How you build it |
|---|---|
| Desktop (Linux, Windows, macOS) | `cargo run --features native`; see the [Quick Start](@/quick-start/_index.md) and [Windows](@/advanced/windows.md) |
| Web browser | `cargo rge web`; see the [Quick Start](@/quick-start/_index.md#3-run-your-game-in-a-browser) and [Browser games](@/advanced/web.md) |
| Android | `cargo rge apk`; see [Run on Android](@/tutorials/run-on-android.md) |
| iOS | `cargo rge ios`; see [iOS](@/advanced/ios.md) |
| RetroArch and other libretro frontends | `cargo build --features libretro --lib`; see [Make a libretro core](@/tutorials/create-a-libretro-core.md) |

There is also an [experimental PlayStation Vita host](@/advanced/playstation-vita.md).
It has been tried in an emulator only. It uses separate packaging tools.

[Platforms](@/concepts/host-targets.md) lists what behaves differently on each,
such as browsers needing a click before playing sound.
