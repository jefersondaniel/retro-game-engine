+++
title = "The Frame Context"
weight = 30
+++

## What `ctx` Is

Every call to your `new` and `frame` functions receives `ctx`, a
`FrameContext`. It is your game's toolbox for this frame: the time that
passed, the input, and the services that draw, play sound, load files, and
save. It only lives for the duration of the call, so your game keeps its own
values and IDs in its struct, never `ctx` itself.

| Field | What it gives you |
|---|---|
| `dt` | How long the last frame took (a `Duration`). Multiply speeds by `dt.as_secs_f32()`. |
| `time` | Time since the game started, the current date and time, and how the platform paces frames. |
| `frame` | The frame number: 0, 1, 2, … Handy for debugging. |
| `focused` | Whether the game's window or page is in front and visible. |
| `available_heap_bytes` | How much memory the game could allocate when it started, where that is fixed: only the experimental [PlayStation Vita](@/advanced/playstation-vita.md#plan-with-the-memory-there-is) host says it, and it is `None` elsewhere. |
| `input` | The keyboard, gamepads, mouse, and touch this frame ([Input](@/concepts/input.md)). |
| `input_bindings` | The key bindings, which a controls screen can change ([Input](@/concepts/input.md#change-bindings-while-running)). |
| `rumble` | Shake a controller ([Input](@/concepts/input.md#rumble)). |
| `assets` | Load files ([Assets and loading](@/concepts/assets-loading.md)). |
| `renderer` | Create and change what is on screen ([Sprites and sprite sheets](@/concepts/atlases-sprites.md)). |
| `audio` | Play sounds and music ([Audio](@/concepts/audio.md)). |
| `storage` | Saved data that survives restarts ([Saving data](@/concepts/saving-data.md)). |
| `workers` | Background work ([Background work](@/concepts/background-work.md)). |
| `host_effects` | Requests to the platform, such as fullscreen ([below](#requesting-host-actions)). |
| `render_stats` | Numbers about the last drawn frame, for performance checks ([Performance](@/advanced/batching-performance.md)). |

## A Frame In Three Steps

A frame is easiest to follow when it reads, then updates, then shows:

```rust
fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    // 1. Read the input.
    let p1 = ctx.input.players().p1();

    // 2. Update your own state.
    let seconds = ctx.dt.as_secs_f32();
    if p1.right().is_down() {
        self.position.x += self.speed * seconds;
    }

    // 3. Tell the engine what changed.
    ctx.renderer.update_sprite(self.sprite, SpriteMutation::new().position(self.position))?;
    Ok(())
}
```

## Elapsed Time: `dt`

`ctx.dt` is the time since the previous frame: about 16.7 ms at 60 frames
per second, 6.9 ms at 144. Speeds written "per second" and multiplied by
`dt` behave the same on every screen.

Two rules keep `dt` safe to use:

- **It is never more than 250 ms.** After a slow frame or a debugger pause,
  a character moves at most a quarter of a second's distance, instead of
  jumping through walls.
- **Do not rely on the first `dt` being zero.** Desktop and phone hosts
  start at zero. In a browser the frame clock can already be running
  while saved data loads. Libretro uses 1/60 second from its first frame.
  Variable-rate hosts reset the clock after a hidden or suspended gap.
  Losing focus alone need not reset it.

## Time, Dates, And Frame Pacing

`ctx.time.elapsed()` is the time since the game started. Unlike adding up
`dt`, it keeps counting through slow frames, so use it to measure real time,
such as how long a level took.

`ctx.time.unix_time()` is the current date and time, as a `Duration` since
1970. Use it to seed a random-number generator or to timestamp a save. Use
these instead of Rust's `std::time::Instant` and `SystemTime`, which crash in
a browser.

`ctx.time.pacing()` says how the platform delivers frames:

- `FramePacing::Variable` (desktop, phones, browsers): frames follow the
  screen, and `dt` varies.
- `FramePacing::Fixed { hz: 60 }` (RetroArch): exactly one call per frame,
  60 times per emulated second, with a constant `dt`. RetroArch's fast-forward, pause,
  and frame stepping work by calling the game more or less often.

A game that runs fixed simulation steps does one step per call on
RetroArch, and counts time on the other platforms:

```rust
use std::time::Duration;

const STEP: Duration = Duration::from_micros(16_667); // 60 steps per second

// In the game struct: `time_to_simulate: Duration`.
match ctx.time.pacing() {
    FramePacing::Fixed { .. } => self.simulate_one_step(),
    FramePacing::Variable => {
        self.time_to_simulate += ctx.dt;
        while self.time_to_simulate >= STEP {
            self.time_to_simulate -= STEP;
            self.simulate_one_step();
        }
    }
}
```

[Fixed-step simulation](@/advanced/time-and-simulation.md) explains when and why
to do this.

## Pausing When The Player Leaves

`ctx.focused` is false while the window or browser tab is in the background,
minimized, or hidden, and while a phone app is paused. The engine releases
any held keys then, but it keeps calling `frame`: pausing is your choice.

```rust
if !ctx.focused && !self.paused {
    self.paused = true;
    self.show_pause_menu(ctx)?;
}
```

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
| `SetKeepScreenOn(on)` | Stop the screen sleeping while the player is not touching anything, or let it sleep again |
| `ImportUserContent(kind)` | Let a browser player add files to `user://` (see [Player Content](@/concepts/assets-loading.md#player-content-user)) |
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

A device turns its screen off when no key or touch has arrived for a while, and
a controller often does not count. The screen follows that timeout until you
send `SetKeepScreenOn(true)`. Send it for what the player watches or plays on a
controller, such as a cutscene or a match, and send `false` for menus so an idle
game still saves battery. See [HostEffect](@/reference/host-effect.md#keeping-the-screen-on).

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

**Next:** [Input](@/concepts/input.md) shows how to read the keyboard,
gamepads, and touch, and how players rebind keys.
