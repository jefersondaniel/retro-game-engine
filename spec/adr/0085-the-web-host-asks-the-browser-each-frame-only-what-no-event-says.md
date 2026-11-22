# 0085. The web host asks the browser each frame only what no event says

- Status: Accepted
- Date: 2026-11-22

## Context

On a smart TV's browser (Chromium 108 on a 1 GHz in-order 32-bit ARM core)
a call from WebAssembly into JavaScript costs 20 to 30 times what it does on
a desktop, and the web host spent 0.7 to 0.9 ms of a light frame before the
game's frame, mostly asking the browser things that had not changed:
`navigator.getGamepads()` with no pad connected (0.2 to 0.45 ms),
`document.hidden` and `document.hasFocus()` behind `web_sys::window()` and
`document()`, `isContextLost()` three times (about 38 microseconds each on a
TV stick), and `web_sys::window()` again for `devicePixelRatio`,
`performance.now()` and `requestAnimationFrame`.

Godot's web platform samples pads only while `gamepadconnected` and
`gamepaddisconnected` events say one is connected
(`platform/web/display_server_web.cpp`, `process_events`, at `b251066`), and
SDL's Emscripten backend samples them only to update a pad it opened after a
`gamepadconnected` (`src/joystick/emscripten/SDL_sysjoystick.c` at
`d6fbbbe`).

## Decision

- The web host's frame loop asks the browser a question each frame only when
  no event says when its answer changes; otherwise it asks at the frame after
  such an event, and again after a bounded wait, for what the events miss.
  The answer is always the browser's, never one inferred from the event.
- **Pads** are polled every frame while one is connected (buttons and sticks
  send no events). While none is, at the first frame, at the frame after a
  connection event, at the frame after one of the focus and visibility
  events below (a page back from another tab or the back-forward cache may
  be shown a pad with no new connection event), and at least every 500 ms,
  for browsers that send the events late, never, or only once the page has
  asked for pads.
- **`ctx.focused`** is asked at the first frame, at the frame after a window
  `focus`, `blur`, `pagehide` or `pageshow` or a `visibilitychange`, and at
  least every 500 ms (a window `blur` also comes when focus moves into a frame
  inside the page, and the browser window can lose focus while such a frame
  has it, which no event tells the page).
- **Context loss** is asked once a tick, where it is polled; the tick's later
  steps read what the poll found. A loss they alone would have seen is met as
  a loss during the frame's drawing.
- The frame loop reaches the window, `performance` and `navigator` through
  objects looked up once; code that runs on an event or at startup may look
  them up again.
- Still asked every frame: `devicePixelRatio` (no event reports every change,
  a page may redefine it, and the canvas store follows it, ADR 0084),
  `performance.now()` for the input sample's time (event `timeStamp`s and
  `Gamepad.timestamp` can be later than the frame's `requestAnimationFrame`
  time, so the sample is stamped with the clock read after every transition
  it replays), and `Date.now()` for `ctx.time.unix_time()` (deriving it from
  the frame time and a wall-clock origin would miss a clock set by the user
  or the network after load, and time the page clock does not count, such as
  a system suspended with the page shown, until the next read).

## Consequences

- A pad whose browser sends no connection event appears within half a
  second instead of at the next frame, or at the frame after the page comes
  back to the front; with an event, at the next frame as before. A change of focus that no event reports to the page shows within
  half a second.
- New per-frame queries need a reason in their code comment: the event that
  is missing, or why its answer must be fresh each frame.
- The change that brought this rule was not run on a device; the costs
  above are the ones measured before it.
