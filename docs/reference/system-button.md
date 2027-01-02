+++
title = "SystemButton"
+++

Name a system-level navigation control such as Back or Menu. These controls do not belong to a particular player slot, which makes them convenient for application-level navigation and pause-menu behavior.

The enum describes intent, not a built-in action. Pressing Back does not automatically quit, and Menu does not automatically pause simulation. Your game handles their sampled states and may issue a `HostEffect` when an actual host action is appropriate.

Where they come from: keys you bind with `KeyboardBinding::system`, [Back and Menu key events delivered by Android](@/advanced/android.md#policies-your-game-owns), and on libretro the RetroPad's L3 (Back) and R3 (Menu) on any port, which players can remap in the frontend.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: system_button -->

```rust
pub fn system_button() -> KeyboardBinding {
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back)
}
```
<!-- END COMPILED: system_button -->

Include this mapping in startup input configuration, then read `ctx.input.system().back().pressed()` from a frame callback.

<!-- API: engine::SystemButton -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
