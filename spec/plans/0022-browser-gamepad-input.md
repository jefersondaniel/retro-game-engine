---
id: 0022
title: Portable gamepad architecture and browser adapter
layer: framework
locked_decisions:
  - "Shared controller seam and host-facing API shape: doc-hidden engine_core::host::controller mapper plus browser adapter now vs wasm-local mapping"
  - "Controller-to-PlayerId assignment policy: host port/index order without compaction vs explicit pairing state"
  - "Default standard-controller mapping and deadzone policy: physical buttons/normalized axes to PlayerButton A/B/C/X/Y/Z/Start/Select and directions"
  - "Implementation scope: browser runtime support now, with libretro/native/mobile adapters and game-declarable gamepad bindings deferred"
---

# Portable gamepad architecture and browser adapter

## Context

Browser keyboard and pointer input already work on the wasm host; gamepads do not. A fighting-style
game is keyboard-playable but is much more natural on a gamepad, so this slice wires the Browser
Gamepad API into the existing six-button player vocabulary while avoiding a browser-only mapping
dead end. The input pipeline is already shaped for this: host `InputSource::sample_into` fills raw
snapshots, then engine-core's `InputResolver` resolves named actions (`crates/engine-core/src/input/resolver.rs:58-83`).
Gamepad state must be combined into the per-player `PlayerInputSnapshot` before edge computation so
both direct reads (`ctx.input.players().p1().a()`) and named actions keep identical semantics.

The six-button vocabulary and dynamic player slots come from plan `0019`, which explicitly left host
gamepad sampling for a later slice and recorded the constraint that physical controls must resolve
into declared `PlayerId` slots and `PlayerButton::{A,B,C,X,Y,Z,Start,Select}` without same-name
assumptions (`spec/plans/0019-six-button-fighter-input.md:25-29`, `:111`). The browser W3C
`"standard"` gamepad layout, libretro RetroPad, and future desktop controller APIs all expose
different physical names or indices. This plan therefore adds one shared host-facing controller seam
in `engine-core`, then implements the browser adapter as the first user of that seam. Future
libretro and desktop adapters should translate their platform controls into the same standard
host-controller frame instead of duplicating edge and fighter-button mapping logic.

Guide background: host runners own input mapping (`spec/references/game-engine-guide.md:1532-1544`),
the per-frame input source samples into `SampledInputs` (`spec/references/game-engine-guide.md:2378-2385`),
and game code sees portable player buttons rather than platform device details (`:2388-2417`).
Constitution section 8 (host owns input sampling, no game platform `cfg`s), section 3 (single-threaded
game frame), and section 2 (no new `Game` callback) govern this plan. No game-facing binding API is
added in this slice; the new controller types are host-facing implementation helpers.

Reference research: the W3C Gamepad Working Draft (10 July 2025, sections 7, 12.1, and 14) defines
`getGamepads()` as a sparse `sequence<Gamepad?>`, keeps browser gamepads index-addressed, uses
`mapping == "standard"`, and assigns standard buttons/axes by physical position (buttons 0-3 are
South/East/West/North, 4-5 shoulders, 8-9 Select/Start, 12-15 dpad, axes 0/1 left stick). It also
allows empty lists before user interaction, inactive documents, and `SecurityError` when policy denies
the API. `libretro-core-rs` commit `05b97cae83b2fa8fabbcb63381718d1e455e2de8` exposes per-port
`Runtime::poll_input`, `joypad_pressed`, and `joypad_buttons` (`crates/libretro-core/src/lib.rs:1695-1727`),
with RetroPad button order `B,Y,Select,Start,Up,Down,Left,Right,A,X,L,R,...`
(`crates/libretro-core/src/input.rs:1132-1149`) and descriptor helpers
(`crates/libretro-core/src/input.rs:889-926`). `gilrs` commit
`07e286e24b046cf39e5c367daa2770b805a64692` uses a similar physical vocabulary
(`Button::{South,East,North,West,...}`, `Axis::{LeftStickX,LeftStickY,...}` in
`gilrs/src/ev/mod.rs:117-145,211-220`) with event polling and retained state. Macroquad/miniquad
references (`macroquad` commit `44afa9d199b22d1dd58fc3a287977a695b61680e`, `miniquad` commit
`5df0c6be6b1b8013c05490312d6ce411d4669e17`) confirm frame-edge input precedent but no gamepad support
(`spec/references/macroquad.md:1062-1068`). These references support a shared physical host-controller
frame, sparse index/port assignment, and explicit browser/RetroPad/desktop adapters rather than copying
platform names into game-facing `PlayerButton`s.

