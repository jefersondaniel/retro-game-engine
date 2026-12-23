+++
title = "GameConfig"
[extra]
generated_by = "docs-generator"
+++

`GameConfig` describes startup intent before any `FrameContext` exists. It carries the title, logical resolution, projection, audio configuration and portable input bindings that the host needs to construct the runtime.

Start from `Default` and override the values your game requires. The defaults are a 640×480 logical resolution with letterbox projection; this resolution describes game coordinates, not a guarantee about physical window pixels. Runtime viewport changes use `Renderer`, not a new configuration object.

## Use it

Return configuration from `Game::config`; the example overrides only the title and logical size.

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

<a id="api-engine-3a-3aGameConfig"></a>

## API: `engine::GameConfig`

```rust
struct GameConfig
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L52)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::GameConfig::field::asset_path_case](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aasset-5fpath-5fcase) | <code>asset_path_case: engine::AssetPathCase</code> | How asset paths match stored names. `Insensitive` suits content authored on Windows. |
| [engine::GameConfig::field::audio](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aaudio) | <code>audio: engine::AudioConfig</code> | Initial sample-rate/channel configuration for software mixers. Graph-based browser audio may choose its own device format. |
| [engine::GameConfig::field::fullscreen](#api-engine-3a-3aGameConfig-3a-3afield-3a-3afullscreen) | <code>fullscreen: engine::FullscreenPolicy</code> | Whether hosts make the game fullscreen without `HostEffect::SetFullscreen`: `on_touchscreens()` and `on_televisions()` enter it in those browsers. |
| [engine::GameConfig::field::icon](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aicon) | <code>icon: core::option::Option&lt;engine::WindowIcon&gt;</code> | The window's icon, on Windows and on Linux with X11. An app's icon comes from its package instead. |
| [engine::GameConfig::field::input](#api-engine-3a-3aGameConfig-3a-3afield-3a-3ainput) | <code>input: engine::InputConfig</code> | Portable player, keyboard and action binding configuration validated before input sampling. Define action slots here before querying them in frames. |
| [engine::GameConfig::field::internal_resolution](#api-engine-3a-3aGameConfig-3a-3afield-3a-3ainternal-5fresolution) | <code>internal_resolution: engine::UVec2</code> | Initial logical width and height, defaulting to 640 by 480. This is the game coordinate space, not the physical output size; zero or unsupported dimensions are rejected. |
| [engine::GameConfig::field::present_filter](#api-engine-3a-3aGameConfig-3a-3afield-3a-3apresent-5ffilter) | <code>present_filter: engine::PresentFilter</code> | How hosts scale the offscreen image onto the output; `Renderer::set_present_filter` changes it later. |
| [engine::GameConfig::field::projection](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aprojection) | <code>projection: engine::Projection</code> | How logical content fits physical output; Letterbox is the default. Runtime changes use Renderer::set_logical_viewport. |
| [engine::GameConfig::field::render_resolution](#api-engine-3a-3aGameConfig-3a-3afield-3a-3arender-5fresolution) | <code>render_resolution: engine::RenderResolution</code> | Whether hosts rasterize at the output's resolution or at the logical size; `Renderer::set_render_resolution` changes it later. |
| [engine::GameConfig::field::storage_id](#api-engine-3a-3aGameConfig-3a-3afield-3a-3astorage-5fid) | <code>storage_id: engine::StorageId</code> | Identity for saved data; unset disables `ctx.storage` writes. It also names the game's `user://` directory under libretro. |
| [engine::GameConfig::field::texture_budget](#api-engine-3a-3aGameConfig-3a-3afield-3a-3atexture-5fbudget) | <code>texture_budget: engine::TextureBudget</code> | How much texture data hosts upload per frame and keep on the GPU; `Renderer::set_texture_budget` changes it later. |
| [engine::GameConfig::field::title](#api-engine-3a-3aGameConfig-3a-3afield-3a-3atitle) | <code>title: &amp;'static str</code> | Initial host window/title intent; defaults to retro-game-engine. Its static lifetime permits startup configuration without a runtime allocation. |
| [engine::GameConfig::field::web_heap](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aweb-5fheap) | <code>web_heap: engine::WebHeap</code> | How much WebAssembly memory the web host reserves at startup, so the game's loading doesn't grow it in many small steps; other hosts ignore it. |

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aasset-5fpath-5fcase"></a>

#### `engine::GameConfig::field::asset_path_case`

```rust
asset_path_case: engine::AssetPathCase
```

How asset paths match stored names. `Insensitive` suits content
authored on Windows.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L66)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aaudio"></a>

#### `engine::GameConfig::field::audio`

```rust
audio: engine::AudioConfig
```

Initial sample-rate/channel configuration for software mixers. Graph-based browser audio may choose its own device format.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L59)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3afullscreen"></a>

