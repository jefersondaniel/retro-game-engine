+++
title = "ControllerButton and ControllerAxis"
+++

Every host describes pads in one physical layout, the W3C standard gamepad, which also matches XInput pads, gilrs, and the RetroPad. Face buttons are named by position (`South` is the bottom one: Xbox A, PlayStation Cross, RetroPad B). There are two shoulders, two triggers read as buttons, Select and Start, the two stick clicks, and the d-pad. The pad's center (home) button is not included, because systems usually keep it.

`ControllerAxis` names the two sticks' axes, each in `-1.0..=1.0`. X grows to the right and Y grows downward on every host, so pushing a stick up gives a negative Y.

By default a slot drives its player like this: South→A, East→B, West→X, North→Y, left shoulder→C, right shoulder→Z, plus Start, Select, and the d-pad merged with the left stick beyond a 0.35 deadzone. Triggers, stick clicks, and the right stick drive no player button; read them from the controller snapshot.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: controller_button -->

```rust
pub fn right_stick_aim(ctx: &FrameContext<'_>) -> Vec2 {
    let pad = ctx.input.controllers().slot(ControllerSlot::from_index(0));
    if !pad.button(ControllerButton::RightTrigger).is_down() {
        return Vec2::ZERO;
    }
    vec2(
        pad.axis(ControllerAxis::RightX),
        pad.axis(ControllerAxis::RightY),
    )
}
```
<!-- END COMPILED: controller_button -->

<!-- API: engine::ControllerButton -->

<!-- API: engine::ControllerAxis -->

## Learn More

Read pads through [controller snapshots](@/reference/controller-snapshot.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
