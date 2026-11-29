+++
title = "InputCapabilities"
+++

`ctx.input.capabilities()` says what the host's input offers, so a game can adapt its screens instead of checking which platform it runs on.

- `has_keyboard` is false on libretro, where the core receives no keyboard. Desktop, browsers, Android, and iOS report true; on mobile that means a hardware keyboard can work, not that one is attached.
- `host_remaps_controls` is true on libretro, where the frontend lets the player remap the RetroPad. A game there usually hides its own controls screen.

The value is fixed for the whole run. Hosts set it at startup; games only read it.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_capabilities -->

```rust
/// Show the controls screen only where the game, not the host, owns remapping.
pub fn offers_controls_screen(ctx: &FrameContext<'_>) -> bool {
    !ctx.input.capabilities().host_remaps_controls()
}

/// Prompt for keys only where a keyboard can exist.
pub fn controls_prompt(ctx: &FrameContext<'_>) -> &'static str {
    if ctx.input.capabilities().has_keyboard() {
        "Press a key or button"
    } else {
        "Press a button"
    }
}
```
<!-- END COMPILED: input_capabilities -->

<!-- API: engine::InputCapabilities -->

## Learn More

Change bindings from a controls screen with [InputBindings](@/reference/input-bindings.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