Backlog: this plan consumes the browser-gamepad portion of **Gamepad and Libretro Controller Mapping**
and narrows that entry by adding a reusable controller-mapping seam for future libretro/native/mobile
runtime adapters. Libretro RetroPad polling/descriptors, desktop gamepad dependencies, mobile virtual
or physical controller input, haptics, and browser/non-browser runtime rebinding remain deferred.
Game-declarable `GamepadBinding` is folded into **User-Rebindable Input Configuration** rather than
introduced now, because a binding format should be designed once at least two runtime adapters exist.
Roadmap note: this deliberately pulls browser gamepad support ahead of the older roadmap preference to
finish every wasm-runtime-basics polish item first (`spec/roadmap.md:34-46`) because the user now wants
the controller architecture shaped before more host input work, and the plan still keeps sibling host
runtime adapters deferred rather than widening the implementation slice.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Shared controller seam and host-facing API shape: doc-hidden `engine_core::host::controller` mapper plus browser adapter now vs wasm-local mapping | Host module: add doc-hidden `engine_core::host::controller` with the minimal `HostController*` surface; browser uses it now, future libretro/desktop reuse it | Gives the browser implementation the same seam future host runners need while keeping host plumbing out of game-facing root/prelude APIs. |
| 2 | Controller-to-`PlayerId` assignment policy: host port/index order without compaction vs explicit pairing state | Index order: host slot/port/index N maps to `PlayerId::from_index(N)`, sparse slots skip without compaction | Matches W3C sparse gamepad arrays and libretro port semantics while preserving player identity across connect/disconnect. |
| 3 | Default standard-controller mapping and deadzone policy: physical buttons/normalized axes -> `PlayerButton` A/B/C/X/Y/Z/Start/Select + directions | Physical arcade map: South->A, East->B, West->X, North->Y, L1->C, R1->Z, Select/Start, dpad, left stick deadzone 0.35 | Keeps portable fighter labels distinct from browser/RetroPad/desktop physical labels and locks deterministic cross-host stick behavior. |
| 4 | Implementation scope: browser runtime support now, with libretro/native/mobile adapters and game-declarable gamepad bindings deferred | Browser now: implement shared mapper and browser standard gamepads; defer libretro/native/mobile adapters, descriptors, haptics, and game-declarable bindings | Solves the immediate browser gamepad need while shaping the architecture for future ports without taking on unfinished host runtimes. |

Recommended defaults for the gate:

- Decision 1: add a shared, pure, host-facing controller module at
  `engine_core::host::controller` and use it from the browser adapter now. The module is `#[doc(hidden)]`,
  is not root-exported as `engine::HostControllerFrame`, and is not added to `engine::prelude`. Its
  minimal public host-facing surface is `HostControllerSlot`, `HostControllerButton`,
  `HostControllerAxis`, `HostControllerFrame::{clear,set_button,set_normalized_axis}`, and
  `HostControllerInput::{new,begin_frame,set_slot_frame,current_down,previous_down,invalidate_current,advance_frame}`.
  This changes the layer to `framework`, but prevents the browser implementation from baking in
  assumptions that libretro or desktop adapters would have to unwind later.
- Decision 2: map host slot N directly to `PlayerId::from_index(N)`, skip null/unavailable slots, and
  never compact later connected controllers into earlier player slots. This matches libretro's port
  model and keeps identity stable across connect/disconnect.
- Decision 3: use a standard physical controller vocabulary before mapping to arcade/fighter labels:
  South -> `A`, East -> `B`, West -> `X`, North -> `Y`, L1 -> `C`, R1 -> `Z`, Select -> `Select`,
  Start -> `Start`, dpad -> directions, and left-stick axes 0/1 -> directions with a fixed deadzone
  of `0.35` using normalized axis values in `[-1.0, 1.0]`, clamped to that range, with non-finite values
  treated as `0.0`, and thresholds `axis < -deadzone` / `axis > deadzone`. Browser W3C standard pads translate
  button indices to that vocabulary; future libretro translates RetroPad `B/A/Y/X/L/R` to
  `South/East/West/North/L1/R1` explicitly before using the same mapper.
- Decision 4: implement the shared mapper plus browser runtime support now; update backlog and guide
  text for the future libretro/native/mobile adapters, libretro descriptors, haptics, and
  game-declarable `GamepadBinding`.

## Proposed Approach

In `crates/engine-core/src/host/controller.rs`:

- Add a non-trivial module with a `//!` orientation comment explaining that this is a host-facing,
  platform-neutral controller mapper. It is not a game-facing binding API and should not be exported
  from `engine` root or `engine::prelude`.
