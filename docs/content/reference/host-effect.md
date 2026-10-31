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
enters on the player's next key or pointer press after the request; Escape
leaves it without telling the game. Android and iOS games are always
fullscreen, and a libretro frontend owns its window and cursor.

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

<a id="api-engine-3a-3aHostEffect"></a>

## API: `engine::HostEffect`

```rust
enum HostEffect
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L7)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::HostEffect::ReportError](#api-engine-3a-3aHostEffect-3a-3aReportError) | <code>ReportError(alloc::string::String)</code> | Report an error where the host shows them (the libretro on-screen message; the console or stderr elsewhere). For routine diagnostics, log with `engine::log` at a level instead. |
| [engine::HostEffect::ReportError::field::0](#api-engine-3a-3aHostEffect-3a-3aReportError-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned diagnostic text for the host reporting surface. The host chooses its presentation rather than requiring a particular dialog API. |
| [engine::HostEffect::RequestGraphicsReset](#api-engine-3a-3aHostEffect-3a-3aRequestGraphicsReset) | <code>RequestGraphicsReset</code> | Requests host graphics recovery where supported. It is an intent message, not evidence that every host currently implements context recreation. |
| [engine::HostEffect::RequestOutputSize](#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize) | <code>RequestOutputSize { width: u32, height: u32 }</code> | Requests a physical output width and height, subject to host capabilities. This does not mutate the renderer's logical viewport configuration. |
| [engine::HostEffect::RequestOutputSize::field::height](#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3aheight) | <code>height: u32</code> | Requested physical output height. A logical coordinate change instead uses Renderer::set_logical_viewport. |
| [engine::HostEffect::RequestOutputSize::field::width](#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3awidth) | <code>width: u32</code> | Requested physical output width. Host restrictions may prevent honoring it; this is not the renderer logical width. |
| [engine::HostEffect::RequestQuit](#api-engine-3a-3aHostEffect-3a-3aRequestQuit) | <code>RequestQuit</code> | Requests normal host shutdown after the callback. Game code need not close a native window or call a browser API. |
| [engine::HostEffect::SetCursorVisible](#api-engine-3a-3aHostEffect-3a-3aSetCursorVisible) | <code>SetCursorVisible(bool)</code> | Show or hide the mouse cursor over the game. Desktop and browsers; ignored elsewhere. |
| [engine::HostEffect::SetCursorVisible::field::0](#api-engine-3a-3aHostEffect-3a-3aSetCursorVisible-3a-3afield-3a-3a0) | <code>0: bool</code> | False hides the cursor while it is over the game; true restores the platform cursor. |
| [engine::HostEffect::SetFullscreen](#api-engine-3a-3aHostEffect-3a-3aSetFullscreen) | <code>SetFullscreen(bool)</code> | Enter or leave fullscreen. Desktop switches to borderless fullscreen on the current monitor. Browsers only allow entering from a user gesture, so the page enters on the next key press or click. Android and iOS are always fullscreen, and libretro leaves it to the frontend. |
| [engine::HostEffect::SetFullscreen::field::0](#api-engine-3a-3aHostEffect-3a-3aSetFullscreen-3a-3afield-3a-3a0) | <code>0: bool</code> | True to enter fullscreen, false to return to a window. Repeating the current state does nothing. |
| [engine::HostEffect::SetWindowTitle](#api-engine-3a-3aHostEffect-3a-3aSetWindowTitle) | <code>SetWindowTitle(alloc::string::String)</code> | Requests a runtime title change with owned text. The host decides how a title is represented in its environment. |
| [engine::HostEffect::SetWindowTitle::field::0](#api-engine-3a-3aHostEffect-3a-3aSetWindowTitle-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Owned replacement title text for the host. This runtime request differs from GameConfig’s initial static title. |

<a id="api-engine-3a-3aHostEffect-3a-3aReportError"></a>

#### `engine::HostEffect::ReportError`

```rust
ReportError(alloc::string::String)
```

Report an error where the host shows them (the libretro on-screen
message; the console or stderr elsewhere). For routine diagnostics,
log with `engine::log` at a level instead.

Sends an owned error message to the host's reporting surface, such as the libretro on-screen message or the browser console. Routine diagnostics belong in engine::log at a level instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L17)

<a id="api-engine-3a-3aHostEffect-3a-3aReportError-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::ReportError::field::0`

