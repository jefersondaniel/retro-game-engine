+++
title = "TextInputSnapshot"
+++

Represent the text-entry portion of the input contract separately from physical controls. Text entry needs characters, composition, and layout-aware behavior; a keyboard key position cannot substitute for those concepts.

Text input and IME are not implemented yet. The current snapshot is always empty, and this type exposes no character iterator or composition events. Its presence keeps that boundary explicit; it does not mean a game can already build a text-entry field through this API.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: text_input_snapshot -->

```rust
pub fn text_input_snapshot(ctx: &FrameContext<'_>) -> bool {
    ctx.input.text().is_empty()
}
```
<!-- END COMPILED: text_input_snapshot -->

This currently returns true. Use the existing player/system/action APIs for game controls, and treat actual text entry as deferred engine work rather than decoding `KeyboardKey` values into text.

<!-- API: engine::TextInputSnapshot -->

## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
