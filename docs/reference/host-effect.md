+++
title = "HostEffect"
+++

`HostEffect` lets portable game code request host actions without importing a window or browser API. Variants represent intent such as quitting, changing a title or reporting an error; the active host interprets them according to its environment.

Append effects to `FrameContext::host_effects` during `frame` or `on_graphics_reset`. Requests during `new` are unsupported. A request is not a portable guarantee that an operating system or browser can perform the action, especially graphics reset or window resizing.

## Use it

Use a system action to enqueue a quit request. The game remains independent of the host's window lifecycle.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-lifecycle -->

```rust
pub struct ReferenceGame;
impl Game for ReferenceGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Reference",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.1, 0.15, 0.2));
        Ok(Self)
    }
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.system().back().pressed() {
            ctx.host_effects.push(engine::HostEffect::RequestQuit);
        }
        Ok(())
    }
}
```
<!-- END COMPILED: reference-lifecycle -->

`SetFullscreen` and `SetCursorVisible` act on desktop windows and browser
pages. A browser only enters fullscreen from a user gesture, so the page
enters on the player's next key or pointer press after the request; Escape
leaves it without telling the game. Android and iOS games are always
fullscreen, and a libretro frontend owns its window and cursor.

`ImportUserContent` is how a browser player adds their own files to
`user://`, since a web page cannot read their disk. `UserContentImport::Folder`
asks for a folder, which arrives with its name and subfolders
(`user://levels/...`); `UserContentImport::Files` asks for files, which
arrive at the top of `user://`. Browsers open a picker only during a click or
key press, so it opens on the player's next one: show a prompt such as
"Press any key to choose a folder". The engine copies the choice into the
browser's private storage for the game, where it stays between visits; files
dropped on the canvas are copied the same way. `Assets::user_content_revision()`
goes up when an import finishes, so list `user://` again. Other hosts ignore
the effect: there `user://` is a folder players copy files into. See
[Player content](/concepts/assets-loading/#player-content-user).

<!-- BEGIN COMPILED: host_effect_fullscreen -->

```rust
/// Toggles fullscreen from the menu button and logs the change.
pub fn toggle_fullscreen(ctx: &mut FrameContext<'_>, fullscreen: &mut bool) {
    if ctx.input.system().menu().pressed() {
        *fullscreen = !*fullscreen;
        engine::log::info!("fullscreen: {fullscreen}");
        ctx.host_effects
            .push(engine::HostEffect::SetFullscreen(*fullscreen));
        ctx.host_effects
            .push(engine::HostEffect::SetCursorVisible(!*fullscreen));
    }
}
```
<!-- END COMPILED: host_effect_fullscreen -->

## Logging

`ReportError` is for errors the player should see. For diagnostics, use the
re-exported [`log`](https://docs.rs/log/0.4/log/) facade, as the example
above does with `engine::log::info!`.

Each host installs a sink before `Game::new`: stderr on desktop and iOS,
logcat with the matching priority on Android (tag `engine`), the frontend's
log interface under libretro, and the browser console (also inside engine
Web Workers). The default level is `Info`; raise or lower it with
`engine::log::set_max_level`. A game that installs its own logger before the
host keeps it.

<!-- API: engine::HostEffect -->

<!-- API: engine::UserContentImport -->

## Continue

Related types: [Game](/reference/game/), [GameConfig](/reference/game-config/), [FrameContext](/reference/frame-context/).

[Game lifecycle](/concepts/game-lifecycle/) explains callback ordering. [Quick Start](/quick-start/) supplies the runnable host wrappers.
