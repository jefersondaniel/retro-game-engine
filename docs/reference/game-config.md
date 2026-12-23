+++
title = "GameConfig"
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

<!-- API: engine::GameConfig -->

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

<!-- API: engine::WindowIcon -->

`fullscreen` takes a `FullscreenPolicy`. `FullscreenPolicy::WHEN_ASKED`, the
default, makes the game fullscreen only through `HostEffect::SetFullscreen`.
Each kind of device is added on its own:
`FullscreenPolicy::WHEN_ASKED.on_touchscreens()` also enters it at every tap
in a phone's or tablet's browser, as Android and iOS apps always are, and
`.on_televisions()` at every key press, click or tap in a TV's browser (LG
webOS, Samsung Tizen, Android TV, Fire TV and others). A desktop's page stays
windowed (see [HostEffect](@/reference/host-effect.md)).

<!-- API: engine::FullscreenPolicy -->

`web_heap` takes a `WebHeap`: how much WebAssembly memory the game expects to
need in a browser. `WebHeap::GROWS_AS_NEEDED`, the default, lets the memory
grow as the game allocates. `WebHeap::reserve_mebibytes(n)` has the web host
grow it to `n` MiB once at startup, so loading doesn't grow it in many small
steps, each of which copies the whole memory on 32-bit devices. Untouched
reserved memory costs address space, not RAM. Other hosts ignore it.

<!-- API: engine::WebHeap -->

## Continue

Related types: [Game](@/reference/game.md), [FrameContext](@/reference/frame-context.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
