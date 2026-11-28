# 0049. An offscreen image capped at the output, and a present filter

- Status: Accepted
- Date: 2026-11-03
- Amended by: [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) (a host may draw the scene larger than its output, presented linearly whatever the present filter); [0100](0100-libretro-frames-no-larger-than-the-screen.md) (libretro follows this rule for its frames under the output size Auto); [0084](0084-the-web-host-lets-the-compositor-scale-a-logical-frame.md) (on the web larger outputs get a store of the logical size that the compositor scales up, and a 1:1 copy is left out)

## Context

Fill cost follows the pixels a frame covers, so the size of what is drawn
decides what a weak GPU can do. `Output` follows the screen, and a large screen
makes a game's layers expensive: four full-screen layers miss 60 fps at 1080p on
a Mali-450. `Logical` ([ADR 0040](0040-logical-render-resolution.md)) fixes that,
but its image is the logical size even on a smaller screen, so a 1280x720 game
on an 888x500 phone computes twice the pixels it shows, and misses 60 fps there.
Its nearest filter also gives uneven pixels at a fractional scale.

## Decision

- `RenderResolution::LogicalCapped` draws into an offscreen image like `Logical`,
  whose size is the logical size limited, per axis, to the content rect of the
  projection fit on this output. Larger outputs get the logical image scaled up;
  smaller ones get an image copied 1:1.
- `ViewportConfig::offscreen_fit` is the one place that chooses the image, for
  both GL backends. The image is always filled: bars belong to the output.
- `PresentFilter::{Nearest (default), Linear}`, set with
  `GameConfig::present_filter` and `Renderer::set_present_filter`, chooses how
  the image is scaled. It applies only to the final copy: sprite textures keep
  their own filters, since blending palette indices gives wrong colors.
- `Output` and `Logical` keep their meaning. Libretro still draws straight into
  the frontend's framebuffer, which already is an image of the logical size.

## Consequences

- A game gets one predictable rule on every screen, with no switch of drawing
  path while a window resizes: the scale reaches 1:1 at the logical size, and
  the image shrinks with the window below it, reallocating as it changes.
- The cost of drawing stops growing with the screen. The final copy and the
  image's memory remain, also when the screen matches the logical size exactly.
- Hosts no longer show the same pixels everywhere below the logical size, as
  `Logical` does. Games that need that keep `Logical`.
- Below the logical size, sprites are sampled as they are in `Output`, so nearest
  sampling drops some art rows and columns.
