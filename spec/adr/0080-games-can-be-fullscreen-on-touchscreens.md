# 0080. A web page can be fullscreen at every touch

- Status: Accepted
- Date: 2026-11-19

## Context

Android and iOS apps are always fullscreen (`HostEffect::SetFullscreen` is
ignored there), but the same game in a phone's browser plays inside the
browser's bars, at a fraction of the screen. A browser enters fullscreen only
during a user gesture, and the game cannot ask for it on a phone alone: it
isn't told whether the screen is a touchscreen, and the player leaves
fullscreen (Android's back gesture) without the game being told, so a game
would have to ask again every frame. Emscripten queues a fullscreen request
until the next event with activation (`src/lib/libhtml5.js` at `4141f85`);
Godot's web export requests it only from the game's own input callback
(`platform/web/js/libs/library_godot_display.js` at `b251066`). Neither has a
setting for touchscreens. Where a page is shown, and on what device, is the
page's business, as where its content lives already is
(`<meta name="rge-asset-base">`, ADR 0074).

## Decision

- A page opts in with `<meta name="rge-fullscreen" content="touch">`.
  `touch` is the only value. Another value is logged as a warning and
  ignored; without the tag nothing changes.
- With it, each touch or pen lifting on the canvas while the page is
  windowed requests fullscreen for the canvas: the first, and the first
  after the player leaves. Key presses and mouse buttons don't, so a desktop
  shows the same page windowed.
- The page's request is kept apart from the game's. `SetFullscreen(true)`
  still enters at the next gesture of any kind; `SetFullscreen(false)` leaves
  at once, and the page's setting enters again at the next touch.
- Where the browser has no element fullscreen, as Safari on an iPhone, or
  refuses it, as an iframe without `allowfullscreen`, the touch does nothing
  more and the page stays as it is.

## Consequences

- A game made for phones gets an app's screen from its page alone, with no
  code and no device detection.
- A game cannot keep a touchscreen page windowed while the setting is on: it
  is the page's choice, and a page that wants that leaves the tag out.
- An iPhone still shows Safari's bars. A page can add a web app manifest with
  `"display": "fullscreen"` for players who add it to their home screen; the
  engine doesn't ship one.
