+++
title = "Keep one game portable"
weight = 80
+++

## One Game Everywhere

Take a game that already builds on desktop and check one complete
interaction on a second host. A useful first test is resetting a timer.
It needs a font, a clock, a way to press Start and a way to tell that
the press worked. Each can fail independently.

## Follow a reset through one frame

Use the [complete clock](@/concepts/game-lifecycle.md#a-complete-small-game)
in the [Quick Start folder](@/advanced/host-integration.md). Keep the
font from the asset pack. This is the clock's `frame` method in
`src/lib.rs`.

<!-- BEGIN COMPILED: portable-clock -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        let before = self.elapsed.as_secs();
        if ctx.input.players().p1().start().pressed() {
            self.elapsed = Duration::ZERO;
            engine::log::info!("Clock reset on frame {}", ctx.frame);
        } else {
            self.elapsed += ctx.dt;
        }

        let seconds = self.elapsed.as_secs();
        if seconds != before {
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(format!("{seconds} s")))?;
        }
        Ok(())
    }
```
<!-- END COMPILED: portable-clock -->

Read the early return first. While the font is loading or the game
lacks focus, the clock adds no time. Once ready, it adds the time
the host reports for each frame. It only changes the label when the
whole number of seconds changes.

Try it with `cargo run --features native`, then with
[`cargo rge web --serve`](@/advanced/cli.md#web). On each host, wait
for at least two seconds on the label. Press and hold Space for three seconds,
then release it. Look for one reset to zero and then a count that continues
while the key is down. The clock asks whether Start **became** pressed
this frame. Reading whether it's **down** would keep resetting it.

Now test where the font comes from. Close the desktop game. From
the Quick Start's `my-game` folder, run

```sh
cd ..
cargo run --manifest-path my-game/Cargo.toml --features native -- --content my-game
cd my-game
```

Close the game before the last command. The manifest path tells Cargo
what to build. The content path tells the game where to look for the
font. For the browser, reload the served page with the network panel
open and find the font request. In both cases the clock still asks for the same `assets/fonts/`
path. What changes is the folder that supplies it.

If you see no change when you press Space, check in this order.

1. **No label.** Check the path and case of the font in the
   [packaged files](@/advanced/host-integration.md#check-one-file-in-the-build).
   Look for a load error in the [host log](@/concepts/errors-logging.md#where-to-look).
2. **Label stays at zero.** Give the game focus and wait a full second.
   Test with the key released.
3. **Time advances but won't reset.** Look for the clock reset message
   in the log. Check that the window or page has focus. In the clock
   example, look for the [keyboard binding](@/concepts/input.md#declare-controls-before-startup)
   that maps Space to player one's Start.
   A press while the clock is waiting for the font is skipped.

A controller can supply the same Start action. On a touch-only screen
this example has no reset button. Add a [tap target](@/concepts/pointer-touch.md)
and let either a tap inside it or a Start press enter the reset branch.
Keep the time calculation and label update in one place.

## Do And Avoid

| Do | Avoid | Why |
|---|---|---|
| Load files with `ctx.assets` | `std::fs` | The browser loads URLs and phone apps read packaged files |
| Bind keys in `config`, read player buttons | Reading keys directly for gameplay | The libretro host supplies no keys and phones may have only touch |
| Use `ctx.dt` for elapsed time and `ctx.time` for clocks | `std::time::Instant`, `SystemTime` | Reading these clocks can panic on the web target |
| Log with `engine::log` | `println!`, `eprintln!` | Use [the host logger](@/concepts/errors-logging.md#where-to-look) for browser console output and Android log priorities |
| Positions in game pixels | Multiplying by the window size | The engine scales; the window size varies |
| `ctx.host_effects` for fullscreen, quitting, the title | Window or browser crates | The host owns the window |
| Heavy work in [workers](@/concepts/background-work.md) | `std::thread::spawn` | Browser jobs use a different worker API |
| One code path for every platform | `#[cfg(target_os = ...)]` in game code | One path is one thing to test, and the engine already handles the differences |

## Differences A Portable Game Still Handles

Some differences come from the platforms themselves. Handle them by asking
the engine a question, never by checking which platform it is:

- **A browser can hold back sound.** Check
  `ctx.audio.is_unlocked()` and show "click to enable sound" while it is
  false.
- **Some hosts provide no keyboard input.** Hide keyboard hints when
  `ctx.input.capabilities().has_keyboard()` is false. A true result
  does not mean a keyboard is attached. Keep touch or pad controls
  usable without one.
- **The libretro frontend has its own controls menu.** Hide yours when
  `ctx.input.capabilities().host_remaps_controls()` is true.
- **Libretro runs 60 frames per emulated second.** Check
  `ctx.time.pacing()` if your game runs fixed steps
  ([Fixed-step simulation](@/advanced/time-and-simulation.md#on-retroarch-one-step-per-frame)).
- **Players switch away.** `ctx.focused` turns false when the window or
  app goes to the background; pause there. Held keys are released for you.
- **The graphics device can be lost.** A browser can reclaim it, and a
  libretro frontend can recreate it when the player changes video settings.
  The engine rebuilds graphics resources on recovery. Check any custom
  drawing that bypasses the engine. On Android and iOS the engine keeps the graphics device while the app is in the
  background. A phone that destroys it anyway is not handled yet: the game
  stops with an error on resume ([Android](@/advanced/android.md)).
- **Requests may be ignored.** Fullscreen on a phone, a cursor on a
  touchscreen: each platform does what it can.

Use observed input to choose which control hints to show.

## Threads

Your game's functions run on one thread, and the engine's renderer and audio
are only usable there. Background work goes through
[workers](@/concepts/background-work.md), which use threads on desktop and
phones and normally use Web Workers in browsers. Check
`ctx.workers.run_in_background()` if a main-thread fallback would be too slow.

Browser image decoding can also fall back to the main thread. A custom
loader can hold up a frame while it parses a large file. Split the file
or move the expensive work to a worker.

## Before You Ship

1. Keep the game in one crate, with a thin `main.rs` (one `engine::run!`
   line) for desktop.
2. Check that each dependency builds for the second target. A library
   that opens files directly may compile yet fail to read packaged files.
3. Run the game on every platform you ship to: compiling for a platform does
   not show that sound plays or touch works there.
4. Do not commit build output (`.wasm`, generated JavaScript, APKs).

For a game with progress, save a change, close the game completely
and reopen the same build. Check both the value and
[storage status](@/concepts/saving-data.md). A label that changes
during play only tells you the value changed in memory. Repeat after
an update with the same storage identity.

Platform guides: [Android](@/advanced/android.md), [iOS](@/advanced/ios.md),
[Windows](@/advanced/windows.md), [Libretro](@/advanced/libretro.md).
