+++
title = "Let players choose their keys"
weight = 42
+++

Change P1's Jump key, keep Enter working for P2 and restore both
controls next time. Use the [two-player program](@/concepts/gamepads.md#try-two-players)
with a keyboard. No controller is required.

## Try a change and a reset

With a fresh save, tap Space once. Remember P1's count.

1. Tap R and release it. Press Enter. The prompt should stay open
   and P2's count should stay put. Enter belongs to P2.
2. Press Z and hold it. Check for `KeyZ` and the same P1 count.
   Release it and press again. Expect one new jump. Space should
   now do nothing and Enter should still work for P2.
3. Wait for `Saved`. Close and reopen the same game. Look for
   `Loaded`, `KeyZ` and two fresh counters. Only the key is saved.
4. Tap R, then Escape to cancel. Check that Z still works.
   Tap R, then Space to restore the default. Wait for `Saved`
   and reopen to check the reset.

The key names describe physical positions. On a different layout,
the key at `KeyZ` can carry a different letter.

In a Linux desktop trial with scripted keys, Enter left the prompt open.
Holding Z chose the key without adding a jump. The game loaded `KeyZ`
after one restart and Space after the reset and a second restart.

## Decide which keys are legal

Put these helpers beside `impl Game` in `src/lib.rs`. They are already
in the complete program. Change the allowed list here if your game
offers more choices.

<!-- BEGIN COMPILED: jump-keys -->

```rust
const fn keys(jump: KeyboardKey) -> [KeyboardBinding; 2] {
    [
        KeyboardBinding::player(jump, PlayerId::P1, PlayerButton::A),
        KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P2, PlayerButton::A),
    ]
}

fn jump_key(bytes: &[u8]) -> Option<KeyboardKey> {
    let key = KeyboardKey::from_code(std::str::from_utf8(bytes).ok()?)?;
    match key {
        KeyboardKey::Space | KeyboardKey::KeyZ | KeyboardKey::KeyX => Some(key),
        _ => None,
    }
}
```
<!-- END COMPILED: jump-keys -->

`keys` builds the **whole keyboard layout**. Passing just one binding
to `set_keyboard` would remove Enter. Include system bindings too if
your menus depend on them. The engine checks player numbers and binding
limits. A key can drive several controls, so this menu prevents conflicts
itself. It accepts just Space, Z and X, even when reading a save.

In `frame`, R opens the prompt. Capture starts on a later frame so R
cannot choose itself. Read one physical key from `pressed_keys()`, even
if it has no binding. While the prompt is open, skip gameplay for both
players. Apply the new layout once. The next sample ignores keys held
across the change until release. Replacing the layout every frame can
interrupt held movement.

## Keep the choice

Save `key.code()` as bytes under `p1.jump`. In `new`, decode the bytes
with `jump_key` before applying the layout. Keep the same `storage_id`
between builds. In a browser use the same profile, site and port.
`reset_keyboard()` restores the configured layout in memory. This menu
saves Space explicitly so the old choice cannot return on restart.

| Message | What to do |
| --- | --- |
| Invalid key | Play with Space. A deliberate new choice replaces the unreadable or reserved value. |
| Session only | Storage is disabled or failed to load. Changes last for this run. |
| Rejected | The active binding changed but the store refused the value. Check [storage limits](@/concepts/saving-data.md). |
| Saving or Write failed | The menu checks the latest flush ticket. Keep the game open and watch for Saved before relying on a restart. |

For a portable menu, check [input capabilities](@/reference/input-capabilities.md).
Hide keyboard prompts where `has_keyboard()` is false. A true result
allows keyboard input but cannot tell you whether a keyboard is attached.
When `host_remaps_controls()` is true, direct players to the host's controls.
