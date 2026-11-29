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
enters on the player's next key press, mouse press or tap after the request;
Escape leaves it without telling the game. Android and iOS games are always
fullscreen, and a libretro frontend owns its window and cursor.

A game that should be fullscreen on a phone, a tablet or a TV, as an app is
there, says so in its config, for each kind of device on its own. With
`GameConfig::fullscreen = FullscreenPolicy::WHEN_ASKED.on_touchscreens()` each
tap on the canvas while the page is windowed enters fullscreen, again after
the player leaves it; with `.on_televisions()` a TV's browser enters at any
key press, click or tap, as a remote's buttons are keys. A desktop keeps the
page windowed. A TV is told apart by its user agent, or as an Android browser
with no pointer at all, as a remote's D-pad. Safari on an iPhone has no fullscreen for a page;
there, only adding the page to the home screen with a web app manifest hides
the browser's bars.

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
[Player content](@/concepts/assets-loading.md#player-content-user).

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

## Keeping the screen on

A device turns its screen off, or covers it with a screen saver, when no key or
touch has arrived for a while. Controllers often do not count as activity, so a
match played on one can go dark, and so can a long cutscene. The screen follows
that timeout until a game sends `SetKeepScreenOn(true)`, and again after
`SetKeepScreenOn(false)`.

Hold the screen on only while it matters: it costs the player battery and can
wear an OLED panel. Most games want it on during play and cutscenes and off in
menus, so a game left on its title screen still sleeps. Sending the same value
again does nothing, so sending it every frame from your current state is fine.

<!-- BEGIN COMPILED: host_effect_keep_screen_on -->

```rust
/// Keeps the screen on during play and cutscenes, and lets it sleep in menus.
pub fn keep_screen_on_during_play(ctx: &mut FrameContext<'_>, in_menu: bool) {
    ctx.host_effects
        .push(engine::HostEffect::SetKeepScreenOn(!in_menu));
}
```
<!-- END COMPILED: host_effect_keep_screen_on -->

| Host | What holds the screen on | When it does not work |
| --- | --- | --- |
| Android | The window's keep-screen-on flag, while the game is visible | |
| iOS | The idle timer is disabled, while the game is in front | |
| macOS | A system power assertion | |
| Windows | The display-required execution state | A classic screen saver, if the player set one, may still start |
| Linux | The desktop's screen saver service, over D-Bus | Without a desktop environment, or in a sandbox |
| Browser | A screen wake lock, requested again when the page returns | Without HTTPS (localhost counts as secure), in a browser without the API, or in an iframe without `allow="screen-wake-lock"` |
| Libretro | Nothing: the frontend decides, as with RetroArch's own setting | Always ignored |

The game is not told when a request fails. The host logs one warning and the
screen follows the idle timeout. A browser that refuses is asked again on the
player's next key or pointer press. On desktop the request also holds while the
window is in the background; check `ctx.focused` to release it there.

## Measuring frame stages

`SampleFrameStages(FrameStageSampling::Start)` starts recording how long each
stage of the host's frames takes, from the next frame;
`SampleFrameStages(FrameStageSampling::Stop)` stops after the current frame.
The host then writes the record as CSV and logs one line with its path: the
app's external files directory on Android (`Android/data/<package>/files`,
which `adb pull` can read), the temporary directory elsewhere. Each line is a
frame: when it began and returned, the elapsed and thread CPU time of each
stage (preparing, the game's frame, audio, the renderer's extraction,
planning, geometry upload, submission and present pass, the swap), the audio
refill, and that render's counters, with the present pass apart from the
scene.

Only a native host built with the `frame-stages` feature of the `engine`
crate records. Without it, and on the web and libretro, the effect is
ignored, and the frame loop reads no clock and keeps nothing for it.
Recording costs time of its own, so compare against a build without the
feature to see how much.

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

<!-- API: engine::FrameStageSampling -->

## Continue

Related types: [Game](@/reference/game.md), [GameConfig](@/reference/game-config.md), [FrameContext](@/reference/frame-context.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
