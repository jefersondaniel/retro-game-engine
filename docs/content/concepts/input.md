+++
title = "Input"
+++

Host runners sample devices into portable input snapshots. Game code reads
`ctx.input.system()`, `players()`, `pointer()`, `text()`, or named `action()`
states. Button states expose `is_down`, `pressed`, and `released`.

`InputConfig::default()` declares one player and no implicit gameplay keys.
Examples add explicit `KeyboardBinding` values and may add `ActionBinding`
names for aggregate controls. Direct player-button reads are still first-class.

Browser and native controller paths map standard gamepads into the same
portable player buttons. Mobile controller adapters, libretro polling, haptics,
runtime rebinding, persisted bindings, text input, and multi-touch gestures are
future work.

Pointer coordinates are logical and inside-only. Letterbox bars report no
logical position.
