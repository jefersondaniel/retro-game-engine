+++
title = "KeyboardKey"
+++

Name physical keyboard positions when defining the game’s default controls. `KeyA` denotes the A-position key in the portable mapping, not the character produced by the current keyboard layout. This is suitable for controls that should stay under the same fingers.

The vocabulary is the W3C `KeyboardEvent.code` physical set: letters, digits, punctuation, Tab, Caps Lock, Backspace, left and right Shift, Control, Alt, and Meta, the editing and navigation keys, arrows, the numpad, F1 to F12, Print Screen, Scroll Lock, and Pause. `code()` returns that name and `from_code` reads it back, which suits saved bindings. It is not text input: use a key's position, not the character it types.

In a browser, while the canvas has focus, the engine keeps bound keys from the page (`preventDefault`). It keeps other keys too, so arrows and Space do not scroll the page, except while Ctrl, Alt, or Meta is held, and except Tab and F1 to F12, which keep their browser behavior. Browsers keep some shortcuts for themselves, such as Ctrl+T, Ctrl+W, and Ctrl+1 to 8, and a game cannot receive them; operating systems may keep others, such as the Meta key. Prefer letters, digits, arrows, and Space for default controls.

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

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
