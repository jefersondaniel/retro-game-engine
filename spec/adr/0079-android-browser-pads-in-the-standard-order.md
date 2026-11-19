# 0079. On Android the web host reads every pad in the standard order

- Status: Accepted
- Date: 2026-11-19
- Amends: [0065](0065-ios-controllers-and-generic-browser-pads.md), [0078](0078-web-host-known-pad-layouts.md) (on Android a pad without the standard mapping is no longer read with the generic layout)

## Context

The web host read a pad the browser gives no `mapping` for with the generic
layout wherever the known-pad tables don't apply, Android included (ADRs 0065
and 0078). That layout is the element order of desktop DirectInput-style
pads: buttons 0-3 as West, South, East, North, no buttons past 11, a hat on
one axis. Chromium on Android never hands a pad over that way. It builds
every pad's `buttons` and `axes` at the standard indices from Android's key
codes and axes (A, B, X, Y on 0-3, the D-pad on 12-15 from the hat axes or
the D-pad keys, sticks on axes 0-3), and sets `mapping` to `standard` only
for pads with a mapping class of their own, pads it knows as XInput ones, or
pads on a list checked by hand
(`UnknownGamepadMappings` in `GamepadMappings.java` and
`HasStandardMappingOnAndroid` in `gamepad_platform_data_fetcher_android.cc`,
at Chromium `1a98f06`, and the same at `102.0.5005.125`). So a phone pad
Chromium has not listed, such as a GameSir X5 Lite (`3537:1116`), read its B
as South, its X as East, its A as West, and no D-pad at all. That pad in
Chrome 102 on Android 9 was seen to hand over what the source says: an empty
`mapping`, 17 buttons and 4 axes, every one at its standard index. Firefox on Android says `standard` for every pad
(`dom/gamepad/android/AndroidGamepad.cpp` at `6d6f414`). Godot's web export
and SDL's Emscripten backend only tell such a pad apart by an `Android`
prefix or subtype in its GUID and have no mapping for it (Godot `b251066`
`platform/web/js/libs/library_godot_input.js`, SDL `d6fbbbe`
`src/joystick/emscripten/SDL_sysjoystick.c`); gilrs's wasm backend applies
no mapping (ADR 0078). None of them reads Chromium's order, so this follows
the browser's source instead.

## Decision

- The web host names the browser's system as Android, a desktop system, or
  other (`BrowserSystem` in `crates/engine-wasm/src/input/browser_system.rs`),
  once. Android is a user agent whose system comment has `Android` as a word
  of its own, with a `navigator.platform` that starts with `Linux`, as every
  Chromium on Android reports and Windows (`Win32`) and macOS (`MacIntel`)
  never do (`navigator_base.cc`, `navigator_id.cc`). A user agent that only
  mentions Android is other.
- On Android a pad without the standard mapping is read with the standard
  layout's indices, the same as one with it, when it has the shape Chromium
  gives every such pad there: 16 or 17 buttons, since the arrays are the
  standard layout's and only the mode button is left out when the pad has
  none (`UnknownGamepadMappings.getButtonsLength`), and at least 4 axes
  (always 4 at `102.0.5005.125`; at `1a98f06` `getAxesLength` adds the axes
  it has no place for). The console says so once per pad.
- A pad of any other shape keeps the generic layout there, as before this
  ADR: the browser is not what it says, and its pads come in a desktop
  system's order. Taking a raw pad for an Android one loses controls that
  worked; missing an Android one only leaves the old reading. The known-pad
  tables are not used under an Android user agent, as before.
- iOS and systems the user agent doesn't name are unchanged: the standard
  mapping when the browser gives it, the generic layout otherwise. WebKit
  gives the standard mapping to every pad with an extended profile
  (`GameControllerGamepad.mm` at `6ff904c`); nothing was found that says
  what order its other pads come in.

## Consequences

- Phone pads Chromium has not listed read in the right places in Chrome and
  the browsers built on it, with their D-pad.
- Chromium puts what Android's key codes say at the standard indices; it
  does not know the pad. A pad whose Android key layout is wrong reads wrong
  here too, as it does in any Android app, and a button with no key code
  among the standard ones (`BUTTON_C`, `BUTTON_Z`, `BUTTON_1` to
  `BUTTON_16`) never reaches a page.
- Axes 2 and 3 are the right stick. In Chromium `102.0.5005.125` nothing
  else is ever there, and two trigger axes always become buttons 6 and 7. At
  `1a98f06`, with its extra axes on, a pad with no right stick gets the axes
  Chromium has no place for from index 2: a lone trigger axis, or a second
  axis of a trigger the pad reports twice. Such an axis reads as right-stick
  motion. With a right stick they come after it, from index 4, unread.
- A desktop browser made to report an Android user agent and a `Linux`
  platform, in front of a raw pad with 16 or 17 buttons and 4 or more axes,
  is still taken for Android and reads that pad in the standard order.
  Device emulation can set all three; nothing else in a page was found to
  tell them apart (`userAgentData.platform` is set by the same call,
  `InspectorEmulationAgent::setUserAgentOverride`).
- Android asking for desktop sites sends a Linux desktop user agent, so the
  host takes it for Linux and reads such a pad with the Linux table or the
  generic layout, as before. Nothing in the page tells the two apart.
- What Chrome hands over was seen on one phone with one pad. The reading
  itself was checked with an emulated pad in headless Chrome, not on a phone.
