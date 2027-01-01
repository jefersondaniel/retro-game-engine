+++
title = "Find errors and read logs"
weight = 35
+++

A game builds and opens to an empty background. Did it ask for the
font? Is the file still loading? Did the game stop? Use the
[clock from Game lifecycle](@/concepts/game-lifecycle.md#a-complete-small-game)
to tell those cases apart. You will try a missing file and an invalid
text size by editing `src/lib.rs`. Keep the assets unchanged.

## Where To Look

Run from the folder containing `Cargo.toml`. For desktop, keep the
terminal open.

```sh
cargo run --features native
```

For the browser, use the [Quick Start tools](@/quick-start/_index.md#3-run-your-game-in-a-browser)
and start the server.

```sh
cargo rge web --serve
```

Open <http://127.0.0.1:3000/>. Open the developer tools, select the console
and reload. Look for build failures in the server terminal and game
messages in the console.

| Host | Where the built-in logger sends `engine::log` messages |
| --- | --- |
| Desktop | Standard error in the launching terminal |
| Browser | Console calls at the corresponding level, with trace sent as debug |
| Android | System log, under the tag `engine`. Try `adb logcat -s engine`. |
| iOS | Standard error, accessible through the debugger |
| Libretro | Frontend log, with standard error as a fallback |

Use `engine::log` for portable diagnostics. The built-in logger normally
enables `info!`, `warn!` and `error!`. If you see only errors, check
the viewer's level filters too. To include `debug!` messages, call
`engine::log::set_max_level(engine::log::LevelFilter::Debug)`
at the start of `new`. This affects other code using the same logger.

## Follow One Request

These lines from `Course::new` mark the start of the load.

<!-- BEGIN COMPILED: clock-load -->

```rust
        engine::log::info!("Clock requesting {FONT}");
        let font = ctx.assets.load_ttf(FONT);
```
<!-- END COMPILED: clock-load -->

Look for `Clock requesting` at startup. After the clock starts,
give the game focus and press Space. Look for `Clock reset on frame`
and press again to compare frame numbers. These are useful places to
log because each line corresponds to a decision. Logging inside every
frame can bury the first failure.

A request returns a `Font` handle immediately. The file can fail
later. Here is the helper above `impl Game for Course` that `frame`
calls to check it.

<!-- BEGIN COMPILED: clock-ready -->

```rust
fn font_ready(ctx: &FrameContext<'_>, font: Font) -> engine::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}
```
<!-- END COMPILED: clock-ready -->

Read the result in three steps.

1. The `?` after `font_error` passes a problem with the handle back
   to the caller. An already unloaded font is one example.
2. For a valid handle, `Some(error)` means the load failed. The
   clock needs the font, so `anyhow::bail!` returns an error that
   names the file. Quick Start already includes this dependency.
3. Otherwise the helper returns `Ok(false)` while loading or
   installing and `Ok(true)` when ready. A pending load needs
   another frame.

In `frame`, the `?` after `font_ready` passes an error on to the
host. Returning `Err` from `new` rejects startup, and returning it
from `frame` stops normal play. [`engine::Result`](@/reference/result.md)
is the same result type the course spells `anyhow::Result`.

## Break One Thing At A Time

Try each change separately. Rerun the desktop command, or stop the
web server with Ctrl+C, rebuild with the same command and reload
the page.

### Missing font

Change the end of `FONT` from `.ttf` to `-missing.ttf`. Leave the real
file alone. The clock gets a handle in `new`, then stops when `frame`
reports `Could not load` and the changed path.

In the browser, look for a 404 followed by `engine wasm frame failed`.
The console may suggest serving the workspace root. For an exported
game, keep serving the [export folder](@/advanced/web.md#what-cargo-rge-web-makes).
Check the requested path against the files in its `assets` folder.

### Zero text size

Restore `FONT` and change `.font_size_px(40)` to `.font_size_px(0)`.
This time `create_text` rejects the size in `new`.

- **Desktop.** Under `native asset load worker startup failed`, read
  past `native game construction failed` to the cause,
  `text font size must be non-zero`.
- **Browser.** Look for `engine wasm startup failed: text font size must be non-zero`.
  The panic and `Failed to start the game` that follow are consequences
  of that first error.

The clock has saves disabled, so the browser calls `new` before the
frame loop starts. If a game is still waiting for saved data at
startup, the browser calls `new` later in the loop. An error from
`new` then appears as a frame failure.

Restore the size to 40 and check that Space resets the clock again.

## Keep Playing Without A Sound

The course can award a coin without its sound. This helper from
[the finished game](@/tutorials/touch-controls.md#the-complete-game)
runs on a pickup. `ping` in the game is the `Sound` returned by
`ctx.assets.load_audio(PING)` in `new`.

<!-- BEGIN COMPILED: optional-sound -->

```rust
const PING: &str = "assets/sounds/coin.wav";

fn play_coin(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<()> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        engine::log::warn!("Could not load {PING}: {error}");
        return Ok(());
    }

    if ctx.audio.is_unlocked() && ctx.audio.sound_status(sound)? == ResourceStatus::Ready {
        if let Err(error) = ctx.audio.play(sound, PlayParams::default()) {
            engine::log::warn!("Could not play {PING}: {error}");
        }
    }
    Ok(())
}
```
<!-- END COMPILED: optional-sound -->

A failed file or playback request gets a warning and the pickup can
continue. A locked audio system or a pending sound simply skips this
effect. The `?` calls still pass an invalid handle up to the caller.

## Who Needs The Message?

Logging an error alone lets the game continue. If the player needs
to act, draw a message in the game. `HostEffect::ReportError` asks
the host to report a problem. A libretro frontend can put it on
screen. Desktop and browser hosts send it to the terminal or console.
The request itself does not stop play.
