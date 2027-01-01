+++
title = "PortableControl"
+++

Select a system, player, or pointer control using one value. Keyboard bindings map into this enum, and named action bindings refer to the same enum. It connects physical input declarations to the game’s portable control vocabulary.

The `Player` variant includes a `PlayerId` because a button name alone cannot identify whose input it is. System and pointer variants are shared controls without a player slot. Use the dedicated binding constructors for common cases, or construct this enum when assembling bindings from your own static configuration.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: portable_control -->

```rust
pub fn portable_control() -> ActionBinding {
    ActionBinding::new(
        "jump",
        PortableControl::Player {
            player: PlayerId::P1,
            button: PlayerButton::A,
        },
    )
}
```
<!-- END COMPILED: portable_control -->

This selects a control; it does not report whether the control is pressed. Read the resulting snapshot after the host has sampled and resolved input.

<!-- API: engine::PortableControl -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
