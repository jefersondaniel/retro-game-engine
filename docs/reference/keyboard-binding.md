+++
title = "KeyboardBinding"
+++

Map a physical keyboard position onto a portable control. This lets keyboard input reach the same player, system, or pointer vocabulary as other host input sources. Declare the mapping in `InputConfig`, then read the resulting snapshot during a frame.

For example, Space can mean player one’s action A, and Escape can mean Back. These are game defaults, not localized text-entry mappings. The player slot must exist in the configured player count; invalid declarations are rejected during startup validation.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: keyboard_binding -->

```rust
pub fn keyboard_binding() -> KeyboardBinding {
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A)
}
```
<!-- END COMPILED: keyboard_binding -->

Put the binding in `InputConfig::with_keyboard`. Read `ctx.input.players().p1().a()` directly or map that portable control to a named `ActionBinding`.

<!-- API: engine::KeyboardBinding -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
