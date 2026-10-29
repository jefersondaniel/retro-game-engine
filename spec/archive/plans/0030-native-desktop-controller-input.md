---
id: 0030
title: Native desktop controller input
layer: host-runner
locked_decisions:
  - "Native controller dependency: add gilrs as a desktop-only engine-native dependency instead of hand-rolling per-OS controller APIs"
  - "Native controller mapping scope: map gilrs standard physical controls through engine_core::host::controller with no new game-facing binding API"
  - "Native controller slot policy: map gilrs gamepad ids to stable PlayerId slots without compaction during connect/disconnect"
  - "Native lifecycle policy: clear held controller state on desktop focus loss so release edges match keyboard and browser gamepad behavior"
---

# Native desktop controller input

## Context

The production desktop goal requires gamepad/controller support where the engine exposes portable controller mappings. Plan `0028` made native desktop keyboard and pointer input visible, but explicitly left gamepad/controller support as backlog work. Plan `0022` already added the shared host-facing controller seam in `engine_core::host::controller` and the guide now describes a cross-host controller mapping contract: host runners translate physical controller state into portable `PlayerButton` snapshots while game code continues to read `ctx.input.players()` and optional actions (guide §4 Inputs).

This plan consumes the native desktop portion of the backlog item **Gamepad and Libretro Controller Mapping** while preserving mobile/libretro controller work, haptics, persisted profiles, and game-declarable gamepad bindings as deferred scope. Reference input: `spec/references/macroquad.md` §8.9 notes that native gamepad support needs either per-platform APIs or a wrapper such as `gilrs`; `gilrs` `0.11.2` exposes `Gilrs::next_event()`, cached `gamepads()` state, `Button::{South,East,North,West,LeftTrigger,RightTrigger,Select,Start,DPad*}`, and `Axis::{LeftStickX,LeftStickY}`; `spec/references/libretro.md` §7 keeps libretro RetroPad as a later sibling adapter with port-index semantics rather than a desktop dependency.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Native controller dependency: add gilrs as a desktop-only engine-native dependency instead of hand-rolling per-OS controller APIs | Use `gilrs = "0.11.2"` in the native desktop dependency section | `gilrs` gives one MIT/Apache host-local controller API for Windows/macOS/Linux and matches the physical vocabulary already used by the shared controller mapper. |
| 2 | Native controller mapping scope: map gilrs standard physical controls through `engine_core::host::controller` with no new game-facing binding API | Reuse the shared host-controller mapper only | Native controller input should become another host adapter for existing `PlayerButton` semantics, not a new public binding surface. |
| 3 | Native controller slot policy: map gilrs gamepad ids to stable `PlayerId` slots without compaction during connect/disconnect | Stable first-seen native slots with no compaction | This preserves player identity across connect/disconnect and matches the browser/libretro port-index direction from plan `0022`. |
| 4 | Native lifecycle policy: clear held controller state on desktop focus loss so release edges match keyboard and browser gamepad behavior | Invalidate held controller state on focus loss | One-release-edge behavior prevents stuck controls and keeps desktop lifecycle semantics aligned with browser gamepads and native keyboard focus loss. |

Recommended defaults for the gate:

- Decision 1: use `gilrs = "0.11.2"` as an `engine-native` desktop-only dependency. It covers Windows/macOS/Linux through one host-local API, has MIT/Apache licensing, and matches the physical vocabulary already used by the shared controller seam. Android/mobile remains out of scope because the dependency is target-gated to native desktop cfgs.
- Decision 2: do not add `GamepadBinding`, public device ids, labels, haptics, or prelude exports in this slice. Native translates `gilrs` buttons/axes into `HostControllerFrame`, then the existing core mapper produces the same `PlayerButton::{A,B,C,X,Y,Z,Start,Select}` semantics as browser standard gamepads.
- Decision 3: assign connected gilrs gamepads to stable zero-based native slots in first-seen order, reusing a disconnected device's previous slot when gilrs reuses its id, and never compact higher slots down while the runtime is alive. Missing slots remain default-up so player identity is stable.
- Decision 4: on `WindowEvent::Focused(false)`, invalidate controller state through `HostControllerInput::invalidate_current()` just like browser blur behavior. The next sample emits one release edge for held controller controls and suppresses still-held raw controls until released.

## Proposed Approach

