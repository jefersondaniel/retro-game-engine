+++
title = "Controller snapshots"
+++

`ctx.input.controllers()` reports every controller slot for the current frame: whether a pad is connected, the name the host gives it, each physical `ControllerButton`, and both sticks. Use it to build a "press a button" prompt, to show which pads are present, or to map pads to your own controls instead of the default `PlayerButton` mapping.

A `ControllerSlot` is a desktop, Android or iOS pad, a browser gamepad index, or a libretro port. A pad keeps its slot while it stays connected, and slots are never compacted when another pad leaves; a disconnected pad's slot can be reused by the next pad. There are at most `MAX_CONTROLLERS` slots. Names identify a model, not one physical pad, and may be empty.

What each host reports:

- Desktop: every pad gilrs sees, with its driver name.
- Browser: every pad the browser lists. Pads with the W3C standard mapping use it. On Android other pads use it too when they have its 16 or 17 buttons and 4 or more axes: this is a guess based on the number of buttons and axes. On desktop systems others use their layout from SDL's mapping databases when the browser's id names a vendor and product they know on that system; any other pad uses a generic layout: buttons 0-3 as West, South, East, North, then the standard order through the stick buttons, axes 0 and 1 as the left stick, and a hat axis as the D-pad. The console says which one each pad gets.
- Android: each pad in its own slot, with its name and sticks, within a second of connecting or leaving. A device with only a D-pad and a center key uses a slot until a real pad connects.
- Libretro: one RetroPad per enabled player port.
- iOS: the host scans for `GCController` pads with an extended gamepad profile about every quarter second. The adapter has been type-checked only. It has not been linked or tried in the Simulator or on a device.

When the host observes both a press and a release between frames, the button reads as pressed and released but not down. Polling can miss a short tap. Sticks have no deadzone here.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: controller_snapshot -->

```rust
/// "Press a button" capture over every connected pad.
pub fn captured_button(ctx: &FrameContext<'_>) -> Option<(ControllerSlot, ControllerButton)> {
    ctx.input
        .controllers()
        .connected()
        .find_map(|(slot, pad)| pad.first_pressed().map(|button| (slot, button)))
}
```
<!-- END COMPILED: controller_snapshot -->

<!-- API: engine::ControllerSet -->

<!-- API: engine::ControllerSnapshot -->

<!-- API: engine::ControllerSlot -->

<!-- API: engine::MAX_CONTROLLERS -->

## Learn More

[ControllerButton](@/reference/controller-button.md) names the buttons and sticks. Choose which player each slot drives with [InputBindings](@/reference/input-bindings.md).
