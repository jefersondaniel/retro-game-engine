# 0036. Input: shared collector, ordered events, raw devices, and runtime bindings

- Status: Accepted
- Date: 2026-10-31
- Supersedes: [0016](0016-portable-input.md)

## Context

ADR 0016 sampled devices as levels once per frame, mapped them inside each
host, and fixed bindings at startup. Fighting games and other timing-heavy
games lost taps shorter than a frame and the order of presses within one,
could not offer a controls screen ("press a key"), and could not move a pad to
another player. Each host also carried its own copy of the keyboard mapping.

## Decision

- **One collector.** Hosts translate platform devices into raw transitions for
  `engine_core::host::input::HostInput`: keys with a timestamp, controller
  frames per slot in the W3C standard layout (16 `ControllerButton`s, two
  sticks with Y down), connections, and host-only system keys. Once per frame
  it replays them in time order and writes `SampledInputs`. Mapping, edges,
  and focus-loss rules live there, not in hosts.
- **Three layers on `ctx.input`.** Portable `PlayerButton`/`SystemButton`
  controls and named actions stay the main path. Raw `keyboard()` (every
  `KeyboardKey`) and `controllers()` (every `ControllerSlot`, up to
  `MAX_CONTROLLERS`, with name and sticks) are an explicit opt-in.
- **Events in two lists, one per level.** `control_events()` (`ControlEvent`:
  `Player`/`System`, after bindings) is what gameplay reads;
  `device_events()` (`DeviceEvent`: `Key`, `ControllerButton`,
  `ControllerConnected`, before bindings) is what controls screens read. A
  single mixed list made every caller filter out the level it did not want,
  and its generic name hid which level it held. Both lists share a run-wide
  sequence, with a device event numbered just before the control events it
  caused, so merging by sequence restores the true order; each has a host
  time on `sample_time()`'s clock, at most `MAX_INPUT_EVENTS` entries per
  frame, and its own overflow flag.
- **Edges keep taps.** `ButtonState::pressed`/`released` mean "since the
  previous frame", so a sub-frame tap reads pressed and released while up.
- **Runtime bindings.** `ctx.input_bindings: &mut InputBindings` owns the
  keyboard bindings (`InputConfig` supplies the defaults, same limits) and
  the slot-to-player assignment (slot N drives player N by default). Changes
  apply at the next sample; keys and pads held across a change are ignored
  until released. `ctx.input` stays a shared borrow so player snapshots can
  live across `&mut ctx` calls.
- **The game owns persistence.** There is no engine binding file format;
  games save `KeyboardKey::code` names through `ctx.storage`.
- The default controller mapping (South→A, East→B, West→X, North→Y, L1→C,
  R1→Z, Start/Select, d-pad and left stick at 0.35) and the focus-loss rule
  (release everything, ignore pads held through it until released) are
  unchanged. Slots are never compacted; a freed native slot is refilled.
- Browser pages keep bound keys from the browser always, and unbound keys
  unless Ctrl/Alt/Meta is held or the key is Tab or F1–F12.
- `ctx.input.capabilities()` (`InputCapabilities`) tells games whether the
  host has a keyboard and whether it remaps controls itself. Libretro has no
  keyboard and its frontend remaps, so its RetroPad L3 and R3 (any port) are
  also `SystemButton::Back` and `Menu`, named in the input descriptors.

## Consequences

- Reporting what happened between frames adds no engine tick; fixed-tick
  buffering, replay, and netplay stay game or helper concerns (principles).
- Polling hosts give no sub-frame data: browser pads are stamped with
  `Gamepad.timestamp`, libretro with frame time.
- `FrameContext` gains a field and `InputSource`/`HostControllerInput` are
  gone; custom hosts construct `HostInput` and `InputBindings`.
- Analog trigger values, non-standard browser pads, libretro keyboard, text input, and haptics remain backlog items.
- Per-device Android pads came later, in [ADR 0054](0054-android-input-without-winit.md).
