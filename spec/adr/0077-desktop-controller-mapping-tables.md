# 0077. The desktop host ships its own controller mapping tables

- Status: Accepted
- Date: 2026-11-12

## Context

On desktop, gilrs maps a pad's buttons and axes to the standard layout with an
SDL-format mapping, chosen by the pad's GUID from the copy of
SDL_GameControllerDB that its release bundles. A pad missing from that copy
gets gilrs's default mapping instead. A pad on the 8BitDo M30 2.4G receiver
(USB 0ca3:0024, version 0111) showed the gap: on Linux it got the default
mapping, and only its D-pad worked. Even the latest SDL_GameControllerDB has
no Linux entry for it. SDL's built-in list (`src/joystick/SDL_gamepad_db.h`)
does, so SDL games map the pad out of the box. gilrs 0.11.2 is gilrs's latest
release, so upgrading gilrs doesn't help.

Other engines: Godot ships SDL_GameControllerDB with its own list on top,
later lists overriding earlier ones, built into one table per platform
(`core/input/SCsub` at `ed9c865`). LÖVE runs on SDL's built-in list and lets
a game add more with `love.joystick.loadGamepadMappings`
(`src/modules/joystick/sdl/JoystickModule.cpp` at `b0a2cb4`). Bevy uses
gilrs's bundled copy as is (`crates/bevy_gilrs/src/lib.rs` at `2219069`).

## Decision

- The native desktop host turns gilrs's bundled database off and loads
  `crates/engine-native/controller-mappings/<platform>.txt` instead. There is
  one table for each of Linux, macOS and Windows, and only the target's table
  is compiled in.
- Each table merges SDL_GameControllerDB with SDL's built-in list, both pinned
  to a commit. Where both have an entry for a GUID, the SDL_GameControllerDB
  entry wins, as Godot's own list wins over the database it ships. Entries
  that gilrs 0.11 can't parse are left out, so they never hide a parseable
  entry from the other source.
- Each entry is fitted to what gilrs applies, since gilrs gives each of a
  pad's axes and buttons one target and drops axis ranges. A D-pad that a pad
  reports on two axes, split into halves upstream, is written as the left
  stick, as older SDL_GameControllerDB entries for those pads were. A binding
  gilrs would apply with another meaning (a button on a negative half axis,
  an inverted axis, half of an axis target) is left out of its entry: missing,
  it presses nothing, where applied it would press something else.
- `scripts/update_controller_mappings.py` writes the tables. They are not
  edited by hand. The directory's README names the commits and holds both
  zlib licences.
- `SDL_GAMECONTROLLERCONFIG` still overrides any entry, as before.

## Consequences

- Pads that SDL maps but SDL_GameControllerDB doesn't now work on desktop. A
  database fix reaches games with an engine update, without waiting for a
  gilrs release.
- The tables don't follow upstream on their own. Someone has to rerun the
  script; the backlog's controller profiles item tracks it.
- SDL entries keyed by a checksum (`crc:`) or gated on an SDL setting
  (`hint:`) are left out. gilrs can't parse them, and checksum GUIDs never
  match the GUIDs gilrs builds.
- A pad whose D-pad is fitted to the left stick reports its directions as
  the stick, not as D-pad buttons, as it did with gilrs's own entries. One
  whose stick is taken keeps only the D-pad halves gilrs presses correctly.
- gilrs's own copy is still linked into the binary, although it's never read.
  Removing it would mean forking gilrs.
