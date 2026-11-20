# 0081. A game can be fullscreen on televisions

- Status: Accepted
- Date: 2026-11-19
- Amends: [0080](0080-games-can-be-fullscreen-on-touchscreens.md) (`FullscreenPolicy` becomes a value each kind of device is added to, in place of the `OnTouchscreens` variant)

## Context

A TV's browser (LG webOS, Samsung Tizen, Android TV) shows a game inside its
own bars, as a phone's did before ADR 0080, and its player has no desktop to
want a window on. ADR 0080 let a game ask for fullscreen on touchscreens, but
a TV has no touchscreen: its remote's buttons arrive as keys and its pointer
(LG's Magic Remote) as a mouse, and those are what a desktop has too. Whether
a game wants the whole screen depends on the game and on the device, so each
kind of device must be chosen on its own, not one setting for all. Browsers
don't say what screen they run on; Godot, Emscripten and LÖVE's web builds
have no notion of a TV either (ADR 0080's survey).

## Decision

- `FullscreenPolicy` is a value built from `FullscreenPolicy::WHEN_ASKED`
  (the default) with `.on_touchscreens()` (ADR 0080's behaviour) and
  `.on_televisions()`, read back with `covers_touchscreens()` and
  `covers_televisions()`. Methods that name an intent, rather than public
  flags or an enum with a variant per combination (ADR 0017).
- Under `.on_televisions()` the web host, on a television, requests
  fullscreen at every key press, click or tap while the page is windowed: the
  first, and the first after the player leaves. A TV takes precedence over
  the touchscreen rule when both are chosen, since it covers taps too.
- A television is a browser whose user agent names a TV system (`SmartTV`,
  `SMART-TV`, `Web0S`, `NetCast`, `HbbTV`, `BRAVIA`, `Android TV`,
  `GoogleTV`, `Chromecast`, `CrKey`, `MIBOX`, a Fire TV model `AFT…`), or an
  Android browser with no pointing device at all (`navigator.maxTouchPoints
  == 0` and `(any-pointer: none)`), since many Android TV sets give a phone's
  user agent, every Android phone and tablet has a touchscreen, and a TV's
  remote is a D-pad. Android with a mouse and no touch (Samsung DeX, an
  emulator, Android on a PC) is not taken for one. Read once, at startup.
- The device is placed first: a television the game leaves out stays
  windowed, even one with a touch input when the game covers touchscreens.
- The policy's standing request runs after what the game asked of the same
  gesture (`UserGestures::defer_standing`), now that it can wait for keys and
  clicks too: a file picker the game asked for still comes first.

## Consequences

- A game for the couch gets the whole TV with one call in its config, and a
  game that prefers a window on TVs leaves it out.
- A TV the list doesn't name and that reports a pointer (an air mouse, a touch
  input) stays windowed, as before, and can still use `SetFullscreen(true)`.
  A desktop browser whose user agent was changed to a TV's enters fullscreen
  at its first key press.
- Games written against ADR 0080's `FullscreenPolicy::OnTouchscreens` write
  `FullscreenPolicy::WHEN_ASKED.on_touchscreens()`.
