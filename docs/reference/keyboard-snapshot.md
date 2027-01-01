+++
title = "KeyboardSnapshot"
+++

`ctx.input.keyboard()` reports every `KeyboardKey` for the current frame, whether or not a binding uses it. Use it for screens that read keys directly, such as a "press a key" prompt on a controls screen, debug keys, or a game that maps keys to its own controls instead of `PlayerButton`s.

Each key is a `ButtonState`. `pressed` and `released` report the changes the host observed since the previous frame. If it saw both ends of a tap, the key shows as pressed and released even though it is no longer down. `pressed_keys` lists this frame's presses in `KeyboardKey::ALL` order; when the order between keys matters, read `ctx.input.device_events()` instead.

Libretro reports no keyboard, so the snapshot is always empty there. In a browser the canvas must have focus, and some shortcuts never reach the page (see [KeyboardKey](@/reference/keyboard-key.md)).

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: keyboard_snapshot -->

```rust
/// "Press a key" capture: the first key pressed this frame, bound or not.
pub fn captured_key(ctx: &FrameContext<'_>) -> Option<KeyboardKey> {
    ctx.input.keyboard().pressed_keys().next()
}
```
<!-- END COMPILED: keyboard_snapshot -->

<!-- API: engine::KeyboardSnapshot -->

## Learn More

Change which keys drive players with [InputBindings](@/reference/input-bindings.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
