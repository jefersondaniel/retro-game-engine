+++
title = "FrameContext"
weight = 20
+++

## Mental Model

`FrameContext` is a temporary view of the current frame. It combines immutable
facts sampled by the host with mutable access to game-facing engine services.
Do not store the context itself; store your own state and the handles or IDs you
obtain from it.

| Field | Meaning |
|---|---|
| `frame: u64` | Monotonic frame number supplied by the host |
| `dt: Duration` | Elapsed host time for this delivered frame, capped at 250 ms |
| `time: FrameTime` | Monotonic time since start, wall-clock time, and the host's pacing |
| `focused: bool` | Whether the window or page has focus and is visible |
| `input: &SampledInputs` | Immutable keyboard, controller, pointer, system, and action snapshot |
| `input_bindings: &mut InputBindings` | Keyboard bindings and controller assignment, changeable at runtime |
| `render_stats: RenderStats` | Observations from the previous completed host render attempt |
| `assets: &mut Assets` | Submit loads and inspect custom/binary asset state |
| `renderer: &mut Renderer` | Create, mutate, query, and destroy retained graphics resources |
| `audio: &mut Audio` | Create groups and control sound playback directly |
| `storage: &mut Storage` | Read and write saved data that persists between sessions |
| `workers: &mut Workers` | Start background workers and job pools registered in `Game::workers` |
| `host_effects: &mut Vec<HostEffect>` | Request actions from the active host runner |

## A Useful Frame Order

A frame is easier to reason about when information flows in one direction:

```rust
fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    // 1. Read one immutable input snapshot.
    let player = ctx.input.players().p1();

    // 2. Advance game-owned state with bounded elapsed time.
    let dt = ctx.dt.as_secs_f32().min(0.05);
    if player.right().is_down() {
        self.position.x += self.speed * dt;
    }

    // 3. Apply the result to retained engine state.
    ctx.renderer.update_sprite(
        self.sprite,
        SpriteMutation::new().position(self.position),
    )?;

    Ok(())
}
```

Every host caps `dt` at 250 ms (`engine::host::MAX_FRAME_DT`), so a long pause
or debugger stop cannot produce a huge step. `dt` is zero on the first frame and
after the game was hidden, unfocused, or suspended. Clamping it further, as
above, is a game policy.

## Time, Pacing, And Focus

`ctx.time.elapsed()` is monotonic time since the game started; unlike the sum of
`dt` it is not capped, so use it to measure. `ctx.time.unix_time()` is wall-clock
time for seeds and timestamps. Both work in browsers, where `std::time::Instant`
and `SystemTime` panic.

`ctx.time.pacing()` says how frames arrive. `FramePacing::Fixed { hz }` (libretro,
60 Hz) means exactly one call per emulated frame with a constant `dt`, so a
fixed-step game should run one tick per frame there: the frontend's
fast-forward, pause, frame stepping, and audio sync then just work.
`FramePacing::Variable` (desktop, mobile, browsers) means frames follow the
display; run an accumulator.

```rust
match ctx.time.pacing() {
    FramePacing::Fixed { .. } => self.tick(),
    FramePacing::Variable => {
        self.accumulator += ctx.dt;
        while self.accumulator >= TICK {
            self.accumulator -= TICK;
            self.tick();
        }
    }
}
```

`ctx.focused` is false while the window or page lost focus or is hidden (and
while an Android app is paused). The engine releases held input then but never
pauses the game; check the flag to pause on focus loss.

## Same-Frame Resource Use

The engine permits creating a resource and using it in the same callback. For
example, `new` can request an image, create a layer, and create a sprite from the
still-loading image handle. The retained sprite draws nothing until installation
finishes; game code does not need a deferred-creation queue.

Loading work never runs inside `Game::frame`. File fetch, parsing, decoding, and
install settling are host/framework work between callbacks. On wasm, decode and
custom-loader work currently runs synchronously on the browser task after an
asynchronous fetch; a large asset can therefore delay browser frame delivery
even though the game callback itself did not block. Custom loaders cannot call
the renderer or audio service from that task.

## Render Diagnostics Are One Frame Behind

`ctx.render_stats` describes the previous render attempt because the current
game callback runs before the host extracts and submits this frame. A skipped or
zero-sized output can report default zero statistics. Use these values for
diagnostics and smoke tests, not gameplay decisions.

## Requesting Host Actions

Some things belong to the host rather than the game: the window, the browser
page, the app. The game asks for them by pushing a `HostEffect` onto
`ctx.host_effects`; the host carries the request out after the frame.
`HostEffect` is exported as `engine::HostEffect` rather than by the prelude:

```rust
ctx.host_effects.push(engine::HostEffect::SetWindowTitle(
    format!("Score: {}", self.score),
));
```

| Request | What it does |
|---|---|
| `RequestQuit` | Close the game (a browser page stops its loop) |
| `SetWindowTitle(text)` | The window or tab title |
| `SetFullscreen(on)` | Enter or leave fullscreen |
| `SetCursorVisible(visible)` | Show or hide the mouse cursor over the game |
| `ImportUserContent(kind)` | Let a browser player add files to `user://` (see [Player Content](/concepts/assets-loading/#player-content-user)) |
| `RequestOutputSize { width, height }` | Resize the window; not the same as changing the logical viewport |
| `ReportError(text)` | Show an error to the player where the host can (libretro puts it on screen) |
| `RequestGraphicsReset` | Rebuild GPU resources |

Requests express intent, and each host does what it can. A fullscreen
toggle and a hidden cursor for a mouse-free game, for example:

```rust
if ctx.input.keyboard().key(KeyboardKey::F11).pressed() {
    self.fullscreen = !self.fullscreen;
    ctx.host_effects.push(engine::HostEffect::SetFullscreen(self.fullscreen));
}
ctx.host_effects.push(engine::HostEffect::SetCursorVisible(false));
```

Desktop switches to borderless fullscreen on the current monitor. A browser
only allows fullscreen during a click or key press, so the page enters on the
player's next one; the player can also leave with Escape without telling the
game. Android and iOS are always fullscreen, and libretro leaves the window to
the frontend. Only desktop and browsers have a cursor to hide.

Emit host requests from `frame` or `on_graphics_reset`. Requests made during
`new` are not supported. Set initial options through `Game::config()` and return
an error from `new` if startup cannot proceed.

## Logging

Diagnostics such as "this level pack has no music, playing silence" go
through `engine::log`, the standard Rust [`log`](https://docs.rs/log) crate
re-exported by the engine. Don't use `println!` or `eprintln!`: in a browser
or on Android their output is lost.

```rust
engine::log::info!("loaded {} level packs", self.packs.len());
engine::log::warn!("{name}: missing music, playing silence");
engine::log::error!("save file is damaged: {error:#}");
```

Each host sends log lines where its developers look:

| Host | Log output |
|---|---|
| Desktop and iOS | stderr (the terminal, or the Xcode console) |
| Android | logcat, at the matching priority |
| Browser | The developer console |
| Libretro | The frontend's log (RetroArch's log window or file), never its on-screen messages |

Messages at `Info` and above are shown by default. Show more while
debugging, or less in a release:

```rust
engine::log::set_max_level(engine::log::LevelFilter::Debug);
```

Libraries your game uses that log through the `log` crate end up in the same
place. To show an error to the player rather than the developer, use
`HostEffect::ReportError` instead.

**Next:** [Host Targets](/concepts/host-targets/) explains which runtime owns
these services on each platform. [Input](/concepts/input/) then shows how the
immutable snapshot is declared and read.
