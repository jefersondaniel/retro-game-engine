+++
title = "Input limits"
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

<!-- API: engine::MAX_PLAYERS -->

<!-- API: engine::MAX_ACTIONS -->

<!-- API: engine::MAX_KEYBOARD_BINDINGS -->

<!-- API: engine::MAX_ACTION_BINDINGS -->

## Learn More

Use [InputConfig](@/reference/input-config.md) to declare player slots and bindings.
