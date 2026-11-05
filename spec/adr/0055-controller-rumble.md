# 0055. Controller rumble through `ctx.rumble`

- Status: Accepted
- Date: 2026-11-05

## Context

A game needs to rumble a player's pad when its content asks: a strength for the
strong (low-frequency) and weak (high-frequency) motor, or one strength, for a
time, with a new request replacing the one playing, and a stop. Games that
replay simulation steps may ask the same thing several times in one frame, so a
request must be cheap, must not allocate, and must do no harm where nothing can
rumble. Haptics were deferred by [ADR 0036](0036-input-events-raw-devices-and-runtime-bindings.md).

Precedent, read in the code: SDL (`SDL_RumbleJoystick`, libsdl-org/SDL@c58854d)
and LÖVE over it (`Joystick:setVibration`, love2d/love@def2451) take low and high
frequency levels and a duration, replace what plays, treat zero as stop, and end
the rumble on their own clock, sending again only when levels change. Godot
(`Input.start_joy_vibration`, godotengine/godot@8cc3a57) takes weak, strong and
a duration, and offers `has_joy_vibration`; its Android and web hosts have no pad
rumble, only `vibrate_handheld` for the device itself. Bevy
(`GamepadRumbleRequest`, bevyengine/bevy@3cc7161f5) queues requests that it plays
as new gilrs effects, adding intensities rather than replacing them.

## Decision

- **`ctx.rumble: &mut Rumble`**, a table with one request per controller slot:
  `play(slot, RumbleEffect)`, `stop(slot)`, `stop_all()`. The last request for a
  slot in a frame wins; the host applies it after the frame, and it starts the
  effect over, replacing what the slot plays. A silent effect is a stop.
- **`RumbleEffect::dual(strong, weak, duration)`** and `::uniform(strength,
  duration)`, strengths clamped to `0.0..=1.0`. Durations are a `Duration`, at
  most `MAX_RUMBLE_DURATION` (5 s, Chromium's limit for `playEffect`), the same on
  every host. The engine has no fixed tick, so a game counting steps converts.
- **Slots, not players**, as for the rest of raw pad input; a game finds a
  player's pads through `InputBindings::controller_player`.
- **`ControllerSnapshot::has_rumble`** says whether the host can rumble the pad
  in a slot. Requests for any other slot are ignored.
- Hosts, through `engine_core::host::rumble`, which also holds the unit
  conversions and `HeldRumble` for hosts without durations:
  - Desktop: gilrs force feedback. Two effects per pad, one per motor, made on
    its first rumble; a request sets their gain and play time. gilrs plays them on
    Linux (evdev) and Windows (Windows.Gaming.Input), in 50 ms ticks, and has
    none on macOS or the BSDs.
  - Android: the pad's own `InputDevice.getVibrator()` through JNI, which needs
    no permission. `VibrationEffect.createOneShot` at the stronger motor's level
    from API 26, `vibrate(ms)` below it. Before Android 12 the system ignores the
    level. A pad without a vibrator does not rumble, and the phone's own vibrator
    is never used: it shakes the player's hands for a pad they are not holding.
  - Browsers: `vibrationActuator.playEffect("dual-rumble", …)`, bound by hand as
    web-sys only has it unstable, and `reset()` to stop. Firefox has none.
  - Libretro: the frontend's rumble interface, which sets levels with no
    duration, so `HeldRumble` ends each rumble on the frame clock and calls the
    frontend only when levels change, as SDL does. Every enabled port reports
    rumble when the interface exists.
  - iOS: nothing; it has no controllers yet.

Rejected: a `HostEffect` variant (a queue that grows with replayed steps, and the
native host copies effects into a new list each frame); adding intensities like
Bevy (a game expecting replacement would get stronger rumble the more it asks);
one gilrs effect per request like Bevy (allocates per request); the phone's
vibrator as a fallback on Android (Godot and SDL keep it separate).

## Consequences

- A game rumbles in one line, the same on every host, and the frame loop stays
  allocation-free. Asking every frame restarts the effect each time.
- Only the controller slot is named; rumbling a player is a loop the game writes.
- Desktop rumbles start within 50 ms and last up to 100 ms longer than asked, and
  gilrs ignores a motor below 0.05. Android before 12 cannot vary strength, and no
  Android version drives two motors apart yet. A paused libretro core leaves the
  motors where they were until it runs; RetroArch stops them when its menu opens.
- **Nobody has felt it**: every host compiled and the pure parts are unit-tested,
  but no pad with motors has been tried on any host. Follow-ups, including that
  evidence, Android 12's two motors, iOS and macOS, are under "Rumble Follow-ups"
  in `spec/backlog.md`.