- Wire it from `crates/engine-core/src/host.rs` as `#[doc(hidden)] pub mod controller;`. Host crates
  import it through `engine_core::host::controller`, not through root `pub use` re-exports. Do not add
  these types to `crates/engine-core/src/lib.rs` root exports or `crates/engine/src/lib.rs` prelude.
- Add `HostControllerSlot` as a small zero-based host port/index newtype with `from_index` and `index`.
  The mapper converts `HostControllerSlot::from_index(n)` to `PlayerId::from_index(n)` only after bounds
  checks against the validated player count, so tests and host code do not pass ambiguous bare `usize`
  player slots.
- Add host-facing physical vocabulary types, with names that avoid implying game-facing labels:
  `HostControllerButton::{South, East, West, North, LeftShoulder, RightShoulder, Select, Start,
  DpadUp, DpadDown, DpadLeft, DpadRight}` and `HostControllerAxis::{LeftX, LeftY}`.
- Add `HostControllerFrame` as a fixed-size, copyable frame of current physical button booleans and
  normalized axes. Because the type lives under a host-only namespace, its method names are concise:
  `set_button`, `set_normalized_axis`, and `clear`. `set_normalized_axis` clamps values to `[-1.0, 1.0]`
  and treats NaN/infinite values as `0.0`; the frame performs no allocation.
- Add `HostControllerInput`, initialized from `ValidatedInputConfig`, that stores current and previous
  portable player-button down arrays sized to the configured player count. It maps each per-slot
  `HostControllerFrame` into `PlayerButton` down booleans using the approved default table, applies the
  deadzone to `LeftX/LeftY`, and exposes `current_down(player, button)` and `previous_down(player,
  button)` for host samplers.
- Define the exact host lifecycle. `begin_frame()` clears current raw/current mapped slot state. Hosts
  then call `set_slot_frame(slot, frame)` for each available controller slot; suppression masks are
  evaluated while mapping that newly supplied raw frame and are retired only after the raw control is
  observed up. Snapshot aggregation reads `previous_down` and `current_down`, and `advance_frame()`
  copies current to previous after snapshots are written. Missing, null, or non-standard slots therefore
  naturally produce one release edge and then stay up.
- Preserve edge correctness under blur/visibility invalidation: `invalidate_current()` clears current
  controller state and records an `ignore_until_released` mask for controls that were down. While that
  mask is active, a still-held physical button/axis is forced up until the raw control is observed up,
  so blur while holding a controller emits one release edge instead of immediately re-polling as down.
  Do not clear `previous_down` during blur or disconnect.
- Keep the module independent from `web-sys`, `libretro-core-rs`, `gilrs`, `winit`, or any desktop
  controller crate. Browser/libretro/desktop adapters translate platform-specific devices into
  `HostControllerFrame` at their host boundary.

In `crates/engine-wasm/src/input/gamepad.rs`:

- Add a browser adapter module with a `//!` comment describing the boundary: it polls browser gamepads,
  accepts only W3C `mapping() == "standard"` pads in this slice, fills `HostControllerFrame` scratch
  values, and leaves shared mapping/edge state to `engine-core`.
- Add a production poll helper, `poll_gamepads_for_frame`, that touches `web-sys` only at the browser edge. It reads
  `navigator.getGamepads()` once per frame, loops only over
  `0..min(player_count, gamepads.length(), MAX_PLAYERS)`, skips null slots, skips non-standard pads,
  and never compacts indices. It writes `HostControllerFrame` values through `HostControllerSlot`.
  Browser standard buttons use `GamepadButton::pressed`; axes use the normalized values reported by the
  API. Empty pre-gesture lists are treated as no connected pads, while `SecurityError`/policy denial gets
  its own retained diagnostic state.
- Keep the Rust-owned hot path allocation-free after initialization: no `Vec<Gamepad>`, no `.iter()`,
  no `Array::from`, no `to_vec`, no `collect`, and no per-button owned conversion. Use bounded indexed
  reads into a reusable `HostControllerFrame` scratch value and retained `HostControllerInput` storage.
  Browser-internal allocations from `getGamepads()` and JS wrapper churn are treated as unavoidable
  host behavior and must be checked in the manual smoke profile.
- Add retained diagnostic state for missing/throwing `getGamepads()`, denied API access, and non-standard
  pads. Log once per condition or on a documented transition, not every frame; repeated failures must
  not allocate or spam the console.
- `crates/engine-wasm/Cargo.toml`: add web-sys features `Gamepad`, `GamepadButton`, `Navigator`, and
  `GamepadMappingType`. `js-sys` is already available for indexed array access. These features remain
  confined to `engine-wasm`.

In `crates/engine-wasm/src/input.rs` and `input/keyboard.rs`:

