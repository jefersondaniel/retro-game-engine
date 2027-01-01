+++
title = "Rumble"
+++

`ctx.rumble` shakes a controller. A `RumbleEffect` gives a strength from `0.0` to `1.0` for each motor (the strong, low-frequency one and the weak, high-frequency one) and a duration; `RumbleEffect::uniform` drives both at one strength. `play` starts it at the end of the frame, replacing what the slot was playing, and `stop` or `stop_all` turns the motors off.

Requests are fire-and-forget and cheap: each slot keeps only the last request made in a frame, and nothing allocates. A game that replays several simulation steps in one frame can ask again freely. Each request that reaches the host starts its effect over, so ask once when the event happens rather than every frame. Durations are a `Duration`; a game that counts in steps converts them itself, for example `Duration::from_secs_f64(frames as f64 / 60.0)`. One request plays at most `MAX_RUMBLE_DURATION`; play again before it ends for a longer rumble.

Rumble goes to a controller slot, not a player. Find a player's pads with `ctx.input_bindings.controller_player(slot)`. `ControllerSnapshot::has_rumble` says whether the host can rumble a slot; requests for other slots do nothing.

What each host does:

- Desktop: gilrs force feedback on Linux and Windows, in 50 ms steps. macOS pads do not rumble.
- Browser: the Gamepad API's `vibrationActuator`, in browsers that offer it, such as Chromium browsers. Firefox pads do not rumble.
- Android: the pad's own vibrator, at one strength for both motors. Android 12 and later use the strength; earlier versions play the pad's motors at a level the system chooses. Pads without a vibrator do not rumble, and the phone itself never vibrates.
- Libretro: the frontend's rumble interface, on every enabled port when the frontend offers it.
- iOS: extended-profile controller input is implemented, but the host drops rumble requests.

The rumble code has been compiled and unit-tested. Physical vibration
has not yet been checked with a pad on any host.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: rumble -->

```rust
/// Shakes every pad that drives `player` when it takes a hit: a short, heavy
/// jolt on the strong motor with a lighter buzz on the weak one.
pub fn rumble_on_hit(ctx: &mut FrameContext<'_>, player: PlayerId) {
    let hit = RumbleEffect::dual(0.8, 0.3, std::time::Duration::from_millis(250));
    for (slot, pad) in ctx.input.controllers().connected() {
        if pad.has_rumble() && ctx.input_bindings.controller_player(slot) == Some(player) {
            ctx.rumble.play(slot, hit);
        }
    }
}

/// Stops every pad, for example when the game pauses.
pub fn stop_rumble(ctx: &mut FrameContext<'_>) {
    ctx.rumble.stop_all();
}
```
<!-- END COMPILED: rumble -->

<!-- API: engine::Rumble -->

<!-- API: engine::RumbleEffect -->

<!-- API: engine::MAX_RUMBLE_DURATION -->

## Learn More

Find pads and their slots through [controller snapshots](@/reference/controller-snapshot.md), and which player a slot drives through [InputBindings](@/reference/input-bindings.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
