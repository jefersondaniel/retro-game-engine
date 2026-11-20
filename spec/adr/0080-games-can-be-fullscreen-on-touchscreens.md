# 0080. A game can be fullscreen on touchscreens

- Status: Accepted
- Date: 2026-11-19
- Amended by: [0081](0081-games-can-be-fullscreen-on-televisions.md) (the policy is now built with `.on_touchscreens()`)

## Context

Android and iOS apps are always fullscreen (`HostEffect::SetFullscreen` is
ignored there), but the same game in a phone's browser plays inside the
browser's bars, at a fraction of the screen. A browser enters fullscreen only
during a user gesture, and `SetFullscreen` alone can't make a game behave like
an app there: the game isn't told whether the screen is a touchscreen, and the
player leaves fullscreen (Android's back gesture) without the game being told,
so it would have to ask again every frame. Whether that is wanted depends on
the game: one made for a pad or a phone wants the whole screen, a puzzle in a
page may not. Emscripten queues a fullscreen request until the next event
with activation (`src/lib/libhtml5.js` at `4141f85`); Godot's web export
requests it only from the game's own input callback
(`platform/web/js/libs/library_godot_display.js` at `b251066`). Neither has a
setting for touchscreens.

## Decision

- `GameConfig::fullscreen: FullscreenPolicy` says it, at startup like the
  rest of the game's setup: `WhenAsked` (the default, the behaviour before
  this ADR) or `OnTouchscreens`. A named policy rather than a flag, as ADR
  0017 asks.
- Under `OnTouchscreens` the web host requests fullscreen for the canvas at
  each touch or pen lifting on it while the page is windowed: the first, and
  the first after the player leaves. Key presses and mouse buttons don't, so
  a desktop shows the same game windowed. Other hosts treat it as
  `WhenAsked`: Android and iOS are fullscreen anyway, desktops and libretro
  have no touchscreen page to fill.
- The standing request is kept apart from the game's. `SetFullscreen(true)`
  still enters at the next gesture of any kind; `SetFullscreen(false)` leaves
  at once, and the policy enters again at the next touch.
- What the game asks of a gesture comes first: a gesture's activation can be
  used once (entering fullscreen consumes it), so the actions waiting for any
  gesture, such as a file picker, run before the policy's, and the policy
  leaves a touch whose activation is gone for the next one.
- Where the browser has no element fullscreen, as Safari on an iPhone, or
  refuses it, as an iframe without `allowfullscreen`, the touch does nothing
  more and the page stays as it is.

## Consequences

- A game made for phones gets an app's screen on the web with one line of its
  config, and no device detection.
- While the policy is on, a game cannot keep a touchscreen page windowed; it
  chooses `WhenAsked` for that.
- An iPhone still shows Safari's bars. A page can add a web app manifest with
  `"display": "fullscreen"` for players who add it to their home screen; the
  engine doesn't ship one.
