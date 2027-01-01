+++
title = "The frame context"
weight = 30
+++

A round has a time limit. Should the clock keep counting while the
player answers a call? Should a slow frame cost the player a whole
second? The answer depends on which time you read and when you use it.

Use the [clock example](@/concepts/game-lifecycle.md#a-complete-small-game)
to try these choices. You can also follow the same decisions in the
[finished game](@/tutorials/touch-controls.md#the-complete-game).

## What `ctx` Is

`FrameContext` is what the host lends you during `new`, `frame` and
`on_graphics_reset`. The values in it belong to that call. Keep a
score, a copy of a time or the ID of a sprite in your game. A reference
to `ctx` or its renderer cannot go there.

| Field on `ctx` | When to reach for it |
| --- | --- |
| `frame` | Identify a particular call in a log. The first `frame` is zero. Construction also uses zero. |
| `dt`, `time`, `focused` | Decide how far to move and whether play should advance. |
| `input` | Read this frame's [keys, buttons and pointer](@/concepts/input.md). |
| `input_bindings` | Change keys or controller assignments for future input samples. |
| `rumble` | Request [controller vibration](@/concepts/input.md#rumble). The last request for a slot in a frame wins. |
| `assets` | [Request files](@/concepts/assets-loading.md) and keep their handles. |
| `renderer` | Create or [change items](@/concepts/typed-mutations-diagnostics.md) and check pictures and fonts. |
| `audio` | Check, play and stop [sounds](@/concepts/audio.md). |
| `storage` | Read [saved data](@/concepts/saving-data.md) and check writes. |
| `workers` | Start [background work](@/concepts/background-work.md) and collect replies. |
| `host_effects` | Ask the host to do something such as change the window title. |
| `render_stats` | Inspect the previous [render attempt](@/advanced/batching-performance.md#measure-with-render-stats). |
| `available_heap_bytes` | Plan memory use if the host reports a fixed starting allowance. `None` means unknown. The figure does not track free space or graphics memory. |

## A Frame In Three Steps

Here is the clock's `frame` method from `src/lib.rs`. It uses the
`font_ready` helper and the three fields of `Course`.

<!-- BEGIN COMPILED: clock-frame -->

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
<!-- END COMPILED: clock-frame -->

1. **Check what is available.** Even while play is paused, a failed
   font load needs attention. That is why `font_ready` comes first.
2. **Change game state.** A press resets the clock. Otherwise add one
   time step. Doing both would put a little time back on the clock
   immediately after resetting it.
3. **Change the label if needed.** An early `Ok(())` leaves the old
   text in place. There is no need to recreate it when play resumes.

## Elapsed Time: `dt`

`ctx.dt` is a `Duration`. On a variable-rate host it normally measures
the gap between frame starts. It includes time outside your callback.
It cannot tell you how long your code alone took.

The step is capped at 250 milliseconds. If two frame starts are a
second apart, adding `dt` advances the game by at most a quarter of a
second. At 300 pixels per second that is still a 75-pixel jump, enough
to skip a narrow obstacle.

## Time, Dates, And Frame Pacing

| Question | Use |
| --- | --- |
| How long has the player been playing? | Add `ctx.dt` only when the rules advance, as the clock does. |
| How long did a load take across frames? | Keep `ctx.time.elapsed()` from the frame that requested it. On the ready frame, use `ctx.time.elapsed().saturating_sub(start)`. This clock has no step cap and can include time away. |
| When was a record set? | `ctx.time.unix_time()` gives a wall-clock timestamp. A clock adjustment can change it. |
| How does this host schedule frames? | Read `ctx.time.pacing()`. |

Compare times sampled in `frame` when measuring a delay. During
startup or a graphics reset, a callback can read the clock after
the host already took the timestamp for the upcoming frame. Use
`saturating_sub` to get zero if the second timestamp is earlier.

Desktop, phone apps and browsers report `FramePacing::Variable`.
The first game step on native hosts is zero. A browser can advance
its frame clock while waiting for saved data, so the first call to
`frame` can get a positive step.

Libretro reports `FramePacing::Fixed { hz: 60 }`. Each game frame
gets 1/60 of an emulated second, including the first. A frontend can
pause or fast-forward by changing how often it calls the game. For a
simulation at that rate, run one step per call there. See
[fixed steps](@/advanced/time-and-simulation.md) for other hosts.

## Pausing When The Player Leaves

Try leaving the clock visible and giving another window focus for a
few seconds. Check whether the counter holds still and then continues
from where you left it. If you are testing in a browser, click back
in the game before pressing Space.

`ctx.focused` describes the state **when you receive a frame**. A
window can lose focus while frames continue. A hidden page can get
fewer frames, and a suspended app may get none. You may never see a
call with `focused == false`. Libretro always reports true.

Native hosts reset the next step to zero on a window focus loss and
on resume from suspension. In a browser, hiding or leaving the page
resets the next step. A simple loss of focus does not. Never use a
zero step as a test for focus.

The early return pauses only the code below it. A sound you started
earlier has its own playback state. If it should pause too, keep its
[playback handle](@/concepts/audio.md). In the finished course,
`record.poll` runs **above** the focus check so a save can still
change the message while gameplay waits.

## Requesting Host Actions

Push requests onto `ctx.host_effects` during `frame` or
`on_graphics_reset`. Requests from `new` are unsupported. Use
`Game::config` for [startup settings](@/concepts/game-lifecycle.md#choose-startup-settings).

For example, this is the Back button check from the
[Game reference](@/reference/game.md). Put it inside `frame` after
the focus check, in a game with Back bound.

<!-- BEGIN COMPILED: quit-on-back -->

```rust
        if ctx.input.system().back().pressed() {
            ctx.host_effects.push(engine::HostEffect::RequestQuit);
        }
```
<!-- END COMPILED: quit-on-back -->

The host handles requests after the callback returns successfully.
A request may have to wait for a player gesture, or the host may
ignore it. For example, a browser can require another key press or
tap to enter fullscreen. The libretro frontend owns its window.

[HostEffect](@/reference/host-effect.md) covers fullscreen, the cursor,
keeping the screen awake, importing files, resizing the window and
requesting a graphics reset.

## Logging

Include `ctx.frame` in a log when you need to know which press or
load changed the game. For the desktop terminal, browser console
and other destinations, see [Find errors and read logs](@/concepts/errors-logging.md#where-to-look).

Next, [read input](@/concepts/input.md) or look up a
[FrameContext field](@/reference/frame-context.md).