#### `engine::GameConfig::field::fullscreen`

```rust
fullscreen: engine::FullscreenPolicy
```

Whether hosts make the game fullscreen without `HostEffect::SetFullscreen`:
`on_touchscreens()` and `on_televisions()` enter it in those browsers.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L78)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aicon"></a>

#### `engine::GameConfig::field::icon`

```rust
icon: core::option::Option<engine::WindowIcon>
```

The window's icon, on Windows and on Linux with X11. An app's icon
comes from its package instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L56)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3ainput"></a>

#### `engine::GameConfig::field::input`

```rust
input: engine::InputConfig
```

Portable player, keyboard and action binding configuration validated before input sampling. Define action slots here before querying them in frames.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L60)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3ainternal-5fresolution"></a>

#### `engine::GameConfig::field::internal_resolution`

```rust
internal_resolution: engine::UVec2
```

Initial logical width and height, defaulting to 640 by 480. This is the game coordinate space, not the physical output size; zero or unsupported dimensions are rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L57)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3apresent-5ffilter"></a>

#### `engine::GameConfig::field::present_filter`

```rust
present_filter: engine::PresentFilter
```

How hosts scale the offscreen image onto the output;
`Renderer::set_present_filter` changes it later.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L72)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aprojection"></a>

#### `engine::GameConfig::field::projection`

```rust
projection: engine::Projection
```

How logical content fits physical output; Letterbox is the default. Runtime changes use Renderer::set_logical_viewport.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L58)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3arender-5fresolution"></a>

#### `engine::GameConfig::field::render_resolution`

```rust
render_resolution: engine::RenderResolution
```

Whether hosts rasterize at the output's resolution or at the
logical size; `Renderer::set_render_resolution` changes it later.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L69)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3astorage-5fid"></a>

#### `engine::GameConfig::field::storage_id`

```rust
storage_id: engine::StorageId
```

Identity for saved data; unset disables `ctx.storage` writes. It
also names the game's `user://` directory under libretro.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L63)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3atexture-5fbudget"></a>

#### `engine::GameConfig::field::texture_budget`

```rust
texture_budget: engine::TextureBudget
```

How much texture data hosts upload per frame and keep on the GPU;
`Renderer::set_texture_budget` changes it later.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L75)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3atitle"></a>

#### `engine::GameConfig::field::title`

```rust
title: &'static str
```

Initial host window/title intent; defaults to retro-game-engine. Its static lifetime permits startup configuration without a runtime allocation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L53)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aweb-5fheap"></a>

#### `engine::GameConfig::field::web_heap`

```rust
web_heap: engine::WebHeap
```