- Add `gilrs = "0.11.2"` to `crates/engine-native/Cargo.toml` inside the existing desktop target-gated dependency section. Keep it out of workspace-wide dependencies unless another host needs it later, and do not add it to `engine-core`, `engine`, examples, wasm, mobile, or libretro.
- Split `crates/engine-native/src/desktop/input.rs` before adding controller behavior, applying `spec/patterns/split-large-source-files.md`:
  - `input/mod.rs` keeps the `NativeInput` facade, `InputSource` impl, and `sample_into_for_viewport` orchestration.
  - `input/keyboard.rs` owns winit `KeyCode` to `KeyboardKey` translation and configured keyboard aggregation helpers.
  - `input/pointer.rs` owns pointer state and viewport projection.
  - `input/controller.rs` owns the gilrs adapter, native slot assignment, `HostControllerFrame` construction, and controller tests.
  Each new non-trivial file starts with a `//!` orientation comment naming whether its API is host-facing or internal.
- Refactor the existing keyboard/player aggregation so controller and keyboard states are ORed before `ButtonState::from_down_transition`. The raw native snapshot should be down when either a configured keyboard binding or a mapped controller control is down; named actions continue to be resolved by the existing `InputResolver`.
- Add a `NativeControllerInput` that owns `gilrs::Gilrs`, `HostControllerInput`, a bounded `GamepadId -> HostControllerSlot` assignment table, and small diagnostic flags. Construction calls `Gilrs::new()` and returns an actionable native startup error if the backend cannot initialize; this is a production desktop subsystem, not a silent no-op. If review shows that some CI/headless environments cannot initialize gilrs without devices, keep startup successful when gilrs initializes with zero connected gamepads, but fail only actual backend initialization errors.
- In each native frame, call `gilrs.next_event()` in a bounded drain loop before reading cached gamepad state. The loop must not block and should cap events per frame, recording a diagnostic if the cap is hit so a faulty device cannot monopolize frame time. Then call `controller.begin_frame()`, translate every connected assigned gamepad into `HostControllerFrame`, call `set_slot_frame`, and expose `current_down` / `previous_down` to the native input aggregator. Call `advance_frame()` after the raw snapshot is written.
- Map gilrs controls explicitly:
  - `Button::South -> HostControllerButton::South`, `East -> East`, `West -> West`, `North -> North`
  - `Button::LeftTrigger -> LeftShoulder`, `RightTrigger -> RightShoulder`
  - `Button::Select -> Select`, `Start -> Start`
  - `Button::DPadUp/Down/Left/Right -> DpadUp/Down/Left/Right`
  - `Axis::LeftStickX -> LeftX`, `Axis::LeftStickY -> LeftY`
  Leave secondary triggers, right stick, thumb clicks, mode, rumble/haptics, device labels, and user-selectable mappings out of scope. Those stay in **User-Rebindable Input Configuration** or future host-specific controller-profile work.
- Preserve current keyboard/pointer behavior. Winit keyboard handling remains configured-only with no implicit gameplay keys. Pointer projection still uses `project_presentation_pointer` and produces inside-only logical coordinates.
- Update `spec/backlog.md` so **Gamepad and Libretro Controller Mapping** says native desktop controller input is consumed by plan `0030`, while mobile/libretro adapters, haptics, game-declarable gamepad bindings, persisted profiles, and host-specific controller configuration remain open.
- Update docs that describe native desktop support. `examples/README.md` should mention that native controller input follows the same automatic standard controller mapping as browser gamepads for supported desktop devices, while runtime rebinding and haptics remain out of scope.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-native`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --target wasm32-unknown-unknown --workspace`
- `cargo check -p clear-color --features libretro`
- `cargo check -p platform-scene --features native`
- Native unit tests for controller mapping using a fake/synthetic gilrs-state adapter or pure helper: South/East/West/North/shoulders map to `A/B/X/Y/C/Z`, dpad and left stick both drive directions through the shared core deadzone, start/select map to player controls, multiple devices map to stable player slots, disconnect produces one release edge and no compaction, and focus loss invalidation emits one release edge then suppresses held controls until raw release.
- Native input aggregation tests proving keyboard and controller sources OR together for the same `PlayerButton` without early release when one source remains held.
- Dependency isolation checks: inspect `cargo tree -p clear-color --features libretro` and wasm checks to confirm `gilrs` and `gilrs-core` do not appear outside native desktop builds; inspect `cargo tree -p platform-scene --features native` to confirm the dependency is native-only through `engine-native`.
- Manual or automated hardware smoke when available: run `cargo run -p platform-scene --features native`, move the character with a connected standard controller's left stick/dpad, jump with South/A, and toggle the audio pause action with East/B according to the existing example bindings. If no display or controller is available in the current environment, record that real-device controller smoke is `not available` and rely on deterministic mapper/input tests plus compile checks.
- Source inspection confirms `engine-native` owns `gilrs` handles and diagnostics, `engine-core::host::controller` remains backend-agnostic, public game APIs and examples remain platform-neutral, and mobile/libretro controller behavior remains tracked rather than claimed.
