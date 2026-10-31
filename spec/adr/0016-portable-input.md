# 0016. Portable player input and controller mapping

- Status: Superseded by [0036](0036-input-events-raw-devices-and-runtime-bindings.md)
- Date: 2026-10-29
- Origin: [0003](../archive/plans/0003-portable-input-wasm.md), [0019](../archive/plans/0019-six-button-fighter-input.md), [0022](../archive/plans/0022-browser-gamepad-input.md), [0026](../archive/plans/0026-wasm-runtime-polish.md), [0030](../archive/plans/0030-native-desktop-controller-input.md), [0036.03](../archive/plans/0036.03-libretro-host.md)

## Context

The engine targets arcade and fighting games across keyboards, browser
gamepads, desktop controllers, and RetroPad. Game code should read player
buttons, not devices.

## Decision

- Hosts sample raw devices into read-only portable snapshots on `ctx.input`.
  Games read per-player `PlayerButton`s (`A B C X Y Z Start Select` plus
  directions) through `PlayerId` (`p1()`…). The pointer is in logical
  coordinates ([0011](0011-logical-viewport-and-coordinates.md)).
- `InputConfig` on `GameConfig` declares the player count, keyboard bindings
  (`KeyboardKey` to portable control, with no implicit layout), and optional
  named `ActionBinding`s. It is validated at startup. Limits:
  `MAX_PLAYERS = 16`, `MAX_ACTIONS = 64`, and 256 keyboard and 256 action
  bindings.
- Controllers go through the shared `engine_core::host::controller` mapper:
  South→A, East→B, West→X, North→Y, L1→C, R1→Z, plus Select/Start, d-pad, and
  left stick with a 0.35 deadzone. Host slot or port N maps to
  `PlayerId::from_index(N)`, and slots are never compacted on disconnect.
- On focus loss or tab hide, held input is released and `dt` is reset. The
  game is not paused automatically.
- Host write access to snapshots uses explicitly named host-only APIs that
  are left out of the prelude.

## Consequences

- One input vocabulary on every host. Rebinding UIs, game-declared gamepad
  bindings, text input, and multi-touch are backlog items.
