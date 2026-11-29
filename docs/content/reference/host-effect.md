+++
title = "HostEffect"
[extra]
generated_by = "docs-generator"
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

<a id="api-engine-3a-3aHostEffect"></a>

## API: `engine::HostEffect`

```rust
enum HostEffect
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L66)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::HostEffect::ImportUserContent](#api-engine-3a-3aHostEffect-3a-3aImportUserContent) | <code>ImportUserContent(engine::UserContentImport)</code> | Ask a browser player to choose files to add to `user://`, the player's own content. A web page cannot read the player's disk, so the player picks them: the picker opens on the player's next key press or click (browsers allow it only then; show a prompt), and the engine copies the choice into the browser's private storage for this game, where it stays between visits. `Assets::user_content_revision` goes up when the copy finishes. Other hosts ignore it: there `user://` is a folder players copy files into. |
| [engine::HostEffect::ImportUserContent::field::0](#api-engine-3a-3aHostEffect-3a-3aImportUserContent-3a-3afield-3a-3a0) | <code>0: engine::UserContentImport</code> | Whether the picker chooses files or a whole folder. |
| [engine::HostEffect::ReportError](#api-engine-3a-3aHostEffect-3a-3aReportError) | <code>ReportError(alloc::string::String)</code> | Report an error where the host shows them (the libretro on-screen message; the console or stderr elsewhere). For routine diagnostics, log with `engine::log` at a level instead. |
| [engine::HostEffect::ReportError::field::0](#api-engine-3a-3aHostEffect-3a-3aReportError-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned diagnostic text for the host reporting surface. The host chooses its presentation rather than requiring a particular dialog API. |
| [engine::HostEffect::RequestGraphicsReset](#api-engine-3a-3aHostEffect-3a-3aRequestGraphicsReset) | <code>RequestGraphicsReset</code> | Requests host graphics recovery where supported. It is an intent message, not evidence that every host currently implements context recreation. |
| [engine::HostEffect::RequestOutputSize](#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize) | <code>RequestOutputSize { width: u32, height: u32 }</code> | Requests a physical output width and height, subject to host capabilities. This does not mutate the renderer's logical viewport configuration. |
| [engine::HostEffect::RequestOutputSize::field::height](#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3aheight) | <code>height: u32</code> | Requested physical output height. A logical coordinate change instead uses Renderer::set_logical_viewport. |
| [engine::HostEffect::RequestOutputSize::field::width](#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3awidth) | <code>width: u32</code> | Requested physical output width. Host restrictions may prevent honoring it; this is not the renderer logical width. |
| [engine::HostEffect::RequestQuit](#api-engine-3a-3aHostEffect-3a-3aRequestQuit) | <code>RequestQuit</code> | Requests normal host shutdown after the callback. Game code need not close a native window or call a browser API. |
| [engine::HostEffect::SampleFrameStages](#api-engine-3a-3aHostEffect-3a-3aSampleFrameStages) | <code>SampleFrameStages(engine::FrameStageSampling)</code> | Start or stop recording how long each stage of the host's frames takes (preparing, the game's frame, audio, the renderer's stages, presenting, swapping), for a measurement. Only a native host built with its `frame-stages` feature records; every other host, and a native host built without it, ignores this. Recording starts with the next frame and stops after the frame that asks; the host then writes what it recorded to a file and logs where. Recording reads clocks around every stage, which costs time of its own: compare a build without the feature to see how much. |
| [engine::HostEffect::SampleFrameStages::field::0](#api-engine-3a-3aHostEffect-3a-3aSampleFrameStages-3a-3afield-3a-3a0) | <code>0: engine::FrameStageSampling</code> | Start recording with the next frame, or stop after this one and write the record. |
| [engine::HostEffect::SetCursorVisible](#api-engine-3a-3aHostEffect-3a-3aSetCursorVisible) | <code>SetCursorVisible(bool)</code> | Show or hide the mouse cursor over the game. Desktop and browsers; ignored elsewhere. |
| [engine::HostEffect::SetCursorVisible::field::0](#api-engine-3a-3aHostEffect-3a-3aSetCursorVisible-3a-3afield-3a-3a0) | <code>0: bool</code> | False hides the cursor while it is over the game; true restores the platform cursor. |
| [engine::HostEffect::SetFullscreen](#api-engine-3a-3aHostEffect-3a-3aSetFullscreen) | <code>SetFullscreen(bool)</code> | Enter or leave fullscreen. Desktop switches to borderless fullscreen on the current monitor. Browsers only allow entering from a user gesture, so the page enters on the next key press, click or tap. Android and iOS are always fullscreen, and libretro leaves it to the frontend. Under a `FullscreenPolicy` that covers the device, a page that leaves enters again at the next gesture. |
| [engine::HostEffect::SetFullscreen::field::0](#api-engine-3a-3aHostEffect-3a-3aSetFullscreen-3a-3afield-3a-3a0) | <code>0: bool</code> | True to enter fullscreen, false to return to a window. Repeating the current state does nothing. |
| [engine::HostEffect::SetKeepScreenOn](#api-engine-3a-3aHostEffect-3a-3aSetKeepScreenOn) | <code>SetKeepScreenOn(bool)</code> | Keep the screen on with no player input, or return to the device's idle timeout. Off until a game asks; repeating the current state does nothing. Screens sleep when no key or touch has arrived for a while, and a controller often does not count, so turn this on for what a player watches or plays on a controller (a cutscene, a match) and off for menus, which saves battery. Android, iOS, macOS, Windows, and Linux desktops with a screen saver service hold it until told otherwise. A browser holds it while the page is visible, on HTTPS pages of browsers with a wake lock. Libretro leaves it to the frontend. |
| [engine::HostEffect::SetKeepScreenOn::field::0](#api-engine-3a-3aHostEffect-3a-3aSetKeepScreenOn-3a-3afield-3a-3a0) | <code>0: bool</code> | True to hold the screen on, false to follow the idle timeout again. Repeating the current state does nothing. |
| [engine::HostEffect::SetWindowTitle](#api-engine-3a-3aHostEffect-3a-3aSetWindowTitle) | <code>SetWindowTitle(alloc::string::String)</code> | Requests a runtime title change with owned text. The host decides how a title is represented in its environment. |
| [engine::HostEffect::SetWindowTitle::field::0](#api-engine-3a-3aHostEffect-3a-3aSetWindowTitle-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned replacement title text for the host. This runtime request differs from GameConfig’s initial static title. |

<a id="api-engine-3a-3aHostEffect-3a-3aImportUserContent"></a>

#### `engine::HostEffect::ImportUserContent`

```rust
ImportUserContent(engine::UserContentImport)
```

Ask a browser player to choose files to add to `user://`, the
player's own content. A web page cannot read the player's disk, so
the player picks them: the picker opens on the player's next key
press or click (browsers allow it only then; show a prompt), and the
engine copies the choice into the browser's private storage for this
game, where it stays between visits. `Assets::user_content_revision`
goes up when the copy finishes. Other hosts ignore it: there
`user://` is a folder players copy files into.

Asks the player for files to copy into user://. Browsers open a file or folder picker on the next key or pointer press; other hosts ignore it because players copy files into the user:// directory.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L106)

<a id="api-engine-3a-3aHostEffect-3a-3aImportUserContent-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::ImportUserContent::field::0`

```rust
0: engine::UserContentImport
```

Whether the picker chooses files or a whole folder.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L106)

<a id="api-engine-3a-3aHostEffect-3a-3aReportError"></a>

#### `engine::HostEffect::ReportError`

```rust
ReportError(alloc::string::String)
```

Report an error where the host shows them (the libretro on-screen
message; the console or stderr elsewhere). For routine diagnostics,
log with `engine::log` at a level instead.

Sends an owned error message to the host's reporting surface, such as the libretro on-screen message or the browser console. Routine diagnostics belong in engine::log at a level instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L76)

<a id="api-engine-3a-3aHostEffect-3a-3aReportError-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::ReportError::field::0`

```rust
0: alloc::string::String
```

Owned diagnostic text for the host reporting surface. The host chooses its presentation rather than requiring a particular dialog API.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L76)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestGraphicsReset"></a>

#### `engine::HostEffect::RequestGraphicsReset`

```rust
RequestGraphicsReset
```

Requests host graphics recovery where supported. It is an intent message, not evidence that every host currently implements context recreation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L77)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestOutputSize"></a>

#### `engine::HostEffect::RequestOutputSize`

```rust
RequestOutputSize { width: u32, height: u32 }
```

Requests a physical output width and height, subject to host capabilities. This does not mutate the renderer's logical viewport configuration.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L68)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3aheight"></a>

#### `engine::HostEffect::RequestOutputSize::field::height`

```rust
height: u32
```

Requested physical output height. A logical coordinate change instead uses Renderer::set_logical_viewport.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L70)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3awidth"></a>

#### `engine::HostEffect::RequestOutputSize::field::width`

```rust
width: u32
```

Requested physical output width. Host restrictions may prevent honoring it; this is not the renderer logical width.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L69)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestQuit"></a>

#### `engine::HostEffect::RequestQuit`

```rust
RequestQuit
```

Requests normal host shutdown after the callback. Game code need not close a native window or call a browser API.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L67)

<a id="api-engine-3a-3aHostEffect-3a-3aSampleFrameStages"></a>

#### `engine::HostEffect::SampleFrameStages`

```rust
SampleFrameStages(engine::FrameStageSampling)
```

Start or stop recording how long each stage of the host's frames
takes (preparing, the game's frame, audio, the renderer's stages,
presenting, swapping), for a measurement. Only a native host built
with its `frame-stages` feature records; every other host, and a
native host built without it, ignores this. Recording starts with the
next frame and stops after the frame that asks; the host then writes
what it recorded to a file and logs where. Recording reads clocks
around every stage, which costs time of its own: compare a build
without the feature to see how much.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L116)

<a id="api-engine-3a-3aHostEffect-3a-3aSampleFrameStages-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SampleFrameStages::field::0`

```rust
0: engine::FrameStageSampling
```

Start recording with the next frame, or stop after this one and write the record.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L116)

<a id="api-engine-3a-3aHostEffect-3a-3aSetCursorVisible"></a>

#### `engine::HostEffect::SetCursorVisible`

```rust
SetCursorVisible(bool)
```

Show or hide the mouse cursor over the game. Desktop and browsers;
ignored elsewhere.

Shows or hides the mouse cursor over the game on desktop and in browsers. Other hosts ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L87)

<a id="api-engine-3a-3aHostEffect-3a-3aSetCursorVisible-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetCursorVisible::field::0`

```rust
0: bool
```

False hides the cursor while it is over the game; true restores the platform cursor.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L87)

<a id="api-engine-3a-3aHostEffect-3a-3aSetFullscreen"></a>

#### `engine::HostEffect::SetFullscreen`

```rust
SetFullscreen(bool)
```

Enter or leave fullscreen. Desktop switches to borderless fullscreen
on the current monitor. Browsers only allow entering from a user
gesture, so the page enters on the next key press, click or tap.
Android and iOS are always fullscreen, and libretro leaves it to the
frontend. Under a `FullscreenPolicy` that covers the device, a
page that leaves enters again at the next gesture.

Enters or leaves fullscreen. Desktop uses borderless fullscreen on the current monitor; browsers enter on the next key or pointer press; Android, iOS and libretro ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L84)

<a id="api-engine-3a-3aHostEffect-3a-3aSetFullscreen-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetFullscreen::field::0`

```rust
0: bool
```

True to enter fullscreen, false to return to a window. Repeating the current state does nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L84)

<a id="api-engine-3a-3aHostEffect-3a-3aSetKeepScreenOn"></a>

#### `engine::HostEffect::SetKeepScreenOn`

```rust
SetKeepScreenOn(bool)
```

Keep the screen on with no player input, or return to the device's idle
timeout. Off until a game asks; repeating the current state does nothing.
Screens sleep when no key or touch has arrived for a while, and a
controller often does not count, so turn this on for what a player
watches or plays on a controller (a cutscene, a match) and off for
menus, which saves battery. Android, iOS, macOS, Windows, and Linux
desktops with a screen saver service hold it until told otherwise. A
browser holds it while the page is visible, on HTTPS pages of browsers
with a wake lock. Libretro leaves it to the frontend.

Keeps the screen on with no player input, or returns to the device's idle timeout. Off until a game asks. Browsers hold it while the page is visible, on secure pages with a wake lock; libretro ignores it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L97)

<a id="api-engine-3a-3aHostEffect-3a-3aSetKeepScreenOn-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetKeepScreenOn::field::0`

```rust
0: bool
```

True to hold the screen on, false to follow the idle timeout again. Repeating the current state does nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L97)

<a id="api-engine-3a-3aHostEffect-3a-3aSetWindowTitle"></a>

#### `engine::HostEffect::SetWindowTitle`

```rust
SetWindowTitle(alloc::string::String)
```

Requests a runtime title change with owned text. The host decides how a title is represented in its environment.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L72)

<a id="api-engine-3a-3aHostEffect-3a-3aSetWindowTitle-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetWindowTitle::field::0`

```rust
0: alloc::string::String
```

Owned replacement title text for the host. This runtime request differs from GameConfig’s initial static title.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L72)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::HostEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



<a id="api-engine-3a-3aUserContentImport"></a>

## API: `engine::UserContentImport`

```rust
enum UserContentImport
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L132)

Available in the checked configurations: libretro, native, wasm.

What `HostEffect::ImportUserContent` asks the player to choose. A file
with the same path as one already imported replaces it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::UserContentImport::Files](#api-engine-3a-3aUserContentImport-3a-3aFiles) | <code>Files</code> | One or more files, copied to the top of `user://` under their own names (`user://castle.pak`). |
| [engine::UserContentImport::Folder](#api-engine-3a-3aUserContentImport-3a-3aFolder) | <code>Folder</code> | A folder, copied with its name and subfolders: a chosen `levels` folder arrives as `user://levels/...`. |

<a id="api-engine-3a-3aUserContentImport-3a-3aFiles"></a>

#### `engine::UserContentImport::Files`

```rust
Files
```

One or more files, copied to the top of `user://` under their own
names (`user://castle.pak`).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L135)

<a id="api-engine-3a-3aUserContentImport-3a-3aFolder"></a>

#### `engine::UserContentImport::Folder`

```rust
Folder
```

A folder, copied with its name and subfolders: a chosen `levels`
folder arrives as `user://levels/...`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L138)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::UserContentImport
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



<a id="api-engine-3a-3aFrameStageSampling"></a>

## API: `engine::FrameStageSampling`

```rust
enum FrameStageSampling
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L121)

Available in the checked configurations: libretro, native, wasm.

What `HostEffect::SampleFrameStages` asks for.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FrameStageSampling::Start](#api-engine-3a-3aFrameStageSampling-3a-3aStart) | <code>Start</code> | Start recording, with the next frame. Starting again while recording changes nothing. |
| [engine::FrameStageSampling::Stop](#api-engine-3a-3aFrameStageSampling-3a-3aStop) | <code>Stop</code> | Stop after this frame and write the record. |

<a id="api-engine-3a-3aFrameStageSampling-3a-3aStart"></a>

#### `engine::FrameStageSampling::Start`

```rust
Start
```

Start recording, with the next frame. Starting again while recording
changes nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L124)

<a id="api-engine-3a-3aFrameStageSampling-3a-3aStop"></a>

#### `engine::FrameStageSampling::Stop`

```rust
Stop
```

Stop after this frame and write the record.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L126)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FrameStageSampling
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Continue

Related types: [Game](@/reference/game.md), [GameConfig](@/reference/game-config.md), [FrameContext](@/reference/frame-context.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
