# 0088. The web host fences only the submissions a placement may need

- Status: Accepted
- Date: 2026-11-22
- Amends: [0071](0071-no-writes-into-textures-the-gpu-may-be-reading.md) (on the web, a fence no longer follows every submission)

## Context

ADR 0071 has every host with fences make one after each submission and poll
the pending ones before each frame. In the browser each of those calls
crosses from WebAssembly into JavaScript. On a smart TV's browser (Chromium
108, 32-bit ARM, WebGL 2), a page that timed every WebGL call found about
four fence calls a frame (`fenceSync`, `getSyncParameter` twice,
`deleteSync`), 0.30 to 0.46 ms of a frame of about 10 ms, in menus and in
play alike, on a device that misses 60 frames a second.

What the fences find out is read only when the renderer places texels into a
page (an image offered to an atlas, a palette row, a glyph), and by
`AtlasMemory::idle_free_bytes`. In steady play nothing is placed for long
spells. wgpu's GLES backend also fences each queue submission and polls the
pending fences in order (`wgpu-hal/src/gles/fence.rs` at `38bb981`); there a
call into the driver costs next to nothing.

## Decision

- The renderer counts placements into pages, whichever page takes them:
  atlas images (refused ones included), palette rows written and glyphs.
  Hosts read the count with the hidden `host::texture_page_placements`.
- The web host fences a submission when the count grew since its last
  fence (while four fences wait, at the first submission after that it
  can), and otherwise every 16th submission. A fence covers every
  submission before it, so a skipped fence makes completion known later,
  never earlier. The first submission of a context is fenced.
- Pending fences are polled at the start of every tick as before; with none
  pending nothing is called.
- The bound: a submission is covered by a fence at most 15 submissions
  after it, and by the one right after it when its frame placed texels.
  That one is known finished as soon as with a fence each frame, and any
  other at most 15 frames later (a quarter of a second at 60 Hz). So the
  first placements after a quiet spell may open a page, or write into a
  busy one, where fresher news would have found an idle page.
- Native and libretro hosts keep a fence after every submission.

## Consequences

- A steady frame that places nothing averages a quarter of a fence call
  (one fence, its polls and its delete in 16 frames); a frame that places
  texels costs what every frame cost before.
- `AtlasMemory::idle_free_bytes` read on the web between placements may count
  a page as busy up to 15 frames longer than on other hosts.
- WebGL 1 is unchanged: it has no fences.
- Not yet measured on a device; the costs above are the ones measured before
  the change.
