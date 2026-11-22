# 0071. No writes into textures the GPU may still be reading

- Status: Accepted
- Date: 2026-11-11
- Amended by: [0088](0088-the-web-host-fences-only-submissions-a-placement-may-need.md) (the web host fences only the submissions after which texels were placed, a context's first, and one in sixteen otherwise)

## Context

GPUs run behind the calls that feed them. Tile-based GPUs, which most
phones and TV sticks have, draw a frame well after its calls are made: the
Mali and PowerVR drivers keep two or three frames in flight. A texture a
submitted frame samples is still in use while the next frame is prepared.
When a call writes into it then, the driver must keep the old contents for
that frame. It either waits for the frame to finish, or copies the texture
and writes into the copy. Arm calls the copy resource ghosting ([Mali
performance 6](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/mali-performance-6-efficiently-updating-dynamic-resources));
Imagination's guidance describes both the wait and the copy
([PowerVR](https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-not-update-data-buffers-mid-frame.html)).
A copy costs the whole texture, however small the write.

Atlas pages (ADR 0043), palette pages (ADR 0030) and glyph pages take new
texels while they are drawn: a game that adds images during play writes
into pages that every frame samples. On a Mali-450 TV stick (GLES 2), a
game that streams sprites into 2048-texel indexed pages during play had
about one such write a frame in its first seconds. Each cost about 56 ms of
CPU inside the GL calls, whether it wrote a few hundred bytes or 40 KB.
241 of the 1034 frames of 30 s came late. With 512-texel pages the same
writes cost 5 to 17 ms and almost no frame came late, which supports the
copy reading. Smaller pages only make each copy smaller, though.

Something else made it worse. The residency plan placed a texture's upload
before the first draw of its newest revision. A draw kept from an earlier
frame, sampling an older revision, could come first, so a frame sampled a
page and then wrote into it.

Precedent: Arm recommends updating only resources no pending frame uses,
and finding out which those are with fences, not with a guessed frame
count. WebRender and other streaming texture caches stage updates and
upload them before the frame's draws. The GL family has fences in GL 3.2
and `GL_ARB_sync`, GLES 3.0 and WebGL 2. EGL has `EGL_KHR_fence_sync`,
which the GLES 2 TV stick above has.

## Decision

- **Hosts report submissions.** After each render, the host reports a
  submission (`host::record_gpu_submission`): a serial that grows with every
  submission of its GPU context, and the ids of every texture the frame's
  plan samples. A render that failed part way is reported too, as what ran
  before the failure may still be on the GPU. Listing more textures than
  were drawn is safe.
- **Fences report what finished.** Where the context has fences, the
  renderer inserts one after each submission and polls it without waiting.
  Hosts poll before the game's frame (`poll_gpu_completion`), and the
  renderer polls again when it renders. A signalled fence reports its
  serial (`host::record_gpu_completion`). Fences are GL sync objects on
  GL 3.2, `GL_ARB_sync` and GLES 3.0, and WebGL 2 `fenceSync` in the
  browser, seen signalled on a later animation frame. At most four fences
  wait at once, and a later fence covers the frames in between. A fence
  that can't be made reports nothing.
- **No EGL fences.** On the Mali-450 stick, an `EGL_KHR_fence_sync` fence
  after each frame made every frame wait about 4 ms more inside the
  present pass: 1281 frames in 30 s instead of 1559. GLES 2 contexts
  therefore have no fences.
- **Busy textures.** A texture is busy while a submission that sampled it
  isn't known to be finished. Without fences nothing is known to finish,
  so a texture stays busy from its first draw on. Nothing guesses the depth
  of the GPU queue. Serials belong to a context: a report from a new
  context, or after the renderer deleted all its textures, forgets the old
  ones.
- **Placement prefers idle pages.** Atlas pages take an image only on a
  page that isn't busy, and only such pages grow. When no idle page has
  room, a new page opens. That stops once four busy pages already have room
  for the image: then the image goes on the smallest of them. Palette pages
  work the same way, with two busy pages with free rows. Glyph pages do too,
  with two, and also when their page limits allow no new page, so text
  never loses a letter to this. Each write into a busy page is counted
  (`Renderer::busy_texture_writes`).
- **Admission within a limit** (ADR 0070) refuses rather than writing into
  a busy page. A cache then frees a page and tries again, which costs no
  copy. `AtlasMemory::idle_free_bytes` gives the free bytes of the pages no
  frame is reading, the room an image can take now.
- **An atlas may ask for smaller pages.** `Renderer::create_atlas_with(
  AtlasConfig { page_size })` takes a power of two from 256 to 2048 texels;
  `create_atlas` keeps 2048. Smaller pages free less at a time when a cache
  empties them, and cost less in the writes that still go into a busy page.
- **Uploads come before a texture's first draw.** The residency plan puts
  each texture's upload at its first use in the frame, with the newest
  revision any use wants. If a drawn batch uses the texture, the whole
  upload is required, prewarm texels included (ADR 0069 otherwise paces
  prewarm), so it never lands on a texture the frame has already sampled.

## Consequences

- With fences, a page is written only once the GPU is done with it. On a
  host without fences, a drawn page takes no new images until it empties.
  The spare busy pages bound what that wastes, and past them writes go into
  busy pages and are counted.
- More pages may be open at once while the GPU reads the others. That is at
  most the spare pages per atlas, and fewer where fences return pages
  quickly.
- A drawn texture whose upload carries prewarm texels may exceed the
  frame's upload budget.
- Standalone images are unchanged: each is a texture of its own, written
  once when made.
- The default page size is unchanged (2048 texels).

## Measurements

The same 30 s of a fight on the GLES 2 Mali-450 stick, from its first tick,
with a sprite cache of 32 MiB that fills during play. Intervals over 25 ms
count as late.

| Build | Frames | Late | Worst | Peak resident |
|---|---|---|---|---|
| Before, 2048-texel pages | 1219 | 207 | 77 ms | 291 MB |
| Before, 512-texel pages | 1560 | 4 | 35 ms | 254 MB |
| This, EGL fences, 2048 | 1281 | 64 | 52 ms | 234 MB |
| This, no fences, 2048 | 1559 | 31 | 60 ms | 274 MB |
| This, no fences, 512 | 1564 | 5 | 31 ms | 228 MB |

On a GLES 3 Adreno 308 phone with GL sync fences and 512-texel pages: 1793
frames, none late, and 9 writes into busy pages. On a GLES 3.1 Mali-T720
phone, which runs that fight at about 43 frames a second either way, GL sync
fences cut writes into busy pages from 224 to 7 and changed no frame time
beyond noise.