- Update the module `//!` comment in `input.rs` to mention DOM keyboard events, pointer events, and
  polled browser gamepads.
- Add `gamepad: HostControllerInput` plus any browser diagnostic state to `BrowserInputState`.
- Add a raw-down seam for keyboard aggregation, mirroring the controller seam: expose current and
  previous down booleans for a `PortableControl` or for `(PlayerId, PlayerButton)` without first
  constructing `ButtonState`.
- In `BrowserInputState::sample_into` (`crates/engine-wasm/src/input.rs:255-306` today), run the
  controller lifecycle in this order: `gamepad.begin_frame()`, `poll_gamepads_for_frame(...)`,
  `write_player_snapshots_from_current_inputs(...)`, then `gamepad.advance_frame()` after snapshots are
  written. For each player button, compute
  one `ButtonState::from_down_transition(prev_keyboard || prev_gamepad, current_keyboard || current_gamepad)`.
  Do not OR two already-computed `ButtonState`s.
- Keep system buttons keyboard-only in this slice. Gamepad `Start` and `Select` are player-owned
  controls, matching plan `0019`; they do not recreate global `SystemButton::Start`.
- In `invalidate_held_inputs` (`crates/engine-wasm/src/input.rs:320-327` today), clear current keyboard,
  pointer, and gamepad down state while preserving previous keyboard/gamepad state until the next sample
  emits one release edge. For gamepads, call the suppression-aware `invalidate_current()` so a still-held
  controller does not get re-polled as down on the release frame.
- Split browser polling from aggregation as production structure, not only as `#[cfg(test)]` plumbing:
  `poll_gamepads_for_frame` lives in `input/gamepad.rs`, while a clearly named aggregation helper such as
  `write_player_snapshots_from_current_inputs` lives in `input.rs`. Native tests inject synthetic
  `HostControllerFrame` values by bypassing only the browser poll helper and still exercise the same
  aggregation writer.

Future adapter notes that this implementation must preserve:

- Libretro adapter (deferred): `retro_run` should call `runtime.poll_input()` once, then translate each
  configured port into `HostControllerFrame`. The explicit RetroPad translation is `B -> South`,
  `A -> East`, `Y -> West`, `X -> North`, `L -> LeftShoulder`, `R -> RightShoulder`, `Select -> Select`,
  `Start -> Start`, and RetroPad dpad -> dpad. Input descriptors should be generated from the effective
  configured player count and the same mapping labels when the libretro runtime is implemented.
- Desktop adapter (deferred): future `gilrs`, `winit`, SDL, or platform-native controller support should
  normalize recognized controller layouts into `HostControllerFrame` and reuse `HostControllerInput` for
  edge state. Choosing a desktop controller dependency remains a locked decision in its own plan.
- Mobile adapter (deferred): physical controllers or virtual controls should feed the same frame shape;
  touch/virtual-control policy remains separate from this plan.

Source organization and tests:

- Apply `spec/patterns/split-large-source-files.md`: keep `input.rs` as the browser event/poll facade,
  keep pure keyboard state in `input/keyboard.rs`, put browser-specific gamepad polling in
  `input/gamepad.rs`, and put shared mapping/edge state in `engine-core/src/host/controller.rs`.
- Move the browser sampler's `PLAYER_BUTTONS` list out of `input/keyboard.rs` into the `input.rs` facade
  or a tiny shared private module. Do not add a public `PlayerButton::ALL` in this plan.
- Split the current wasm test grab bag while adding gamepad coverage. Prefer `input/tests/mod.rs` with
  `keyboard.rs`, `pointer.rs`, and `gamepad.rs`, or at minimum group nested `mod keyboard`, `mod pointer`,
  and `mod gamepad` sections with shared helpers at the top.
- Add engine-core controller tests for the default mapping table, deadzone threshold semantics, dpad plus
  left-stick direction merge, stable index-to-player mapping, out-of-range player slots defaulting up,
  lifecycle ordering (`begin_frame` -> `set_slot_frame` -> aggregate -> `advance_frame`), missing slot and
  non-standard replacement release behavior, blur suppression while the raw control remains held,
  invalidation producing exactly one release edge, and no allocations after warmup for representative and
  maximum-valid player counts.
- Add wasm tests using synthetic frames for browser standard button indices, null/sparse/excess slots,
  non-standard pads ignored, key+pad aggregate edge correctness, held keyboard plus newly pressed pad
  not firing a spurious edge, held pad plus blur/disconnect producing one release edge, and repeated
  diagnostic conditions not emitting unbounded logs. Include empty pre-gesture `getGamepads()` behavior
  and a distinct denied/throwing API diagnostic case.

