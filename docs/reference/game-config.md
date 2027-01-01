+++
title = "GameConfig"
+++

Return `GameConfig` from `Game::config` before the host creates your
game. Start with the defaults and set the fields your game needs.
For example, the default input has one player with no keyboard
bindings. Adding a binding lets the same game rule read a key or a
controller button through the player.

## Use it

Here is the `config` method from the [complete clock](@/concepts/game-lifecycle.md#a-complete-small-game).
Its `KEYS` constant binds Space to Start. The label uses coordinates on
a 640 × 360 picture. The host fits that picture to the output.

<!-- BEGIN COMPILED: clock-config -->

```rust
    fn config() -> GameConfig {
        GameConfig {
            title: "Play time",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }
```
<!-- END COMPILED: clock-config -->

<!-- API: engine::GameConfig -->

A `WindowIcon` is part of the program because the window opens before
game assets load. To use a square PNG beside `Cargo.toml`, set `icon`
to `Some(WindowIcon::png(include_bytes!("../icon.png")))` in
`src/lib.rs`. This sets the window icon on Windows and on Linux with
X11. An [Android app](@/advanced/android.md) and a
[Windows executable](@/advanced/windows.md#give-the-program-an-icon)
get their own icons when built.

<!-- API: engine::WindowIcon -->

`FullscreenPolicy::WHEN_ASKED` is the default. Add `.on_touchscreens()`
to request fullscreen on taps in a phone or tablet browser. Add
`.on_televisions()` to request it on a key press, click or tap in a
television browser. The browser has to support and allow fullscreen.
See [HostEffect](@/reference/host-effect.md) for requests during play.

<!-- API: engine::FullscreenPolicy -->

`WebHeap::GROWS_AS_NEEDED` lets browser memory grow as the game
allocates. If you know how much memory the game needs, use
`WebHeap::reserve_mebibytes(n)` to request that much space at startup
and reduce repeated growth during loading. Other hosts ignore it.

<!-- API: engine::WebHeap -->

## Continue

[Choose startup settings](@/concepts/game-lifecycle.md#choose-startup-settings)
explains the defaults. For changes during play, see
[screen size and scaling](@/concepts/viewport-projection.md) and
[input bindings](@/concepts/input.md#change-bindings-while-running).
