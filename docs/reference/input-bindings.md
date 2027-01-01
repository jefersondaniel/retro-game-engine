+++
title = "InputBindings"
+++

`ctx.input_bindings` holds the keyboard bindings and controller assignment in use. It starts from the keyboard bindings in `InputConfig`, with slot 0 driving P1, slot 1 driving P2, and so on up to the player count. Extra slots start unassigned. Change it from a controls screen, or when loading the player's saved settings. Changes take effect from the next frame's input.

`set_keyboard` replaces the whole binding list and checks it like `InputConfig` does: at most `MAX_KEYBOARD_BINDINGS` entries, and only declared players. `reset_keyboard` restores the declared defaults. `set_controller_player` makes a slot drive another player, or none; several slots may drive one player. Keys and pads held when a change takes effect drive nothing until they are released, so a held button does not jump to its new control.

Saving bindings is up to the game. `KeyboardKey::code` gives a stable name per key; store your list with `ctx.storage` and apply it at startup. On libretro the frontend remaps the RetroPad itself, so a pad configuration screen is usually not needed there.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_bindings -->

```rust
/// Bind the key the player just pressed to P1's A button, keeping the rest.
pub fn rebind_p1_a(ctx: &mut FrameContext<'_>, key: KeyboardKey) -> anyhow::Result<()> {
    let mut bindings: Vec<KeyboardBinding> = ctx
        .input_bindings
        .keyboard()
        .iter()
        .copied()
        .filter(|binding| {
            binding.control
                != PortableControl::Player {
                    player: PlayerId::P1,
                    button: PlayerButton::A,
                }
        })
        .collect();
    bindings.push(KeyboardBinding::player(key, PlayerId::P1, PlayerButton::A));
    ctx.input_bindings.set_keyboard(&bindings)
}

/// Let the second pad drive player 1 as well.
pub fn share_p1(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.input_bindings
        .set_controller_player(ControllerSlot::from_index(1), Some(PlayerId::P1))
}
```
<!-- END COMPILED: input_bindings -->

<!-- API: engine::InputBindings -->

## Learn More

Capture keys with [KeyboardSnapshot](@/reference/keyboard-snapshot.md) and buttons with [controller snapshots](@/reference/controller-snapshot.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