Docs and backlog:

- Update `spec/references/game-engine-guide.md` input prose around `:2413-2455` so browser gamepads are
  no longer listed as wholly deferred, and so future host runners are expected to translate controller
  devices into the shared host controller frame before `SampledInputs` reaches game code.
- Keep guide and example prose game-facing: game code still declares keyboard defaults with
  `InputConfig`, may use optional `ActionBinding`, and reads `ctx.input.players()`; browser standard
  gamepads are host-mapped automatically. Do not teach `HostControllerFrame`, `HostControllerButton`, or
  other host-controller internals in game examples.
- Update `spec/backlog.md` entry **Gamepad and Libretro Controller Mapping** so its source includes plan
  `0022`, its deferred scope says browser standard gamepad support is covered while libretro/native/mobile
  runtime adapters remain open, and its notes cite the shared host-controller seam plus explicit RetroPad
  translation expectations.
- Update `spec/backlog.md` entry **User-Rebindable Input Configuration** so game-declarable gamepad
  bindings, persisted controller profiles, localized labels, and host-specific controller configuration
  remain deferred.

Out of scope:

- Implementing libretro, native desktop, or mobile runtime controller adapters in this slice.
- Adding a desktop controller dependency such as `gilrs`, SDL, or platform-native APIs.
- Libretro input descriptors/controller-info calls, beyond documenting the future mapping expectations.
- Haptics/rumble, analog trigger pressure, right-stick input, multiple controller devices per player,
  explicit pairing UI, runtime rebinding UI, persisted controller profiles, and game-declarable
  `GamepadBinding`.
- A two-player example; multi-controller assignment is covered by unit tests until a local multiplayer
  example exists.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core` for the shared controller mapper, including default mapping, deadzone
  semantics, dpad/axis merge, invalidation/release-edge behavior, and allocation-count tests for retained
  `HostControllerInput` paths after warmup.
- `cargo test -p engine-wasm` for browser adapter pure tests, synthetic standard gamepad frames, sparse
  and excess slots, non-standard pad handling, key+pad aggregate edge behavior, release on blur/disconnect,
  diagnostic throttling, and no Rust allocation after warmup in the synthetic retained host path.
- `cargo test --workspace`
- Compile seams: `cargo check -p engine-native`, `cargo check -p engine-mobile`, `cargo check -p engine-libretro`,
  and `cargo check --workspace --features libretro` to confirm the shared controller helper compiles for
  sibling hosts without pulling in browser APIs.
- If Android or iOS Rust targets are installed locally, also run a representative target-specific mobile
  check such as `cargo check -p engine --target aarch64-linux-android`; otherwise record that mobile was
  checked as a package/API seam only because the target toolchain was unavailable.
- Wasm compile gate: `cargo build -p engine-wasm --target wasm32-unknown-unknown` and
  `cargo check --target wasm32-unknown-unknown -p platform-scene`.
- Inspect `crates/engine-core/src/lib.rs` and `crates/engine/src/lib.rs` to confirm host-facing controller
  helper types are reachable only through `engine_core::host::controller` / `engine::host::controller`,
  are not root-exported as `engine::HostControllerFrame`, and are not exported from `engine::prelude`.
- Inspect `spec/references/game-engine-guide.md` and `spec/backlog.md` changes to confirm browser gamepad
  support, future libretro/native/mobile adapter scope, and game-declarable gamepad binding deferral are
  documented without contradicting the constitution.
- Manual wasm smoke (browser- and hardware-dependent; record as such): build `platform-scene` to wasm,
  run `wasm-bindgen`, and serve it with the same shared shell pattern documented in
  `examples/wasm/README.md`:

  ```bash
  cargo build --target wasm32-unknown-unknown -p platform-scene
  wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/platform_scene.wasm
  python3 -m http.server 3000 --bind 0.0.0.0 --directory .
  ```

  Open `http://localhost:3000/examples/wasm/`, connect a standard gamepad, confirm it drives both the direct
  `players().p1()` path and action path, confirm a second-index pad maps to the matching declared player
  slot rather than being compacted to P1, disconnect/blur while holding a pad button and confirm one
  release edge, and record browser performance/memory observations under sustained held input. Browser
  profiling should note unavoidable JS-side Gamepad API allocation/wrapper behavior separately from Rust
  heap allocation.

## Gate Notes

Replanned and re-gated 2026-06-04 after review: the previous wasm-local, host-runner-only draft was
superseded by a browser-first shared controller architecture that should be compatible with future
libretro and desktop adapters. User accepted all recommended locked decisions in Phase 4; this plan is
implementation-ready.
