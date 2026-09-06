---
id: 0003
title: Portable Input Wasm Slice
layer: framework
locked_decisions:
  - "Iteration scope: portable input snapshots with wasm keyboard and pointer runtime"
  - "Public input API shape: portable-control action maps layered over button snapshots"
  - "Initial wasm keyboard mapping: fixed physical-key defaults into portable controls"
  - "Pointer coordinate contract: inside-only internal-resolution coordinates with explicit outside state"
  - "Example strategy: make the existing bouncing sprite example interactive"
  - "Runtime target scope: wasm real input while native, mobile, and libretro remain default-input compile seams"
  - "Action map scope: game actions bind to portable controls, not raw keys or full rebinding"
  - "Binding declaration location: InputConfig field on GameConfig, not a new Game trait method"
---

# Portable Input Wasm Slice

## Context

The engine guide already makes `ctx.input: &SampledInputs` part of the `FrameContext` contract and states that host runners own input sampling while game code stays platform-neutral (guide §1 `FrameContext`, guide §6 `Inputs`, and Appendix B frame-loop sketch). The current implementation only exposes placeholder snapshots: `SystemInputSnapshot` has a manually settable `start_pressed`, while player, pointer, and text snapshots are empty, and the wasm host passes a default snapshot every frame.

Plan `0002-bouncing-sprite` proved visible wasm rendering and asset loading. The next useful wasm-focused slice is to make that output interactive without leaking browser events into game code. This plan keeps the example platform-neutral per `spec/patterns/platform-neutral-examples.md` and preserves the constitution's rule that input sampling is host-owned and that the same `Game` source compiles on native, mobile, wasm, and libretro.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Iteration scope: portable input snapshots with wasm keyboard and pointer runtime | Wasm keyboard+pointer | Makes the wasm demo interactive while keeping text, gamepad, multi-touch, and sibling host runtime input out of this leaf. |
| 2 | Public input API shape: portable-control action maps layered over button snapshots | Action maps now | Game code should start from named actions, but the underlying portable snapshots remain available and host-neutral. |
| 3 | Initial wasm keyboard mapping: fixed physical-key defaults into portable controls | Fixed physical defaults | `KeyboardEvent.code` gives predictable default controls for examples independent of localized key labels. |
| 4 | Pointer coordinate contract: inside-only internal-resolution coordinates with explicit outside state | Inside-only logical coords | Games can distinguish outside/leave/cancel from a real edge coordinate and avoid browser-coordinate leakage. |
| 5 | Example strategy: make the existing bouncing sprite example interactive | Update bouncing sprite | Keeps the asset-backed renderer demo as the visible wasm smoke test instead of adding another example crate. |
| 6 | Runtime target scope: wasm real input while native, mobile, and libretro remain default-input compile seams | Wasm real, others default | Continues the bootstrap stance from plan `0002` while preserving cross-target compile seams. |
| 7 | Action map scope: game actions bind to portable controls, not raw keys or full rebinding | Portable-control actions | Keeps action maps cross-host by resolving browser keys into portable controls before game actions are evaluated. |
| 8 | Binding declaration location: InputConfig field on GameConfig, not a new Game trait method | GameConfig input field | Uses the already-constitutional `Game::config()` hook and avoids adding another required host-runner trait call. |

## Proposed Approach

In `crates/engine-core`:

