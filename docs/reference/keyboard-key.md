+++
title = "KeyboardKey"
+++

Name physical keyboard positions when defining the game’s default controls. `KeyA` denotes the A-position key in the portable mapping, not the character produced by the current keyboard layout. This is suitable for controls that should stay under the same fingers.

The supported vocabulary includes arrows, letter and digit positions, Enter, Escape, Space, and left/right Shift. It intentionally does not cover text input, arbitrary platform key codes, or every keyboard key. Unsupported positions should not be invented in a binding.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: keyboard_key -->

```rust
pub fn keyboard_key() -> KeyboardBinding {
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right)
}
```
<!-- END COMPILED: keyboard_key -->

Pass the binding to `InputConfig::with_keyboard`. `ALL` and `COUNT` are useful for inspecting the supported set; `index` is its dense internal ordering, not an operating-system key code.

<!-- API: engine::KeyboardKey -->

## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
