# 0084. The web host lets the compositor scale a frame made at the logical size

- Status: Accepted
- Date: 2026-11-21
- Amends: [0040](0040-logical-render-resolution.md) and [0049](0049-capped-offscreen-image-and-present-filter.md) (on the web the final scaling is the compositor's, and the image is left out where it would be copied 1:1), [0060](0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md) (on the web, cleared frames at the logical resolutions can go straight to the canvas) and [0075](0075-repeated-frames-under-both-clear-modes.md) (on that path the canvas holds the last frame)

## Context

Under `RenderResolution::Logical` and `LogicalCapped` the web host drew the
frame into a logical-size image, then scaled it up onto a canvas store of CSS
size x `devicePixelRatio`, which the browser's compositor reads to put on the
page. On a weak GPU that store is what costs: measured under Chromium 108 on
a Mali-450 stick at a 1920x914 page with a probe of the same draws, the
two-pass path made one vsync in 48-50% of frames with a 1280x720 store, and
drawing straight into that store made 82-84%; drawing straight into a
1920x914 store made 36%. The game itself, with both changes below, ran its
scenes at 41-47 fps with 68-76% of frames at one vsync on a 1512x720 store,
against 2-22% before.

A browser scales a canvas onto the page anyway, and MDN's advice for both
speed and pixel art is to keep its store small and its CSS size as is
([WebGL best practices](https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API/WebGL_best_practices),
"Consider rendering to a smaller back buffer";
[Crisp pixel art look](https://developer.mozilla.org/en-US/docs/Games/Techniques/Crisp_pixel_art_look),
with `image-rendering: pixelated`).

## Decision

- Under `Logical` and `LogicalCapped` with `Projection::Letterbox` or
  `Stretch`, the web host caps the canvas store at what puts the content rect
  at the logical size, keeping the CSS aspect ratio, and never makes a side
  larger than CSS size x `devicePixelRatio`, so the compositor only scales up.
  `IntegerScale` and `Output` are not capped.
- While the store is capped, the canvas's `image-rendering` carries the
  present filter: `pixelated` for `PresentFilter::Nearest`, `auto` for
  `Linear`. Otherwise the engine sets none, and the page's CSS applies.
- Where the image would only be copied 1:1 onto the canvas (its size is the
  content rect's and `required_frame_image` is `WhenNeeded`), the scene is
  drawn straight onto the canvas with the same projection, without the image.
- On that path the canvas holds the last frame for `Renderer::repeat_frame`:
  Chromium keeps showing a WebGL canvas until it is cleared or drawn on while
  no framebuffer is bound (`MarkContextChanged`, read at 108.0.5359.128). It
  holds it only when it got the frame as drawn (under the identity present
  color, without an error, on a store of some size), and forgets it when its
  store is resized, its context is made again or reset, the page was hidden
  or left, its size on the page or the device pixel ratio changes, or its
  `image-rendering` changes.
- A repeated frame shows the last frame from the canvas where the frame would
  go straight to it; else from the image, through the present pass (after a
  present color, the image as drawn, as 0060 promises); else from the canvas,
  where the image is needed now but was not kept. A frame that leaves the
  canvas alone draws its prewarm quads into a 1x1 target and ends with a
  `flush`, which in Chromium neither marks the canvas changed nor waits for
  the GPU process, so uploads and the fences of 0071 go on. With nothing
  holding the frame it is drawn as usual, as 0075 says of an image just made.
- The cap and `image-rendering` follow the render resolution, viewport and
  present filter before and after `Game::frame`, so a change made in a frame
  is rendered on a store made for it.

## Consequences

- The fill cost of a logical frame no longer grows with the page: one pass
  into a store of about the logical size, with no image or copy for the usual
  cleared frame.
- The picture's last scaling is the compositor's. Measured in Chrome 155 and
  Firefox headless, `pixelated` scales nearest-neighbour (each store pixel 1
  or 2 device pixels wide at 1.3x, no blending) and `auto` blends, as the
  present pass's two filters do; which columns are doubled can differ by one,
  since the content rect sits at a whole store pixel, not a whole page pixel.
  0040's "same pixels on every host" holds for the frame, not for its
  scaling on the web.
- `canvas.width` and `canvas.height` read the capped store. The store stays
  private to the host (0011); pointer mapping already uses the presentation
  rect and the store together.
- A game that switches to `ClearMode::Never` or a present color after cleared
  frames on the direct path starts from the clear color, not from the frame
  before (0060). If it asks that on a repeated frame, the canvas keeps the
  last frame without the change until the repeats end, where a native host
  shows the kept image with it at once. A game that must draw over the frame
  before, or tint it while repeating, sets `FrameImage::Kept` first.
- Not checked: Firefox's and Safari's sources on the repeated frame. What
  forgets the canvas's frame covers the cases where a browser may drop it
  (a hidden page, a new layer at another size or ratio); no run saw one
  dropped, and a GPU process restart without a context loss is not covered.
