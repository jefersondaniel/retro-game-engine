+++
title = "Add controller vibration"
weight = 43
+++

Give the player who jumped one short pulse. Keep the jump counter
working on a keyboard, on a pad without motors and when a host ignores
vibration. The [two-player program](@/concepts/gamepads.md#try-two-players)
shows jumps and vibration requests side by side.

## Send one request

Put this helper beside `impl Game` in `src/lib.rs` with
`use engine::prelude::*;`. It is part of the complete program.

<!-- BEGIN COMPILED: jump-rumble -->

```rust
fn pulse(ctx: &mut FrameContext<'_>, player: PlayerId) -> bool {
    for (slot, pad) in ctx.input.controllers().connected() {
        if ctx.input_bindings.controller_player(slot) == Some(player) && pad.has_rumble() {
            let duration = std::time::Duration::from_millis(250);
            ctx.rumble
                .play(slot, RumbleEffect::dual(0.8, 0.3, duration));
            return true;
        }
    }
    false
}
```
<!-- END COMPILED: jump-rumble -->

In `frame`, call `pulse(ctx, player)` once when that player's A
reports `pressed()`. Increment the jump count unconditionally.
Increment the request count only when the helper returns true.

The helper looks up the player's current slot each time. A player who
changes pads takes their feedback with them. The example allows one
pad per player, so it returns after the first request. If you allow
several pads per player, [loop over every match](@/reference/rumble.md#example).

The first strength drives the strong, low-frequency motor. The second
drives the weak, high-frequency motor. Both range from zero to one.
Use `RumbleEffect::uniform` for equal strengths. One effect lasts at
most five seconds.

## Read the two counters

| Try this | Check the player's row |
| --- | --- |
| Press the jump key before joining a pad | Jumps rises by one. Requests stays at zero. |
| Join with Start, release it and hold South | Expect one jump. If the pad reports rumble support, expect one request for the whole hold. |
| Release South and tap the player's keyboard key | The assigned pad still gets the request if supported. Feedback follows the player even on a keyboard jump. |
| Leave with Select and tap the key again | Only jumps should increase. The program asks the old slot to stop when the player leaves. |

If a pulse keeps restarting, check for a call on every held frame.
The host receives the last request per slot at the end of a frame.
A new play replaces the previous effect. Use `ctx.rumble.stop(slot)`
to cut one short or `ctx.rumble.stop_all()` when pausing.

## When the count rises but the pad stays still

`has_rumble()` reports what the host offers. There is no completion
signal to the game. A browser can expose a vibration actuator and
reject the call. A libretro frontend can offer rumble for every
enabled port without knowing which pads have motors.

On Android the host uses the pad's own vibrator at a single strength.
It does not vibrate the phone. The iOS host reads extended-profile
pads but drops vibration requests. The macOS host also lacks rumble.
See [host details](@/reference/rumble.md).

In a browser trial on Linux, two simulated pads recorded one
`dual-rumble` call per jump. The first went to slot 1 and the second
to slot 0 after P1 switched pads. Both requested 250 ms at strengths
of about 0.8 and 0.3. Physical vibration remains untested.
Keep a visible response such as the counter for every jump.
