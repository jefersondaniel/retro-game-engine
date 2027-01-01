+++
title = "InputConfig"
+++

Declare the controls your game understands before it starts. `InputConfig` chooses player slots, keyboard-to-control bindings, and optional names such as `"jump"`. Return it in `GameConfig::input` so the host can sample devices into the same portable vocabulary.

The default declares one player and no keyboard or named-action bindings. Keyboard bindings here are the starting defaults; change them while the game runs through [InputBindings](@/reference/input-bindings.md). Multiple controls may contribute to one named action. Keyboard bindings map physical positions, not typed characters.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_config -->

```rust
pub fn input_config() -> InputConfig {
    const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
        KeyboardKey::Space,
        PlayerId::P1,
        PlayerButton::A,
    )];
    const ACTIONS: &[ActionBinding] =
        &[ActionBinding::player("jump", PlayerId::P1, PlayerButton::A)];
    InputConfig::default()
        .with_keyboard(KEYS)
        .with_actions(ACTIONS)
}
```
<!-- END COMPILED: input_config -->

Use `ctx.input.action("jump").pressed()` for an edge, or `.is_down()` for a held control. The host validates player counts and binding limits at startup. Keyboard controls must be declared; naming an action alone does not assign a keyboard key.

<!-- API: engine::InputConfig -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