How much WebAssembly memory the web host reserves at startup, so the
game's loading doesn't grow it in many small steps; other hosts
ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L82)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::GameConfig::impl::core::default::Default::default](#api-engine-3a-3aGameConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Uses the default title, 640×480 logical size, Letterbox projection and default audio/input configurations. Override startup intent explicitly in Game::config. |

<a id="api-engine-3a-3aGameConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::GameConfig::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::GameConfig
```

Uses the default title, 640×480 logical size, Letterbox projection and default audio/input configurations. Override startup intent explicitly in Game::config.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L86)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::GameConfig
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



`icon` takes a `WindowIcon`: the picture in the window's title bar and on the
taskbar, on Windows and on Linux with X11. The window opens before the game
loads anything, so the picture is part of the program:

```rust
icon: Some(WindowIcon::png(include_bytes!("../icon.png"))),
```

Use a square PNG of 128×128 or 256×256 pixels. Other hosts ignore it: an
[Android app](@/advanced/android.md) and a
[Windows `.exe` file](@/advanced/windows.md#give-the-program-an-icon) get
their icons when they are built.

<a id="api-engine-3a-3aWindowIcon"></a>

## API: `engine::WindowIcon`

```rust
struct WindowIcon
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/window_icon.rs#L18)

Available in the checked configurations: libretro, native, wasm.

The icon of the game's window, on Windows and on Linux with X11.

Use a square PNG of 128×128 or 256×256 pixels, transparent where the icon
has no color: the host makes the smaller sizes from it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WindowIcon::decode](#api-engine-3a-3aWindowIcon-3a-3adecode) | <code>fn decode(self) -&gt; engine::Result&lt;engine::ImageData&gt;</code> | The icon's pixels, for the host that opens the window. |
| [engine::WindowIcon::png](#api-engine-3a-3aWindowIcon-3a-3apng) | <code>const fn png(bytes: &amp;'static [u8]) -&gt; Self</code> | The icon in the bytes of a PNG file, usually from `include_bytes!`. They are read when the window opens. Bytes that are not a square PNG leave the window without an icon, and the host logs why. |

<a id="api-engine-3a-3aWindowIcon-3a-3adecode"></a>

#### `engine::WindowIcon::decode`

```rust
fn decode(self) -> engine::Result<engine::ImageData>
```

Implementation bounds:

```rust
impl engine::WindowIcon
```

The icon's pixels, for the host that opens the window.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/window_icon.rs#L31)

<a id="api-engine-3a-3aWindowIcon-3a-3apng"></a>

#### `engine::WindowIcon::png`

```rust
const fn png(bytes: &'static [u8]) -> Self
```

Implementation bounds:

```rust
impl engine::WindowIcon
```

The icon in the bytes of a PNG file, usually from `include_bytes!`.
They are read when the window opens. Bytes that are not a square PNG
leave the window without an icon, and the host logs why.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/window_icon.rs#L26)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WindowIcon::impl::core::fmt::Debug::fmt](#api-engine-3a-3aWindowIcon-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, formatter: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |

<a id="api-engine-3a-3aWindowIcon-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::WindowIcon::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::WindowIcon
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/window_icon.rs#L47)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::WindowIcon
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::WindowIcon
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



`fullscreen` takes a `FullscreenPolicy`. `FullscreenPolicy::WHEN_ASKED`, the
default, makes the game fullscreen only through `HostEffect::SetFullscreen`.
Each kind of device is added on its own:
`FullscreenPolicy::WHEN_ASKED.on_touchscreens()` also enters it at every tap
in a phone's or tablet's browser, as Android and iOS apps always are, and
`.on_televisions()` at every key press, click or tap in a TV's browser (LG
webOS, Samsung Tizen, Android TV, Fire TV and others). A desktop's page stays
windowed (see [HostEffect](@/reference/host-effect.md)).

<a id="api-engine-3a-3aFullscreenPolicy"></a>

## API: `engine::FullscreenPolicy`

```rust
struct FullscreenPolicy
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L23)

Available in the checked configurations: libretro, native, wasm.

Where a game is fullscreen without asking each time with
`HostEffect::SetFullscreen`: `GameConfig::fullscreen` (ADRs 0080, 0081).
Each kind of device is chosen on its own, from `WHEN_ASKED`:

```
# use engine_core::FullscreenPolicy;
let policy = FullscreenPolicy::WHEN_ASKED.on_touchscreens().on_televisions();
assert!(policy.covers_touchscreens() && policy.covers_televisions());
```

Browsers allow entering fullscreen only during a gesture, so a covered
browser enters at every gesture of its kind while the page is windowed:
the first, and the first after the player leaves. A desktop browser keeps
the page windowed. Where the browser has no fullscreen for a page (Safari
on an iPhone) the gestures do nothing more. Other hosts treat every policy
as `WHEN_ASKED`: Android and iOS apps are fullscreen anyway.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FullscreenPolicy::WHEN_ASKED](#api-engine-3a-3aFullscreenPolicy-3a-3aWHEN-5fASKED) | <code>const WHEN_ASKED: Self</code> | Only when the game asks: the default. |
| [engine::FullscreenPolicy::covers_televisions](#api-engine-3a-3aFullscreenPolicy-3a-3acovers-5ftelevisions) | <code>const fn covers_televisions(self) -&gt; bool</code> | Whether a TV's browser enters fullscreen at every key press, click or tap. |
| [engine::FullscreenPolicy::covers_touchscreens](#api-engine-3a-3aFullscreenPolicy-3a-3acovers-5ftouchscreens) | <code>const fn covers_touchscreens(self) -&gt; bool</code> | Whether a phone's or tablet's browser enters fullscreen at every tap. |
| [engine::FullscreenPolicy::on_televisions](#api-engine-3a-3aFullscreenPolicy-3a-3aon-5ftelevisions) | <code>const fn on_televisions(self) -&gt; Self</code> | Also in the browser of a television (LG webOS, Samsung Tizen, Fire TV and others its user agent names): at every key press, click or tap, as a remote's buttons are keys and its pointer a mouse. |
| [engine::FullscreenPolicy::on_touchscreens](#api-engine-3a-3aFullscreenPolicy-3a-3aon-5ftouchscreens) | <code>const fn on_touchscreens(self) -&gt; Self</code> | Also in the browser of a phone or tablet: at every tap on the game, as an Android or iOS app always is. Keys and mouse buttons don't. |

<a id="api-engine-3a-3aFullscreenPolicy-3a-3aWHEN-5fASKED"></a>

#### `engine::FullscreenPolicy::WHEN_ASKED`

```rust
const WHEN_ASKED: Self
```

Implementation bounds:

```rust
impl engine::FullscreenPolicy
```

Only when the game asks: the default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L30)

<a id="api-engine-3a-3aFullscreenPolicy-3a-3acovers-5ftelevisions"></a>

#### `engine::FullscreenPolicy::covers_televisions`

```rust
const fn covers_televisions(self) -> bool
```

Implementation bounds:

```rust
impl engine::FullscreenPolicy
```

Whether a TV's browser enters fullscreen at every key press, click or tap.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L60)

<a id="api-engine-3a-3aFullscreenPolicy-3a-3acovers-5ftouchscreens"></a>

#### `engine::FullscreenPolicy::covers_touchscreens`

```rust
const fn covers_touchscreens(self) -> bool
```

Implementation bounds:

```rust
impl engine::FullscreenPolicy
```

Whether a phone's or tablet's browser enters fullscreen at every tap.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L55)

<a id="api-engine-3a-3aFullscreenPolicy-3a-3aon-5ftelevisions"></a>

#### `engine::FullscreenPolicy::on_televisions`

```rust
const fn on_televisions(self) -> Self
```

Implementation bounds:

```rust
impl engine::FullscreenPolicy
```

Also in the browser of a television (LG webOS, Samsung Tizen, Fire
TV and others its user agent names): at every key press, click or
tap, as a remote's buttons are keys and its pointer a mouse.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L47)

<a id="api-engine-3a-3aFullscreenPolicy-3a-3aon-5ftouchscreens"></a>

#### `engine::FullscreenPolicy::on_touchscreens`

```rust
const fn on_touchscreens(self) -> Self
```

Implementation bounds:

```rust
impl engine::FullscreenPolicy
```

Also in the browser of a phone or tablet: at every tap on the game,
as an Android or iOS app always is. Keys and mouse buttons don't.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/effects.rs#L37)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FullscreenPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FullscreenPolicy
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



`web_heap` takes a `WebHeap`: how much WebAssembly memory the game expects to
need in a browser. `WebHeap::GROWS_AS_NEEDED`, the default, lets the memory
grow as the game allocates. `WebHeap::reserve_mebibytes(n)` has the web host
grow it to `n` MiB once at startup, so loading doesn't grow it in many small
steps, each of which copies the whole memory on 32-bit devices. Untouched
reserved memory costs address space, not RAM. Other hosts ignore it.

<a id="api-engine-3a-3aWebHeap"></a>

## API: `engine::WebHeap`

```rust
struct WebHeap
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/web_heap.rs#L20)

Available in the checked configurations: libretro, native, wasm.

How much WebAssembly memory the web host reserves when the game starts.

The default grows the memory as the game allocates. A game that knows how
much it needs asks for it with [`WebHeap::reserve_mebibytes`]: the host
grows the memory to that size before anything else runs, and the
allocator hands out that space before it grows the memory again. Memory
the game never touches costs address space, not RAM.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WebHeap::GROWS_AS_NEEDED](#api-engine-3a-3aWebHeap-3a-3aGROWS-5fAS-5fNEEDED) | <code>const GROWS_AS_NEEDED: Self</code> | Grow the memory only as the game allocates. |
| [engine::WebHeap::reserve_mebibytes](#api-engine-3a-3aWebHeap-3a-3areserve-5fmebibytes) | <code>const fn reserve_mebibytes(mebibytes: u32) -&gt; Self</code> | Grow the memory to `mebibytes` MiB at startup. Values under what the program already holds at startup reserve nothing more. |
| [engine::WebHeap::reserved_bytes](#api-engine-3a-3aWebHeap-3a-3areserved-5fbytes) | <code>const fn reserved_bytes(self) -&gt; u64</code> | The size the memory is grown to at startup, in bytes; zero when it grows as needed. |

<a id="api-engine-3a-3aWebHeap-3a-3aGROWS-5fAS-5fNEEDED"></a>

#### `engine::WebHeap::GROWS_AS_NEEDED`

```rust
const GROWS_AS_NEEDED: Self
```

Implementation bounds:

```rust
impl engine::WebHeap
```

Grow the memory only as the game allocates.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/web_heap.rs#L29)

<a id="api-engine-3a-3aWebHeap-3a-3areserve-5fmebibytes"></a>

#### `engine::WebHeap::reserve_mebibytes`

```rust
const fn reserve_mebibytes(mebibytes: u32) -> Self
```

Implementation bounds:

```rust
impl engine::WebHeap
```

Grow the memory to `mebibytes` MiB at startup. Values under what the
program already holds at startup reserve nothing more.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/web_heap.rs#L33)

<a id="api-engine-3a-3aWebHeap-3a-3areserved-5fbytes"></a>

#### `engine::WebHeap::reserved_bytes`

```rust
const fn reserved_bytes(self) -> u64
```

Implementation bounds:

```rust
impl engine::WebHeap
```

The size the memory is grown to at startup, in bytes; zero when it
grows as needed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/web_heap.rs#L41)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WebHeap::impl::core::default::Default::default](#api-engine-3a-3aWebHeap-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aWebHeap-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::WebHeap::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::WebHeap
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/web_heap.rs#L47)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::WebHeap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::WebHeap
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

Related types: [Game](@/reference/game.md), [FrameContext](@/reference/frame-context.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
