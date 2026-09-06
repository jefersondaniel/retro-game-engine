+++
title = "Input limits"
[extra]
generated_by = "docs-generator"
+++

Input configuration is bounded so hosts can allocate predictable snapshot and action storage at startup. These constants describe the current shared limits, not the number of devices a particular machine has connected.

Player count must be at least one. Action count means unique names, while action-binding count counts mapping entries: several controls can share a name. Exceeding a limit causes input validation to fail before normal frames begin.

## Inspect The Limits

Import `engine::prelude::*` to use these constants.

<!-- BEGIN COMPILED: input_limits -->

```rust
pub fn input_limits() -> (usize, usize, usize, usize) {
    (
        MAX_PLAYERS,
        MAX_ACTIONS,
        MAX_KEYBOARD_BINDINGS,
        MAX_ACTION_BINDINGS,
    )
}
```
<!-- END COMPILED: input_limits -->

<a id="api-engine-3a-3aMAX-5fPLAYERS"></a>

## API: `engine::MAX_PLAYERS`

```rust
const MAX_PLAYERS: usize = 16
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L12)

Available in the checked configurations: android, libretro, native, wasm.

Maximum configured player slots supported by portable input snapshots.



<a id="api-engine-3a-3aMAX-5fACTIONS"></a>

## API: `engine::MAX_ACTIONS`

```rust
const MAX_ACTIONS: usize = 64
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L14)

Available in the checked configurations: android, libretro, native, wasm.

Maximum unique named actions resolved by the optional action layer.



<a id="api-engine-3a-3aMAX-5fKEYBOARD-5fBINDINGS"></a>

## API: `engine::MAX_KEYBOARD_BINDINGS`

```rust
const MAX_KEYBOARD_BINDINGS: usize = 256
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L16)

Available in the checked configurations: android, libretro, native, wasm.

Maximum raw keyboard binding entries accepted during startup validation.



<a id="api-engine-3a-3aMAX-5fACTION-5fBINDINGS"></a>

## API: `engine::MAX_ACTION_BINDINGS`

```rust
const MAX_ACTION_BINDINGS: usize = 256
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L18)

Available in the checked configurations: android, libretro, native, wasm.

Maximum raw action binding entries accepted during startup validation.



## Learn More

Use [InputConfig](/reference/input-config/) to declare player slots and bindings.