```rust
0: alloc::string::String
```

Owned diagnostic text for the host reporting surface. The host chooses its presentation rather than requiring a particular dialog API.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L17)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestGraphicsReset"></a>

#### `engine::HostEffect::RequestGraphicsReset`

```rust
RequestGraphicsReset
```

Requests host graphics recovery where supported. It is an intent message, not evidence that every host currently implements context recreation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L18)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestOutputSize"></a>

#### `engine::HostEffect::RequestOutputSize`

```rust
RequestOutputSize { width: u32, height: u32 }
```

Requests a physical output width and height, subject to host capabilities. This does not mutate the renderer's logical viewport configuration.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L9)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3aheight"></a>

#### `engine::HostEffect::RequestOutputSize::field::height`

```rust
height: u32
```

Requested physical output height. A logical coordinate change instead uses Renderer::set_logical_viewport.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L11)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3awidth"></a>

#### `engine::HostEffect::RequestOutputSize::field::width`

```rust
width: u32
```

Requested physical output width. Host restrictions may prevent honoring it; this is not the renderer logical width.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L10)

<a id="api-engine-3a-3aHostEffect-3a-3aRequestQuit"></a>

#### `engine::HostEffect::RequestQuit`

```rust
RequestQuit
```

Requests normal host shutdown after the callback. Game code need not close a native window or call a browser API.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L8)

<a id="api-engine-3a-3aHostEffect-3a-3aSetCursorVisible"></a>

#### `engine::HostEffect::SetCursorVisible`

```rust
SetCursorVisible(bool)
```

Show or hide the mouse cursor over the game. Desktop and browsers;
ignored elsewhere.

Shows or hides the mouse cursor over the game on desktop and in browsers. Other hosts ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L26)

<a id="api-engine-3a-3aHostEffect-3a-3aSetCursorVisible-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetCursorVisible::field::0`

```rust
0: bool
```

False hides the cursor while it is over the game; true restores the platform cursor.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L26)

<a id="api-engine-3a-3aHostEffect-3a-3aSetFullscreen"></a>

#### `engine::HostEffect::SetFullscreen`

```rust
SetFullscreen(bool)
```

Enter or leave fullscreen. Desktop switches to borderless fullscreen
on the current monitor. Browsers only allow entering from a user
gesture, so the page enters on the next key press or click. Android
and iOS are always fullscreen, and libretro leaves it to the frontend.

Enters or leaves fullscreen. Desktop uses borderless fullscreen on the current monitor; browsers enter on the next key or pointer press; Android, iOS and libretro ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L23)

<a id="api-engine-3a-3aHostEffect-3a-3aSetFullscreen-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetFullscreen::field::0`

```rust
0: bool
```

True to enter fullscreen, false to return to a window. Repeating the current state does nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L23)

<a id="api-engine-3a-3aHostEffect-3a-3aSetWindowTitle"></a>

#### `engine::HostEffect::SetWindowTitle`

```rust
SetWindowTitle(alloc::string::String)
```

Requests a runtime title change with owned text. The host decides how a title is represented in its environment.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L13)

<a id="api-engine-3a-3aHostEffect-3a-3aSetWindowTitle-3a-3afield-3a-3a0"></a>

#### `engine::HostEffect::SetWindowTitle::field::0`

```rust
0: alloc::string::String
```

Owned replacement title text for the host. This runtime request differs from GameConfig’s initial static title.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L13)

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

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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

Related types: [Game](/reference/game/), [GameConfig](/reference/game-config/), [FrameContext](/reference/frame-context/).

[Game lifecycle](/concepts/game-lifecycle/) explains callback ordering. [Quick Start](/quick-start/) supplies the runnable host wrappers.
