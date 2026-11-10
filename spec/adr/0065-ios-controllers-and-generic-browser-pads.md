# 0065. iOS controllers, and browser pads without the standard mapping

- Status: Accepted
- Date: 2026-11-10

## Context

Two hosts left real pads out of the portable controller snapshot
([ADR 0036](0036-input-events-raw-devices-and-runtime-bindings.md)). iOS had
no controller backend at all: gilrs has none for iOS and winit doesn't expose
Apple's pads. The web host read only pads the browser remaps to the W3C
standard layout (`mapping == "standard"`); every other pad, including many
arcade sticks and generic USB pads, read as disconnected.

Precedent: SDL and Godot read iOS pads through Apple's GameController
framework (`GCController`, `GCExtendedGamepad`). For unknown pads both rely
on mapping databases keyed by device ids, which a browser doesn't give (its
`Gamepad.id` is a free-form string whose format differs between browsers).
Chromium reports a raw pad's hat switch as one axis running
from -1 (up) clockwise to 1 in steps of 2/7, and above 1 when released
(`device/gamepad/gamepad_standard_mappings.cc`, `DpadFromAxis`).

## Decision

- **iOS** reads `GCController.controllers` every 250 ms and gives each pad
  with an extended gamepad profile the first free slot, reusing freed ones,
  as Android does ([ADR 0054](0054-android-input-without-winit.md)). Each frame its
  profile is read by position: `buttonA`/`B`/`X`/`Y` are South, East, West,
  North; `buttonMenu` is Start and `buttonOptions` Select; thumbstick Y is
  flipped to grow downward. No new crate: the host sends `objc2` messages and
  links `GameController.framework`. Rumble stays unsupported on iOS.
- **Browser pads without the standard mapping** are connected and read with
  one generic layout: buttons 0-3 West, South, East, North (the DirectInput
  order most such pads and sticks use), 4-11 as in the standard layout,
  axes 0 and 1 the left stick, no right stick, and an axis that has read
  Chromium's released-hat value taken as a hat for the D-pad. What a slot
  learned is forgotten when its pad leaves.

## Consequences

- Two players with pads work on every host the engine has.
- The generic web layout is a guess for pads the browser doesn't know: a pad
  that numbers its face buttons differently gets them in other places. Games
  can still read raw slots and map them; a mapping database keyed by
  `Gamepad.id` is left for when a game needs one.
- The iOS backend is type-checked for `aarch64-apple-ios` but needs a Mac to
  link and run; its slot and mapping rules (`apple_pads.rs`) are tested on
  every host. iOS hardware keyboards are still to be checked on a device.
