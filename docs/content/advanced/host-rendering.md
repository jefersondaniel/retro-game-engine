+++
title = "Present a frame and recover graphics"
description = "Connect a retained scene to a surface, check the fitted picture and handle a graphics reset."
weight = 135
+++

The [two-frame host test](@/advanced/writing-a-host.md) can pass
without drawing a pixel. To take it further, give your host a surface
(a place to put pixels) and a drawing backend. Start with a game that
keeps a shape near each corner and moves one more across the middle.
The corners let you check the fit. The moving shape tells you whether
you're still showing an old frame.

Keep the platform code in your host. The game owns the scene through
`ctx.renderer`. The host owns the surface, the last picture and any
copies of textures on the graphics device. This split matters when a
window changes size or the device loses those copies.

## Decide which size you need

Before taking the renderer from `RuntimeBuilder`, get the limits of
your drawing backend. Pass its capabilities in `RendererConfig` along
with the game's viewport. The viewport combines the game's internal
size and its projection rule. Keep three sizes separate.

| Size | Use it for |
| --- | --- |
| Logical viewport | Positions the game draws in |
| Render target | How many pixels the backend draws into |
| Physical output | How many pixels the host can show |

For example, a 320 × 180 game fitted at a uniform scale inside
800 × 600 can occupy 800 × 450 pixels. Center it and you have 75
pixels above and below. A pointer halfway down the top bar is outside
the picture. Stretching the entire window back to 320 × 180 would
turn that point into a hit inside the game.

Measure the drawable area in physical pixels. Use the viewport's
`fit_to_physical_output` and take `content_rect_physical` from that
fit. Recompute it when the output or viewport changes. Give
[pointer sampling](@/advanced/host-services.md) the same dimensions
and projection. If a resize arrives between drawing and presenting,
keep the picture and the dimensions it was drawn for together.

## Draw, then present

A useful first implementation follows the [CPU renderer](@/advanced/cpu-renderer.md).
In your host, use `rge-soft` (imported as `engine_soft`) from the
same release. Keep a `SoftRenderer`, an `Image` and a `Presenter` across frames.
The native desktop CPU path does the following after the game returns.

1. Use `Image::size_for` with the renderer, its render resolution and
   the physical output. Pass the resulting size and retention choice
   to `Image::draw`. Keep the returned statistics for the next
   `FrameContext`.
2. Remember the fitted rectangle, the clear color for the bars and
   the present color alongside the picture. Drawing into the image
   alone doesn't update the window.
3. Acquire the window buffer, put the picture into its fitted rectangle
   and fill the bars. The CPU path uses nearest filtering. Submit the
   buffer to the window system. If either window dimension is zero,
   this path skips presentation and keeps the game and audio advancing.

For a blank window, inspect the image before the copy. If the corners
are there, check the destination rectangle, pixel order and final
buffer submission. If the image itself is empty, check the scene and
the render target size first. Count game calls, draws and successful
presents separately. A game frame counter alone can't distinguish
those failures.

## If you supply the drawing backend

Start with `engine::host::extract_render_primitives_into`. Build a
`RendererOutputContext` from the projection fit with
`from_projection_fit`. Reuse one `RenderPrimitiveScratch`. Extraction
can prepare text, so include it in your rendering time.

Consume `drawn()` in order. Its positions already include layer
transforms. Applying the camera again can make a scrolling layer move
twice as far. Process `prewarm()` afterwards as uploads only. Drawing
the entire scratch slice can put pictures on screen that the game
only asked you to prepare. Clear the scratch after use to release the
references while keeping space for next time.

Once that works, a backend that caches geometry can use
`begin_render_frame` with a persistent `RunList`. A run is a group
of draws the renderer hands over together. Compare its key and stamp
with the cached copy to decide whether to reuse the geometry.
For new or changed geometry, `extract_run_into` appends to your sink.
Clear a reused vector before refilling it. For freshly extracted
geometry, apply the returned `RunExtraction::transform`. Clipping or
text snapping can change whether extraction has already applied the
transform to the positions. The run list reflects the previous
extraction, so use `RenderRun::transform` only for cached geometry.
Apply the current `RenderRun::color` in both cases. A layer can scroll
or fade without changing its run's key or stamp. Finish with
`extract_prewarm_into`.
Compare the same moving scene on both paths before relying on reuse.

If the GPU reads texture pages after submission, report submissions
and actual completions through `record_gpu_submission` and
`record_gpu_completion`. Poll completions before installing new
images. Returning from a draw call alone doesn't tell you the device
has finished reading a page.

## Recover without restarting the game

For a requested reset, the native loop records the request and handles
it before a later game frame. Follow that boundary in your host.

1. Stop using the old device objects. Restore a usable context if it
   was lost. Discard cached device state and any picture you can no
   longer repeat. The desktop CPU path calls `Image::forget` so the
   next draw rebuilds the picture.
2. Call `refresh_renderer_backend_caps_for_reset` on the existing
   renderer with the current limits. This checks the logical viewport
   and rebuilds layer data. A smaller texture limit can change image
   tiling. If the viewport exceeds the new limit, report the error
   before calling the game.
3. Give the same adapter `on_graphics_reset` with zero `dt` and a
   fresh list of host effects. Apply its rumble and effects. Honor
   quit before starting another frame. Keep the game's state and its
   existing resource owner.

Trigger a reset while the middle shape moves. Check for one callback,
the original corner shapes and continued motion from the same game
state. If the corners disappear until something moves them, check
whether the backend reused a picture or buffer it discarded. Record
a requested reset and a real context loss as separate
[host checks](@/advanced/host-verification.md). Only the latter
exercises platform recovery.