- Replace the placeholder input snapshots with a small game-facing API that is useful now and still compatible with the guide's broader shape: `ButtonState`, `SystemInputSnapshot`, `PlayerInputSet`, `PlayerInputSnapshot`, `PointerInputSnapshot`, `TextInputSnapshot`, `InputConfig`, `InputBinding`, `PortableControl`, and action-state lookup on `SampledInputs`.
- Add or preserve the guide-aligned `InputSource` trait with `fn sample_inputs(&mut self) -> SampledInputs` as a host-runner seam only, preferably under `engine_core::host` or otherwise `#[doc(hidden)]`. Do not re-export `InputSource` through `engine::prelude::*`; normal game code reads snapshots only through `ctx.input`.
- Make `ButtonState` expose `is_down()`, `pressed()`, and `released()` so game code can distinguish held buttons from frame-edge transitions without managing previous-frame state. Add `ButtonState::new(is_down, pressed, released)` and `ButtonState::from_down_transition(previous_down, current_down)` for host-runner construction.
- Model system inputs as named buttons `start`, `back`, and `menu`, while keeping host effects as the explicit way to request quit or window changes.
- Model player input as four fixed player slots. `PlayerInputSet::player(index) -> Option<&PlayerInputSnapshot>` returns `None` outside `0..4`, and `player0()` is the convenience accessor for examples. Each `PlayerInputSnapshot` exposes `up`, `down`, `left`, `right`, `action_south`, `action_east`, `action_west`, and `action_north` as `ButtonState` accessors.
- Model pointer input as one primary pointer. `PointerInputSnapshot` exposes `is_inside()`, `position() -> Option<(f32, f32)>`, `delta() -> (f32, f32)`, and `primary() -> ButtonState`. Pointer positions are `Some` only while the primary pointer is inside the logical viewport; outside, leave, or cancel yields `None`, zero delta, and a released edge if the primary button was held.
- Leave `TextInputSnapshot` present but empty/defaulted in this slice, with only an `is_empty()` convenience if useful. Do not conflate text entry with physical keyboard controls.
- Add `input: InputConfig` to `GameConfig`, preserving `GameConfig: Copy` by making `InputConfig` hold a `&'static [InputBinding]` and default to an empty slice. This keeps action binding declaration inside the existing `Game::config()` contract rather than adding a new `Game` trait method.
- Define the public binding surface concretely: `InputBinding { action: &'static str, control: PortableControl }`, `PortableControl::System(SystemButton)`, `PortableControl::Player { player: usize, button: PlayerButton }`, and `PortableControl::Pointer(PointerButton::Primary)`. Provide `const` constructors/helpers for the common cases so examples can define static binding arrays.
- Define `SystemButton` as `Start`, `Back`, and `Menu`; `PlayerButton` as `Up`, `Down`, `Left`, `Right`, `ActionSouth`, `ActionEast`, `ActionWest`, and `ActionNorth`; and `PointerButton` as `Primary` only in this slice.
- Bind named game actions to portable controls only. Do not allow raw browser keys, DOM button codes, persisted binding files, or rebinding UI in this slice.
- Surface resolved actions through `ctx.input.action("name") -> ButtonState`, returning a default empty `ButtonState` for unbound or unknown actions. Action names are matched by exact string equality. Duplicate bindings are allowed; if multiple portable controls bind to one action, aggregate them as one logical button: `pressed()` only when the aggregate transitions from up to down, and `released()` only when it transitions from down to up. Bindings for player slots outside `0..4` are never active.
- Put action resolution and previous aggregate action state in `engine-core`, such as an `InputResolver` shared helper that host runners own. The wasm collector should produce portable control snapshots only; every host runner can use the same resolver when it starts producing non-default inputs.
- Keep fields private and expose read accessors for game code. Host runners construct snapshots through explicit constructors/update helpers rather than mutating public fields.
- Update `spec/references/game-engine-guide.md` in the same implementation to document `GameConfig.input`, the snapshot/action-map API, and the host-runner `InputSource`/resolver flow. No constitution amendment is required because the `Game` trait method list remains unchanged.
- Add unit tests for button transition derivation, player access bounds, pointer coordinate values, and default empty snapshots.

In `crates/engine-wasm`:

- Add a browser input collector owned by `WasmRuntime`. It registers `keydown`, `keyup`, `pointerdown`, `pointermove`, `pointerup`, `pointercancel`, and `pointerleave` listeners and updates host-side state between animation frames.
- Sample input once per `tick` before building `FrameContext`, producing a fresh `SampledInputs` with edge transitions computed against the previous sampled state.
- Store `G::config().input` in the wasm runtime's shared core input resolver and resolve action states after portable controls are sampled, before `FrameContext` is built.
- Map browser `KeyboardEvent.code` values, not localized `key` strings, into portable controls so keyboard layout differences do not change the default control meaning. Use arrows/WASD for `Player { player: 0, button: Up/Down/Left/Right }`, Enter for `System(Start)`, Escape for `System(Back)`, and Space/Z/X/C/V-style keys for player 0 action buttons. Game action names are resolved only by the shared core `InputResolver`.
- Ignore repeated `keydown` events for edge-transition purposes so a held key produces one `pressed()` edge and continuous `is_down()` state.
- Make the canvas keyboard focus boundary explicit: set the canvas focusable, focus it on startup or first pointer interaction, process mapped keyboard controls only while the game canvas owns focus, and call `preventDefault()` only for mapped keys while that focus is owned. Do not globally hijack page text fields or unrelated document shortcuts.
- Use pointer events on the canvas and map browser client coordinates through `canvas.getBoundingClientRect()` into the configured internal resolution. Do not expose DOM coordinates. Mark outside/leave/cancel as `position() == None`, `is_inside() == false`, and zero delta rather than clamping to an edge.
- Track exactly one active primary pointer id in the wasm collector. Accept the first primary pointer down, ignore secondary/non-primary pointer events for the primary snapshot, and only emit movement, release, outside, or cancel transitions for the tracked pointer id.
- Configure the wasm canvas as a game surface for pointer interaction: set `touch-action: none`, suppress selection/context-menu where needed, and register listeners in a way that still permits default prevention for mapped pointer input. Pointer cancel must release the tracked primary pointer and clear inside/position state.
- Call `preventDefault()` only for mapped keyboard and pointer events that would otherwise scroll, select, or context-menu the example page.
- Keep all DOM, Web API, and `wasm_bindgen` listener details inside `engine-wasm`.

In `examples/`:

- Update `examples/bouncing-sprite` rather than adding a wasm-specific example. The game still imports only `engine::prelude::*` and remains platform-neutral.
- Add action bindings in the example for movement and a primary action using portable controls. Make those actions affect the sprite visibly in wasm: directional actions steer or accelerate the sprite, a primary action toggles pause or speed, and pointer primary press can redirect the sprite or move it toward the pointer.
- Keep the asset-backed sprite and retained renderer path from plan `0002`; do not replace the example with input-only shapes.
- Update the `//!` source summary, `[package.metadata.example]` description, `examples/README.md`, and `examples/wasm/README.md` if needed so the example metadata and docs describe the interactive input behavior.

For host scope, this is the same early bootstrap stance as plan `0002`: the public framework API must compile for native, mobile, wasm, and libretro, but only wasm is required to produce real runtime input in this leaf. Native/mobile/libretro may continue passing default input snapshots until their runners are implemented, as long as they fail honestly and do not expose host-specific APIs to game code.

Out of scope:

- Text input, IME composition, paste, keyboard layout APIs, or game-side keycode inspection.
- Gamepad enumeration, haptics, browser Gamepad API polling, or libretro controller mapping beyond preserving a compatible `PlayerInputSet` shape.
- Multi-touch gestures, pointer capture, wheel scrolling, raw mouse lock, custom cursor, or mobile virtual controls.
- Raw-key game bindings, rebinding UI, persisted settings, user profiles, or loading bindings from disk/network config.
- Native/mobile/libretro runtime input implementations.
- Fixed-tick input buffering, replay/rollback determinism, or netplay semantics.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p bouncing-sprite`
- `cargo check --workspace --features libretro`
- If an Android or iOS Rust target is installed locally, also run a target-specific mobile compile check such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p bouncing-sprite`; otherwise record that mobile is compile-seam checked through `engine-mobile` but not target-checked in this slice.
- Unit tests for `ButtonState` transitions, default snapshots, player bounds/accessors, pointer snapshot values, action-map resolution, unknown action lookup, and aggregate action edge semantics. Add wasm collector tests where practical for repeated keydown handling and tracked-primary-pointer behavior, or cover those cases in a small host-side helper that avoids DOM dependencies.
- Inspect `spec/references/game-engine-guide.md` changes to confirm the documented `GameConfig.input`, action-map API, and host-runner input flow match the implementation.
- Build the platform-neutral example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p bouncing-sprite`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/` and confirm arrows/WASD affect the sprite, action/start/back controls produce only one `pressed()` edge per physical press, pointer presses report internal-resolution coordinates, the sprite still loads from the PNG asset path, and no browser console errors occur.
- Confirm keyboard handling is scoped to the focused canvas: page text fields or browser shortcuts outside the canvas are not hijacked, while focusing/clicking the canvas restores game input.
- On a pointer/touch-capable browser, drag on the canvas without page pan/zoom, and confirm pointer cancel/leave releases the primary pointer state.
