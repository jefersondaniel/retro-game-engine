# Backlog

This file lists meaningful work that was deliberately deferred. It is not a task
tracker for every nice-to-have idea; it keeps postponed scope discoverable so it
is not rediscovered from scratch. [`roadmap.md`](roadmap.md) decides which of
these come next.

## How To Use

- Add an entry when a change deliberately defers work that later changes are
  likely to rediscover. Update it when a change narrows it.
- Keep entries short. Link the source: an ADR, a PR, or an archived plan in
  `archive/plans/`. Plan ids such as `0027.06` refer to the archive.
- When an entry is finished, move it to **Closed** as one line citing the PR or
  commit.
- `Open (v1)` marks work planned before the first public launch.
- `Open (high priority)` marks work to pick up ahead of other open entries,
  such as a spike whose outcome decides an ADR. The roadmap orders it.
- This file does not override `principles.md` or the ADRs. If an entry
  conflicts with them, fix the entry.

## Entry Schema

```markdown
### Short Deferred Item

- Status: Open | Open (v1) | Open (high priority) | In progress (PR #N)
- Source: ADR NNNN, PR #N, or an archived plan
- Deferred because: One sentence explaining why it was deferred.
- Revisit when: Concrete trigger that should bring it back into scope.
- Notes: Optional constraints or likely reference anchors.
```

## Rendering and GPU

### Atlas Compaction

- Status: Open
- Source: [ADR 0043](adr/0043-explicit-atlases.md), [ADR 0068](adr/0068-atlases-reuse-freed-space-and-free-what-nothing-draws.md), `crates/engine-core/src/renderer/atlas_pages.rs`
- Deferred because: ADR 0068 made unloaded cells reusable, so pages level off instead of growing. Under churn the cells left free are scattered: a cache capped by `AtlasMemory::page_bytes` holds about half its cap in images (median 0.45–0.52 over 59 large real sprite sets, worst 0.25), against 0.71 when a set is packed at once. Moving the live images of a sparse page into other pages' free cells would close that gap, at the cost of copies and region uploads during play, and of layers drawing from the moved images being extracted again.
- Revisit when: A game's cache is limited by memory and measured to miss for want of space that this would give.
- Notes:
  - Moving an image changes only its slot: items name images, not texels, so the game needs no change.
  - The first image of a new page uploads the whole page, including rows not used yet. Creating the texture empty and uploading only the used rows would make that smaller ([ADR 0045](adr/0045-region-texture-uploads.md) uploads only the cells added to pages already resident).
  - All pages of a large atlas upload in the first frames after loading, paced by the upload budget, so some sprites appear a frame or two late unless the game prewarms them (ADR 0033).
  - A page whose new revision does not fit a frame's upload budget is deferred (rare since region uploads are small), and every draw from that page (atlas page or palette page) is skipped for that frame, not only the draws of the image or palette that changed. Glyph atlas pages already behave this way (ADR 0020). Options: draw unchanged regions and rows from the stale resident, or grant revision uploads of pages drawn this frame ahead of first uses.
  - After a graphics reset lowers the maximum texture size below a page's size, the page takes no more images and its sprites draw through tiles until its images are unloaded; meshes on its images draw only if they need a standalone copy.

### Cheaper Index Page Writes

- Status: Open
- Source: [ADR 0091](adr/0091-indexed-images-from-a-lent-buffer-with-a-known-largest-index.md), `crates/engine-core/src/renderer/atlas_pages.rs`
- Deferred because: ADR 0091 removed the largest-index scan and the buffer per image from making many indexed images; the rest of the cost is the atlas page, measured with the same caller's decoder on ARMv7 phones and in a low-end browser.
- Revisit when: Loading a large indexed set into an atlas is measured to take too long on the slowest devices.
- Notes:
  - Writing a cell makes two one-texel gutter copies per row: 6 to 18% of the write, 69% for images with short rows.
  - Done: a page is no longer built as a `Vec` and copied by `Arc::from` when it is made or grown, nor copied twice when a host still holds it. Each is one allocation of the shared buffer (zeroed, with the old rows copied in on growth), so the peak is the page once when it opens and the old and new page when it grows, where it was two and two and a half pages; in WebAssembly, whose memory never shrinks, that peak was kept for good.
  - A page a host still holds is copied whole on the next write (`AtlasPage::write`); that copy is what keeps the held snapshot unchanged.
  - `tools/indexed-image-bench` times creation per pixel, in an atlas and with textures of their own.

### Typed Errors For Pictures, Sounds And Fonts

- Status: Open
- Source: [ADR 0047](adr/0047-missing-assets-fail-with-asset-not-found.md)
- Deferred because: `Renderer::image_error`, `font_error` and `Audio::sound_error` return `Option<String>`, so a missing picture, sound or font cannot be told apart from a broken one with `AssetNotFound`. Binary assets and `load::<T>` keep the typed error, which covers searching for files.
- Revisit when: A game needs to search folders for pictures, sounds or fonts, or to react to a specific failure of one.
- Notes:
  - Return `Arc<anyhow::Error>` from those calls, as `Assets::error` does.
  - Streamed music on the web is not fetched at load time, so a missing streamed file cannot report `AssetNotFound`.

### Ranged Read Refinements

- Status: Open
- Source: [ADR 0048](adr/0048-honest-ranged-reads.md), issue #32
- Deferred because: One whole transfer per file is acceptable for a game that keeps what `take_binary_range` returned, and no game has asked for the rest.
- Revisit when: A game reads large files from servers that ignore `Range` and cannot afford the whole transfer, or reads so many ranges that opening a file per read shows up.
- Notes:
  - Streaming the reply and aborting when a `200` arrives stopped the transfer at 131 KB of 32 MiB in both browsers (issue #32). A game that does not need the rest could opt out of it.
  - Directory and APK sources open the file on each read.
  - Cancellation, priority and a concurrency limit for ranged reads; a game can queue its own requests for now.

### Culling Refinements

- Status: Open
- Source: [ADR 0046](adr/0046-culling-at-extraction.md), `crates/engine-core/src/renderer/extract/cull.rs`
- Deferred because: Culling tests every item of a rebuilt layer run, after it is emitted. That keeps bounds exact with little code, and layer runs are rebuilt only when they change or the camera moves half a screen.
- Revisit when: A game with many thousands of items per layer sees rebuild spikes, or off-screen text spends its glyph budget.
- Notes:
  - Spatial partitioning per layer, keeping draw order (items of different cells interleave by `z`).
  - Rebuild only the index list of a moved layer from cached per-item bounds, instead of extracting it again.
  - Skip glyph rasterization for text wholly off screen (`prepare_text_for_rendering` prepares every text).
  - Test bounds before building quads, to skip texture resolution and tiling for culled items.
  - Let culled items keep their textures resident, if scroll-in pop shows up in games that do not prewarm.

### Advanced 2D Renderer Features

- Status: Open
- Source: [ADR 0009](adr/0009-retained-mode-renderer.md), [ADR 0026](adr/0026-gl-family-baseline-with-core-profile.md)
- Deferred because: The renderer covers sprites, atlases, palette variants, textured meshes, blend modes, rectangular clipping, color transforms, and per-image linear filtering and premultiplied texels ([ADR 0062](adr/0062-premultiplied-alpha-textures-and-image-filters.md)); other primitives were not needed yet.
- Revisit when: A game or helper needs any of these:
  - binding several atlas pages per draw (OpenGL ES 2 and WebGL 1 guarantee 8 fragment texture units), so sprites of different atlases interleaved in depth can share a batch;
  - reordering non-contiguous state;
  - texture arrays, materials, or custom shaders;
  - general render targets and post-processing (the logical-resolution presentation target is done, [ADR 0040](adr/0040-logical-render-resolution.md), and keeps frames that are not cleared, [ADR 0060](adr/0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md); a smooth upscale filter for it is open);
  - untextured geometry or a solid-color source;
  - full color matrices.
- Notes: Keep CPU mirrors for reset safety and WebGL details out of `engine-core`. Features above the WebGL1/GLES2 baseline must be optional paths ([ADR 0026](adr/0026-gl-family-baseline-with-core-profile.md)).

### Meshes Over Tiled Images

- Status: Open
- Source: [ADR 0041](adr/0041-explicit-image-shrinking.md), `crates/engine-core/src/renderer/extract/primitives.rs`
- Deferred because: A mesh over an image larger than the maximum texture size now warns once and games shrink or split the image themselves; drawing it exactly needs triangle clipping, which no game has asked for yet.
- Revisit when: A game needs full-detail mesh pictures larger than 4096 pixels on devices with that limit, and shipping smaller or split pictures is not enough.
- Notes:
  - Clip each triangle against the tile grid in texture space (Sutherland-Hodgman), re-triangulate each piece, and remap its UVs to the tile it falls in; draw one sub-mesh per tile from the tiles `TileCache` already builds for sprites.
  - The clip depends only on geometry, UV rectangle, and tile size, so cache it like tiles; moving the mesh costs nothing. Nearest sampling plus identically computed shared clip vertices keeps the result seam-free, as with sprite tiles.
  - `TextureWrap::Repeat` also needs cuts at every whole-image period, so pieces grow with repeat count; cap them and keep the warning beyond the cap.
  - Godot never drew meshes over oversized textures: 3.x `LargeTexture::get_rid()` returned an empty RID, and 4.x removed the class.

### Geometry Upload Budgeting

- Status: Open ([issue #45](https://github.com/jefersondaniel/retro-game-engine/issues/45))
- Source: [ADR 0020](adr/0020-per-frame-texture-upload-budget.md), plan [`0027.04`](archive/plans/0027.04-gl-frame-target-state-commands.md)
- Deferred because: Unchanged layer runs send nothing and a changed run replaces only its own buffers ([ADR 0052](adr/0052-a-gpu-buffer-per-layer-run.md)), so a change costs what its own layer holds. A layer with one busy item among many still sends the whole layer.
- Revisit when: A scene with a large layer where few items change each frame shows upload cost.
- Notes:
  - Candidates: splitting a large layer's run across several buffers, so a change replaces one piece. Patching a range inside a buffer is not a candidate on its own: it costs time proportional to the buffer's size on Mali-450 and Adreno 308 ([measurements](references/geometry-upload-measurements.md)).
  - One index buffer shared by all runs of quads would cut the buffer count in half and avoid index uploads, as LÖVE does (`Graphics::createQuadIndexBuffer` in `src/modules/graphics/Graphics.cpp`, commit ef388d4).
  - One item changing on a layer of 8,000 still costs 30 to 45 ms on our low-end devices, most of it extraction, not upload ([measurements](references/layer-rebuild-measurements.md)). [Issue #43](https://github.com/jefersondaniel/retro-game-engine/issues/43) tracks the next steps: primitives that share their texture, then splitting a large layer's run into pieces.
  - A per-frame budget on geometry looks unnecessary: uploading was at most 7% of those frames. Textures of unloaded images and destroyed atlases are deleted in the next frame ([ADR 0043](adr/0043-explicit-atlases.md)); the resident byte budget covers the rest ([ADR 0030](adr/0030-gpu-palettes-atlases-and-large-images.md)).

### Software Renderer Mesh Follow-ups

- Status: Open
- Source: `crates/engine-soft/src/mesh.rs`, `crates/engine-soft/src/meshes.rs`, [ADR 0092](adr/0092-a-cpu-renderer-and-a-host-for-gpu-less-sticks.md), [ADR 0094](adr/0094-a-meshs-geometry-has-a-revision.md), [ADR 0095](adr/0095-the-cpu-renderer-draws-desktop-and-libretro-games.md)
- Deferred because: Meshes are drawn exactly, and the cases games draw most (flat meshes, upright strips and rectangles) at about the cost of sprites; the rest is correct and slow, and nothing measured needs it yet.
- Revisit when: A game draws one of these often enough to cost frames on a CPU-rendered device.
- Notes:
  - Perspective whose weight changes along a row divides twice at every pixel, so that a coordinate all corners share comes out as exactly that: about 165 ns a pixel on a Cortex-A7. Subdividing rows was left out because a small error picks another texel, which with a palette is another colour; it would have to be shown to pick the same ones.
  - Corners of different colours go through the floating-point colour stage, a row at a time. An integer loop for the common case (straight alpha, alpha blend, no colour transform) is the first step.
  - Setup is 2 to 3 µs a triangle, every frame, also for a mesh that did not change; `MeshGeometry::revision` would let it be kept.
  - A triangle that is not half of an upright rectangle tests its edges every row and has a run of pixels of its own.
  - Corners further than 2^40 pixels from the frame are not drawn, and linear filtering is not implemented, for meshes as for quads.
  - The test that says a triangle's planes can be trusted allows for sixteen roundings where nine can happen, so it sends some triangles to the slow corner path that did not need it: one reviewer's case is a ribbon 2,000 pixels long and one wide along the frame's diagonal with 64 repeats of a 1,024-texel texture. `FrameReport::mesh_triangles_from_corners` counts them.
  - A triangle worked out from its corners adds them up in `f64`. When its corners are too far apart along a repeating texture to be brought near zero together (one 2^54 texels from the others), a pixel is placed only as finely as an `f64` holds a number that size. A reviewer's case: corners at -2^54, -2^54 + 2^30 and 1.5 texels of a two-column texture; a pixel a third of the way along the edge between the first two is at 1⅓ once wrapped, column 1, and shows column 0. Exact there would take the repeats counted in integers at every pixel. The other reviewer found nothing blocking; no mesh a game draws has an edge of a billion repeats.

### Software Renderer Vector Loops For Other Processors

- Status: Open
- Source: `crates/engine-soft/src/span/wide.rs`, `crates/engine-soft/src/span/levels.rs`, `crates/engine-soft/src/span/x86.rs`, `crates/engine-soft/src/span/neon.rs`, [ADR 0093](adr/0093-the-cpu-renderers-vector-loops-are-neon-assembly-for-32-bit-arm.md), [ADR 0097](adr/0097-vector-loops-for-other-processors-are-the-compilers.md)
- Deferred because: 32-bit ARM has its loops in NEON assembly and x86-64 has loops the compiler vectorises, with AVX2 chosen at run time and the colour stage in AVX2 intrinsics. What is left was not needed by a machine anyone has measured on.
- Revisit when: The renderer is to run where frame time matters on 64-bit ARM, RISC-V or wasm, or on an x86-64 processor without AVX2 (older and low-power ones, which are the likeliest to have no working OpenGL).
- Notes:
  - The colour stage (`Recolour`) without AVX2 is the compiler's, at 3 to 5 ns a pixel on a 13th-gen Core i5 against 0.4 to 0.7 with AVX2: it multiplies in 32 bits because it does not find `pmulhrsw`, which SSE2 lacks anyway. Written by hand for SSE2 it would need that multiply built from `pmulhw` and `pmullw`.
  - 64-bit ARM and wasm run `wide.rs` as their compilers vectorise it, which has not been measured on either. `cargo run --release -p rge-soft --example kernel_bench` on the machine gives a number for each loop beside a pixel at a time; a loop no faster than that is one the compiler left scalar. 64-bit ARM cannot assemble `neon.rs` (the syntax differs) and has stable intrinsics. Wasm has no run-time detection: `simd128` is a build setting, and the web host is not required to have it.
  - The palette loops (`look_up`, the indexed blends) are lookups a pixel at a time on every processor.
  - A compiler update can turn a loop scalar without failing a test. Run `kernel_bench` when the toolchain changes.
  - The tests compare each copy of each loop with its single-pixel function, and only a processor that has a level runs that level: AVX2 on an x86-64 machine with it, the NEON assembly on an ARM device.
  - Tuned to the Cortex-A7 and not tied to it: the band size (a 32 KiB data cache) and the float-to-fixed conversions that avoid library calls on ARMv7.

### CPU Renderer Follow-ups

- Status: Open
- Source: `crates/engine-native/src/app/graphics.rs`, `crates/engine-native/src/app/soft.rs`, `crates/engine-libretro/src/soft.rs`, `crates/engine-soft/src/present.rs`, [ADR 0095](adr/0095-the-cpu-renderer-draws-desktop-and-libretro-games.md)
- Deferred because: The CPU renderer draws desktop and libretro games by the person's choice and when OpenGL is missing, which is what was asked for. The rest is either wider than that or was not run.
- Revisit when: A game needs one of these, or the CPU renderer is to be relied on somewhere listed as not run.
- Notes:
  - A game cannot ask for a renderer or refuse the fallback. SDL lets the application name its driver; a game that depends on linear filtering has a reason to refuse, and one made for weak machines a reason to prefer the CPU. When it comes, name the choice by intent (hardware or software), not by graphics API, and decide whether a game wants a renderer or a capability such as filtering: those are different APIs.
  - Not filtered: `TextureFilter::Linear` draws as nearest and `PresentFilter::Linear` scales as nearest.
  - The web, Android and iOS hosts are OpenGL only. The web would show the frame with a 2D canvas.
  - The desktop copies the whole picture to the window every frame, changed or not. `softbuffer` reports a buffer's age, which would let a still frame be skipped once pacing does not depend on presenting.
  - Not run: X11 and macOS; Windows itself (the MSVC build passes the desktop smoke under Wine); a window minimised or hidden on Wayland. There no frame callback arrives, winit holds back the redraw, and the frame loop, which is also what refills the sound, waits: read from the source, not seen. a libretro frontend other than RetroArch on Linux (1.22.2, under its `gl` and `vulkan` drivers); a frontend that refuses XRGB8888.
  - The desktop host presents with a timer where there is no compositor callback, so a frame can be shown twice or skipped against the display's own refresh.
  - `frame-stages` records nothing of the CPU renderer's own stages, which are `FrameReport::phases`.
  - A display that offers no OpenGL configuration is known by a panic caught on the way out of `glutin-winit`'s picker, which has no other way to say so. A program built with `panic = "abort"` ends there, with either renderer chosen as `auto` or `opengl`, as it did before there was a fallback. Choosing the configuration without that picker would remove the panic.

## Text

### Advanced Text Rendering

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md)
- Deferred because: TTF layout is one codepoint to one glyph with horizontal kerning, and output-scale handling uses `1/64` scale bins; there is no shaping or typography stack.
- Revisit when: A game needs shaping (HarfBuzz-class), fallback fonts, locale-aware wrapping, rich text, UI widgets, subpixel/LCD antialiasing, MSDF text, or tuning of the scale-bin cache from real examples.
- Notes: Reuse the shared render-quad seam. The Kenney TTF fixtures have no non-zero kerning pair, so stronger kerning tests need a new committed fixture.

### Bitmap Font Palette Selection per Text

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md), `crates/engine-core/src/font/bitmap.rs`
- Deferred because: Indexed bitmap font pages convert to RGBA when the font is built, so each palette of the same font needs its own `Font`. Measurement (`Renderer::measure_text`, `text_size`), per-item `scale(Vec2)`, and TrueType collection faces are done.
- Revisit when: A game draws one bitmap font in many palettes and the per-palette fonts cost too much memory.
- Notes: Keep pages as indices and draw through the indexed-image palette path (ADR 0012), choosing the palette row per `Text`.

### Broad Bitmap Font Format Coverage

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md), plan [`0017.03`](archive/plans/0017.03-bitmap-font-mugen-example.md)
- Deferred because: The example parses only one legacy FNT v1 bitmap font layout and the 8-bit RLE PCX shape its fixture needs.
- Revisit when: A game or helper needs BMFont/AngelCode, alpha-mask bitmap text, other PCX variants, or a public font-format helper crate. Formats tied to one game's content ecosystem (such as fonts stored inside a sprite archive) are out of scope; the engine is general-purpose.
- Notes: Parsers stay in helpers. Convert every format to `BitmapFontData` before creating a `Font`.

## Assets and Loading

### Advanced Asset Path and Processing Infrastructure

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md)
- Deferred because: Virtual paths cover the asset root and parent-relative dependencies only.
- Revisit when: A game or helper needs subasset labels, hot reload, asset processors or meta files, or remote source routing.
- Notes: Keep paths virtual and host-owned. Loaders never get raw filesystem access. Sources, path case policy, metadata queries, and ranged reads are decided in [ADR 0039](adr/0039-asset-sources-and-queries.md); writable sources and an IndexedDB fallback for browsers without the origin private file system remain.

### User Content Follow-ups

- Status: Open
- Source: [ADR 0039](adr/0039-asset-sources-and-queries.md), `crates/engine-wasm/src/user_content.rs`
- Deferred because: `user://` covers reading player content on every host. Browsers without the origin private file system (or without writable streams) cannot import, folders dropped on the canvas are skipped, and games cannot delete imported files or learn the import progress.
- Revisit when: Players report a browser that cannot import, or a game manages its imported content.
- Notes:
  - IndexedDB fallback for browsers without the origin private file system.
  - Dropped folders through `webkitGetAsEntry`.
  - A remove operation and import progress events.
  - Libretro: game-declared content extensions, so a frontend can load a user file directly instead of a `.rge` marker.

### Archive Sources Read From Another Source

- Status: Open
- Source: [ADR 0039](adr/0039-asset-sources-and-queries.md)
- Deferred because: A mounted `AssetSource` answers synchronously and cannot read files from another source, so a game loads an archive's bytes with `load_binary` and mounts a source over them; the archive stays in memory while mounted. Browser `user://` reads are asynchronous, so a synchronous reader over another source's file does not work on the browser main thread.
- Revisit when: A game needs archives too large to hold in memory, especially in a browser.
- Notes: Options include mounting a source over a `Read + Seek` view of another source's file on load threads (native, libretro), and origin private file system sync access handles from a Web Worker in browsers.

### Full Default Loader Coverage

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md), [ADR 0035](adr/0035-audio-formats-streaming-and-pcm-streams.md)
- Deferred because: Built-in loaders cover PNG/JPEG, WAV/OGG/MP3, TTF, and raw bytes; other formats are left to custom loaders.
- Revisit when: A helper needs another image, audio, or font format by default, or a host needs its own decode/I/O policy.
- Notes: See Broad Bitmap Font Format Coverage before adding a default font parser.

### Wasm Off-Main-Thread Decoding

- Status: Open
- Source: plan [`0015`](archive/plans/0015-custom-loaders-and-kenney-atlas-example.md), [ADR 0022](adr/0022-threading-and-workers.md), `crates/engine-wasm/src/loader/`
- Deferred because: built-in PNG/JPEG images decode in Web Workers (`ImageDecodeJob`), but TTF fonts, WAV sounds, and custom `Loader::load` still run on the browser main thread from a time-budgeted queue, so one large asset of those kinds still blocks the frame it decodes in.
- Revisit when: Games load single non-image assets that decode in more than a frame (the console warns above 50 ms), or large custom loaders become common.
- Notes: Custom loader outputs are arbitrary Rust types that cannot cross into another wasm memory; moving them would need a serde bound on opt-in loaders and messaging for `LoadDeps` dependency requests, which reserve handles on the game thread. Games can already load bytes with `load_binary` and process them in a `JobPool`. Browser-native image decoding (`createImageBitmap`) loses exact pixels through premultiplied alpha.

### Remove Deprecated Handle `id()` Methods

- Status: Open (v1)
- Source: [ADR 0006](adr/0006-store-backed-asset-handles.md), [ADR 0017](adr/0017-game-facing-api-style.md)
- Deferred because: `Image::id()`, `Sound::id()`, and `Font::id()` are deprecated aliases kept after handles became owner-scoped store keys; their values are not stable or persistable.
- Revisit when: Before the first public release.
- Notes: Delete the three methods (`crates/engine-core/src/image.rs`, `audio/sound.rs`, `font.rs`) and any `allow(deprecated)` uses; `debug_id()` stays. The prototype has no compatibility-shim policy, so no replacement alias.

## Audio

### Audio Playback API Extensions

- Status: Open
- Source: [ADR 0034](adr/0034-loop-regions-in-frames-on-every-sound.md), [ADR 0035](adr/0035-audio-formats-streaming-and-pcm-streams.md)
- Deferred because: Playback covers play/stop/params, groups, loop regions, and pause/resume on every host; richer control was not needed yet.
- Revisit when: A game needs any of these:
  - initial-paused playback, seeking, or position queries;
  - fades or crossfades;
  - completion callbacks (completion state is `Audio::playback_status`);
  - loop tags or cue points embedded in assets;
  - streamed URL sources;
  - effects on groups (a mix bus beyond a volume multiplier).
- Notes: Stay within the direct-call model. There is no event queue. An AudioWorklet stream on the web would make browser streamed loop seams sample-exact (media elements follow a loop region once per frame, ADR 0034) and remove the 0.15 s scheduling lookahead of web PCM streams (ADR 0035).

### Bounded Decoder Allocations

- Status: Open
- Source: [ADR 0090](adr/0090-symphonia-decodes-mp3-and-ogg-vorbis.md)
- Deferred because: `symphonia` 0.6 has no allocation limit, and its Vorbis setup reserves codebook tables from the counts a header declares (up to 64 MiB of code values, and entries × dimensions floats for a lookup table), so a crafted OGG can abort the process on a failed allocation; the fuzz test bounds what damaged copies of real files ask for, not what a crafted file can.
- Revisit when: a game loads OGG files from players or the network, or with the move to `symphonia` 0.6.1, which caps codebook sizes (see `symphonia` 0.6.1).
- Notes: The engine could read the setup header's codebook counts before opening the decoder and refuse a file whose tables exceed a budget; `stream/codecs/tests/fuzz.rs` is the place to pin it.

### Multichannel OGG Vorbis

- Status: Open
- Source: [ADR 0090](adr/0090-symphonia-decodes-mp3-and-ogg-vorbis.md)
- Deferred because: the software backend refuses OGG Vorbis with more than two channels (at install when the file begins with its identification page, otherwise where the demuxer opens it). `symphonia-codec-vorbis` 0.6.0 decodes such streams wrongly (channels past the first come out as other tones or silence), and the mixer has no downmix: it plays a source's first two channels, which for Vorbis 5.1 are front left and centre.
- Revisit when: a game needs multichannel sound.
- Notes: Proper support needs a correct decoder (a `symphonia` release that decodes the six-channel fixture and 3 to 8 channel tone files to their tones) and a real downmix to the output's channels in the mixer. A path through `lewton` is on the local branch `experiment/multichannel-ogg-through-lewton`.

### Vorbis Coupling Order In `symphonia`

- Status: Open
- Source: [ADR 0090](adr/0090-symphonia-decodes-mp3-and-ogg-vorbis.md)
- Deferred because: `symphonia-codec-vorbis` 0.6.0 and 0.6.1 undo a mapping's coupling steps first to last, where the Vorbis I specification (section 4.3.5) undoes them last to first, so a stereo mapping with two steps decodes wrongly, without an error. No encoder found writes that shape, and fixing a dependency in place is not done here.
- Revisit when: the owner reports it upstream, or a `symphonia` release reverses the loop; then drop the note in ADR 0090 and the docs' known limits.
- Notes: The report's evidence is in ADR 0090: the shape, the loop, and the files surveyed. A fixture with steps (0, 1) and (1, 0) would need an encoder that writes them; none was found.

### `symphonia` 0.6.1

- Status: Open
- Source: [ADR 0090](adr/0090-symphonia-decodes-mp3-and-ogg-vorbis.md)
- Deferred because: the pull request that brought in `symphonia` 0.6.0 stays on it; 0.6.1 (August 2026) is a follow-up pull request of its own, since its `symphonia-core` changed by 835 lines and every decoder test and device measurement would be rerun on it.
- Revisit when: the pull request of ADR 0090 is merged.
- Notes: 0.6.1 caps a vector codebook at 16 MiB and a scalar one at 512 KiB, and removes the `lookup1_values` assertion the fuzz test reaches (Bounded Decoder Allocations); it fixes neither the coupling order nor multichannel decoding (ADR 0090). This is the one place that tracks the move.

### Fixed-Point Mixing At Arbitrary Rate Ratios

- Status: Open
- Source: PR #99 (the mixer in integer runs)
- Deferred because: a fixed-point path for voices whose source rate is not a whole ratio of the mix rate would mix them about twice as fast again, at the price of some samples differing by one unit; the merged mixer keeps every sample as its reference gives it, and its differential tests depend on that.
- Revisit when: whole-frame profiling on a Cortex-A7 shows more than 2 to 3 ms a frame in arbitrary-ratio mixing.
- Notes: The differential tests would need a stated tolerance of one unit for such voices.

### Streamed Sounds With Very Short Loop Regions

- Status: Open
- Source: PR #101 (the start of streamed sounds)
- Deferred because: the stream worker sends one chunk per decode pass, and a mix drains a few messages, so a streamed sound whose loop region is a few frames long reaches the mixer a few frames per fill and is mostly silence. No real file with such a loop is known.
- Revisit when: a game streams a sound with a loop region of a few frames.
- Notes: Packing consecutive short passes into one chunk would fix it; that changes the worker's chunking. Until then, such a sound should be short enough to be resident, or be pushed as PCM.

### `nanomp3` For MP3

- Status: Open
- Source: [ADR 0090](adr/0090-symphonia-decodes-mp3-and-ogg-vorbis.md)
- Deferred because: `nanomp3` 0.2.0 halves streamed MP3 decoding on the ARMv7 devices (1.66 % of the Fire TV Stick's core against `symphonia`'s 3.19 % for a 128 kbit/s stream; a 25 s load in 415 against 800 ms), but panics in `l3_reorder` on an 8 kHz MPEG-2.5 frame with a mixed short block (reproduced), fails a file with text after its last frame (measured), and has unreviewed gaps (intensity-stereo test, no VBRI, silent skips of corrupt frames).
- Revisit when: a `nanomp3` release fixes the `l3_reorder` bound and ends cleanly on trailing bytes, or streamed MP3 decoding shows up as a cost on a device.
- Notes: Rerun the engine's MP3 tests (`decoder/mp3_reference_tests.rs`, `decoder/mp3_tests.rs`, the streamed MP3 tests in `stream/codecs.rs`) and the fuzz test against it, then measure streamed and resident decoding on the three ARMv7 devices, alternated with `symphonia` in one process.

### Browser Audio Automation Coverage

- Status: Open
- Source: plan [`0012`](archive/plans/0012-mp3-wav-audio-loaders.md)
- Deferred because: wasm audio caps, pending-install diagnostics, and Blob URL cleanup are covered only by unit tests and manual browser checks.
- Revisit when: wasm games load many audio assets at once, browser memory pressure shows up, or streamed media failures need cross-browser regression coverage.
- Notes: Exercise concurrent `decodeAudioData` limits, pending encoded bytes, media element and Blob URL caps, per-frame install polling, cleanup of rejected buffers, and codec error reporting under `wasm-bindgen-test` or an equivalent runner.

## Input

### Text Input and IME

- Status: Open
- Source: plan [`0003`](archive/plans/0003-portable-input-wasm.md)
- Deferred because: Input models physical controls only. The always-empty `TextInputSnapshot` placeholder was removed so no API pretends to deliver text; add a real one with this work.
- Revisit when: Name entry, chat, console input, UI widgets, or editor tooling needs text.
- Notes: Keep text input separate from keyboard control mappings.

### Advanced Pointer, Touch, and Cursor Input

- Status: Open
- Source: plan [`0003`](archive/plans/0003-portable-input-wasm.md)
- Deferred because: Input models one primary pointer in logical coordinates.
- Revisit when: A feature needs multi-touch, pointer capture, wheel scrolling, mouse lock, custom cursors, or on-screen touch controls.
- Notes: Platform event details stay in host runners.

### Controller Profiles and Key Labels

- Status: Open
- Source: [ADR 0036](adr/0036-input-events-raw-devices-and-runtime-bindings.md)
- Deferred because: Games can rebind keys, reassign pads, and read raw keys and pads, but the engine has no layout-aware key names, no stable controller identity across sessions, and no analog trigger values. Browser pads without the standard mapping use their SDL layout when the tables know their vendor and product (ADR 0078), and a generic layout (ADR 0065) otherwise, which a game can only improve on by mapping raw slots itself; on Android they are read in the standard order, which browsers there give every pad in (ADR 0079).
- Revisit when: A controls screen needs to show the character a key types, remember a specific pad, read trigger pressure, or support arcade sticks that browsers do not map.
- Notes:
  - Key labels: winit logical keys; on the web `navigator.keyboard.getLayoutMap()` where available.
  - Identity: gilrs UUID on desktop; `InputDevice.getDescriptor` on Android, which identical pads without a serial number share out by connection order; the browser `Gamepad.id` string is only a model name.
  - Game-declared pad bindings stay game code over `ctx.input.controllers()` unless several games need the same mapper.
  - Desktop pads whose SDL database entry belongs to another pad with the same ids: trigger buttons and C/Z the entry leaves out are read (`crates/engine-native/src/app/input/gilrs_buttons.rs`), but a D-pad the pad reports on the stick axes, where the entry expects a hat, still reads as the left stick (directions work, the raw `Dpad*` buttons stay up). Fixing that needs per-pad corrections like Android's (ADR 0054) or a mapping the game supplies; `SDL_GAMECONTROLLERCONFIG` already overrides an entry today.
  - Desktop and web mapping tables ([ADR 0077](adr/0077-desktop-controller-mapping-tables.md), [ADR 0078](adr/0078-web-host-known-pad-layouts.md)) are pinned to upstream commits: rerun `scripts/update_controller_mappings.py` with newer commits when a pad that upstream maps is reported missing.
  - Web known-pad layouts are not yet checked on hardware, on any system. Their rules (axes indexed by HID usage and a hat on one axis on Windows and macOS, joydev order on Linux) follow from browser sources; check them with real pads, and revisit the rule that drops SDL axes past `a1` on Windows and macOS if a pad needs its right stick or analog triggers. Vendor and product pairs whose entries disagree, in either source, are left out of the tables (ADR 0078) and keep the generic layout; 114 are, among them `0ca3:0024` on Windows and macOS.
  - Web pads on Android ([ADR 0079](adr/0079-android-browser-pads-in-the-standard-order.md)) are read in the standard order from Chromium's source and an emulated pad; one pad (a GameSir X5 Lite, Chrome 102, Android 9) was seen to hand its elements over that way, but the reading was never run on a phone: check a pad Chromium gives no mapping (its id has no `STANDARD GAMEPAD`) in Chrome on Android, every button and the D-pad. Android asking for desktop sites is taken for Linux and still reads such a pad with the Linux table or the generic layout; nothing found in the page tells it from a Linux desktop. The standard order is used only for the shape Chromium gives there (16 or 17 buttons, 4 or more axes), so a browser whose Android pads come in another shape would keep the generic layout: check any other Android browser engine that appears.
  - Buttons outside the standard layout (the home button, extra buttons, paddles) are dropped on every host. Bevy exposes them as `GamepadButton::Other(u32)` with the native code; doing the same would change `ControllerButton` and needs an ADR.

### Libretro Keyboard Input

- Status: Open
- Source: [ADR 0036](adr/0036-input-events-raw-devices-and-runtime-bindings.md), plan [`0036.03`](archive/plans/0036.03-libretro-host.md)
- Deferred because: Controller support covers browser standard gamepads, `gilrs` on desktop, and RetroPad polling. Libretro keyboard callbacks are not implemented. (Controller rumble shipped with [ADR 0055](adr/0055-controller-rumble.md); its follow-ups are under Rumble Follow-ups.)
- Revisit when: Libretro games need keyboard input.
- Notes: Libretro keyboard callbacks need their own ADR and may only be best-effort semantic keys if the frontend cannot provide physical positions compatible with `KeyboardKey`.

### Rumble Follow-ups

- Status: Open
- Source: [ADR 0055](adr/0055-controller-rumble.md)
- Deferred because: Pads rumble through `ctx.rumble` on desktop (Linux, Windows), Android, browsers with `vibrationActuator`, and libretro. Nobody has felt it yet: the change was compiled for every host and unit-tested, and no host has been tried with a pad that vibrates.
- Revisit when: A pad with motors is at hand for each host, or a game needs one of the pieces below.
- Notes:
  - Evidence: run a pad with motors on Linux, Windows, Android (API 22 and 27, and 31 or later for amplitude), Chrome, and RetroArch; check start latency, that a new request replaces the old one, and that motors stop at the end and on exit.
  - Android 12 (API 31) and later: drive the two motors apart through `InputDevice.getVibratorManager()`, as SDL does, instead of one level for both.
  - iOS: `GCController.haptics` (Core Haptics, iOS 14) once iOS reads controllers (see iOS App Host Follow-ups).
  - macOS: gilrs has no force feedback there; SDL rumbles pads through `GCController` haptics (`SDL_mfijoystick.m`, libsdl-org/SDL@c58854d).
  - Firefox: `Gamepad.hapticActuators[0].pulse(value, ms)` behind a preference; one strength only.
  - A device's own vibration (a phone, as Godot's `Input.vibrate_handheld`) is a separate feature, not pad rumble.

### Fixed-Tick Input Buffering, Replay, and Netplay Semantics

- Status: Open
- Source: [`principles.md`](principles.md) (non-goals)
- Deferred because: The principles leave fixed-tick determinism and replay/rollback to games and helpers.
- Revisit when: A helper crate targets fighting-game compatibility, deterministic replay, rollback, or libretro netplay.
- Notes: A framework-level change here would change a principle and needs a superseding ADR.

## Hosts and Runtime Evidence

### Runtime Device Evidence

- Status: Open
- Source: [ADR 0024](adr/0024-android-app-host.md), [ADR 0027](adr/0027-ios-app-host.md), plans [`0028`](archive/plans/0028-native-desktop-runtime.md)–[`0030`](archive/plans/0030-native-desktop-controller-input.md), [`0036.04`](archive/plans/0036.04-libretro-docs-validation.md)
- Deferred because: All five hosts are implemented. Native desktop proof comes from the smoke and verifier scripts, which may report `not_available` without a display or audio device; on macOS the smoke script passes (six visual captures and a real audio callback) on an Apple M1 with macOS 26.5, and `platform-scene` from v0.3.0 was seen running there as a desktop app. The Windows (MSVC) build passes the same script under Wine 10.15 on Linux (`NATIVE_DESKTOP_SMOKE_TARGET=x86_64-pc-windows-msvc`), and its engine unit tests pass under Wine and on a Windows CI runner. Libretro proof comes from local RetroArch and Mesa GLES2/GLES3 harnesses. Android proof so far is manual runs: on a Samsung SM-J260M (Mali-T720, Android 8.1, 32-bit) all 13 examples start and render, touch maps to exact logical coordinates in `logical-viewport`, and pause/resume keeps textures; `platform-scene` also runs with OpenSL ES audio on a Moto E5 Play (Adreno 308, Android 8.1) and on an Android 5.1 device with a Mali-450 (a Fire TV Stick, used only to validate Utgard and API 22). iOS proof is Simulator runs (iOS 26.4) of all 13 examples, and `platform-scene` (v0.3.0 plus the iOS build fix) seen running on a physical iPhone 8 with iOS 16.7, signed with a free-team development profile and installed with the former `build_app.sh --device --run` (now `cargo rge ios --device --run`); see iOS App Host Follow-ups.
- Revisit when: Examples are advertised as fully runnable on every host, or a release needs hardware-backed proof.
- Notes: Missing pieces: hardware-backed desktop evidence (a real GPU, audio device, and controllers in CI or a lab), more libretro frontends, physical ARM runtime validation, and Android runs on more GPUs (Adreno, PowerVR, 64-bit devices), the other examples and touch on a physical iOS device, and a Windows run on real hardware (Wine forwards to the host GL driver, so Windows GPU drivers are untested). Also unmeasured: output latency per host on a device with an audio sink (native and Android keep a 50 ms target queue, reported as `queued_samples` by the audio smoke). Keep compile checks, harness captures, and device evidence clearly separated in reports.

### Android App Host Follow-ups

- Status: Open
- Source: [ADR 0024](adr/0024-android-app-host.md), [ADR 0031](adr/0031-android-api-22-and-opensl-es.md), `crates/engine-native/src/app/android/`, `crates/engine-native/src/app/audio/device_opensles.rs`, `crates/engine-native/src/app/input/controller_android.rs`, `crates/engine-native/src/app/input/android_pads.rs`, `tools/rge-cli/src/android/`
- Deferred because: The first Android slice runs games as debug-signed NativeActivity APKs with one touch pointer and a GL context that is expected to survive a pause. That covers the examples on the test device, not every phone or a store release.
- Revisit when: A game ships to a store, a physical pad misbehaves, a game uses multi-touch, or a device loses its EGL context on resume.
- Notes:
  - Controllers ([ADR 0054](adr/0054-android-input-without-winit.md)): tested with virtual pads on API 27 and injected events on API 22, never a physical one. Try an Xbox-style, a Switch-style and a PlayStation-style pad, and a key-only D-pad device, on both. The run-time correction of pads with four stick axes, its thresholds, and the key codes taken from SDL's list for raw Sony pads and label-named faces are the parts most in need of that. The Switch Pro's entries in SDL's list were not taken.
  - Touch: only the first finger drives the pointer. Multi-touch needs a portable touch snapshot (a public API shape and an ADR).
  - Context loss: `resume_surface` fails with an error if `eglMakeCurrent` fails; recreate the context and run the graphics-reset path instead.
  - Release packaging: release signing, Android App Bundles, and a monochrome layer for themed icons. `cargo rge apk` signs with the development key only; version codes are an explicit `version-code` setting, and the 64-bit library links with 16 KB page alignment (ADR 0103).
  - Full screen: sticky immersive mode is always on. Display cutouts (notches) are not requested yet (`layoutInDisplayCutoutMode`, API 28+), and games cannot opt out; Android ignores `HostEffect::SetFullscreen`, which could cover both.
  - Audio: OpenSL ES on every version (ADR 0031). AAudio on API 26+ would lower latency but needs a second backend loaded at run time; measure first. The device queue holds four 10 ms buffers, and AudioFlinger reports underruns only at start and resume while the ring fills.
  - Back: games that ignore `SystemButton::Back` cannot be left with Back, only with Home. A default (finish on Back unless the game opts out) would be a host policy decision.
  - Evidence: no CI device or emulator run yet; CI only compiles the Android targets. When testing by hand, launch with the screen on: the test device's system force-stopped apps (`am_kill ... stop`) started while it was turning the screen off.

### iOS App Host Follow-ups

- Status: Open
- Source: [ADR 0027](adr/0027-ios-app-host.md), `crates/engine-native/src/app/gl/context_ios.rs`, `crates/engine-native/src/app/input/controller_ios.rs`, `tools/rge-cli/src/ios/`
- Deferred because: The first iOS slice runs games as app bundles with one touch pointer; controllers came later (ADR 0065). That covers the examples in the Simulator and `platform-scene` on an iPhone 8, not a store release.
- Revisit when: A game needs multi-touch or rumble on iOS, ships to the App Store, or more device coverage is needed.
- Notes:
  - Evidence: every example ran in the iOS 26.4 Simulator (iPhone 17) on an M1 Mac, including background and return. `platform-scene` ran on a physical iPhone 8 (A11, iOS 16.7); the other examples, touch, background and return, and audio on the device are not yet checked one by one. CI packages `clear-color` with `cargo rge ios`, launches it in a Simulator and checks it is still running a few seconds later, and builds an unsigned device app; it did not run on the change that broke the iOS build in v0.3.0 (fixed by the iOS context's window-effect methods).
  - Device signing and install: `build_app.sh --device` signed with the profile's entitlements, and `--run` installed and launched with ios-deploy, which also serves iOS 16 (`devicectl` needs iOS 17). Both worked on the iPhone 8. `cargo rge ios --device` runs the same commands (ADR 0103) but has not been run on a device yet. Signing must run in the Mac's desktop session: over SSH, codesign fails with errSecInternalComponent even after `security unlock-keychain`, while ios-deploy installs and launches fine over SSH.
  - Controllers: `GCController` pads with an extended profile are read into the portable snapshot (ADR 0065), type-checked for `aarch64-apple-ios` only: no Simulator or device run yet, and no link. Still to do: run it with a physical pad, rumble through `GCController.haptics` (see Rumble Follow-ups), and check whether hardware keyboards reach the game (a 2026 report said they did not while `has_keyboard()` reads true).
  - Logging: host reports go to stderr, which only the Simulator console or an attached Xcode shows. A device log sink (`os_log`) would make them visible in Console.app.
  - Saved data on suspend: iOS may kill a background app without notice, so pending storage writes should flush when the app leaves the foreground. Android has the same gap.
  - GL deprecation: Apple may remove OpenGL ES in a future iOS; a Metal backend would need its own ADR.
  - Packaging: icons, launch storyboard, App Store builds, and iPad multitasking.

### Windows Host Follow-ups

- Status: Open
- Source: `docs/content/advanced/windows.md`, `scripts/smoke_native_desktop.sh`
- Deferred because: Windows builds are verified under Wine and unit-tested on a Windows CI runner, which covers the engine's Windows code paths but not Windows GPU drivers or packaging.
- Revisit when: Shipping a Windows build, or testing on Windows hardware.
- Notes:
  - Evidence: no run on real Windows hardware yet (Intel, AMD, and NVIDIA OpenGL drivers).
  - Debug files: a game crate that is both a `cdylib` (web, Android) and a binary writes the same `.pdb` for both on MSVC, so `cargo build` without `--bin` warns about a collision. Renaming the library or the binary in the crate layout (examples and tutorials) would remove it.
  - Console window: games opt out per `main.rs` with `windows_subsystem`; `engine::run!` cannot set an inner crate attribute. Release builds then have no place to show host reports.
  - Not built yet: `aarch64-pc-windows-msvc`, installers, and a tool that puts an icon and version details in the `.exe`; the guide shows how a game does it with a build script.

### Additional Libretro Frontends and Transports

- Status: Open
- Source: plans [`0036`](archive/plans/0036-libretro-platform.md), [`0036.03`](archive/plans/0036.03-libretro-host.md)
- Deferred because: The libretro host needs std filesystem access and OS threads, and supports desktop GL 2.1 compatibility and GLES2/GLES3 only.
- Revisit when: A concrete frontend or device needs frontend VFS transport, std-less or threadless targets, desktop core-profile GL, or Vulkan/Direct3D.
- Notes: The `.rge` marker's contents are ignored and its parent directory is the asset root. Without content, assets come from the frontend system directory's `retro-game-engine` folder. Save states and netplay stay outside the framework.

### Host Conformance Coverage

- Status: Open
- Source: plan [`0033`](archive/plans/0033-pre-platform-correctness.md), PR #2
- Deferred because: `engine-glow`, `engine-audio`, and `examples/host-conformance` give native and libretro shared execution and one deterministic fixture, but conformance cases are not systematic.
- Revisit when: Adding a frontend integration, or before duplicating execution logic in a host.
- Notes: Cover startup failure, shutdown, loop duration and wrapping, asset paths, and partial GPU failures. Contexts, device I/O, and frontend framebuffers stay host-owned.

### Wasm Host Diagnostics Contract

- Status: Open
- Source: plan [`0026.01`](archive/plans/0026.01-wasm-runtime-diagnostics-lifecycle.md)
- Deferred because: wasm diagnostics (startup, frame, host effects, lifecycle, loads, audio unlock) are console-only and private to the host.
- Revisit when: Browser automation needs structured assertions, or a product needs host diagnostic callbacks or a visible shell status.
- Notes: Games show their own errors and can emit `HostEffect::ReportError`. The engine does not prescribe game screens.

### Game-Selectable Frame Rate and Vsync

- Status: Open
- Source: [ADR 0037](adr/0037-frame-time-pacing-and-focus.md)
- Deferred because: Games read pacing, time, and focus, but cannot choose vsync, cap the frame rate, or run libretro at a rate other than 60 Hz.
- Revisit when: A game offers a vsync or frame-rate option, or targets a system whose native rate is not 60 Hz.
- Notes: `HostEffect::SetVsync(bool)` on native (a documented no-op on web and libretro); libretro rates through `SET_SYSTEM_AV_INFO`, reported as `FramePacing::Fixed { hz }`.

### Window and Display Host Effects

- Status: Open
- Source: [ADR 0038](adr/0038-log-facade-and-window-effects.md), `crates/engine-core/src/effects.rs`
- Deferred because: Games can go fullscreen and hide the cursor, but cannot set the resizable flag, read launch options, or learn the preferred locale. Vsync is under Game-Selectable Frame Rate and Vsync.
- Revisit when: A game needs command-line or URL options, or localizes.
- Notes:
  - Native only: resizable flag; libretro would ignore it. A window icon on Wayland (`xdg-toplevel-icon`) needs a winit that has it.
  - Related small queries: game launch options (argv, URL query, `.rge` marker contents) and preferred locale. The engine reads only its own content-root and user-content options (ADR 0039).
  - The browser does not tell the game when the player leaves fullscreen with Escape; a fullscreen query would.

### Keep the Screen On in More Sessions

- Status: Open
- Source: [ADR 0050](adr/0050-keep-the-screen-on.md), `crates/engine-native/src/app/keep_screen_on/freedesktop.rs`
- Deferred because: `HostEffect::SetKeepScreenOn` reaches `org.freedesktop.ScreenSaver`, which the desktop environments answer. Elsewhere on Linux it logs a warning and the screen follows the idle timeout. A classic Windows screen saver may also still start.
- Revisit when: A player reports the screen sleeping on such a session, or the engine ships inside a Flatpak or Snap.
- Notes:
  - Bare Wayland compositors (sway, Hyprland): the `idle-inhibit` protocol, which needs the wl_surface from winit. Godot and SDL both use it.
  - Bare X11 window managers: `XScreenSaverSuspend` from libXss, as SDL falls back to.
  - Sandboxes: `org.freedesktop.portal.Inhibit`, which SDL uses when sandboxed and Godot prefers whenever it is available.
  - Windows: `SetThreadExecutionState` keeps the display on but is documented not to stop a classic screen saver. Godot and SDL also swallow `WM_SYSCOMMAND`/`SC_SCREENSAVE` in their window procedure, which would need subclassing winit's window.

### Frame Capture and File Export

- Status: Open
- Source: `crates/engine-glow/src/capture.rs`
- Deferred because: Framebuffer readback exists only for diagnostics and smoke tests, and games cannot hand a file to the user.
- Revisit when: A game offers screenshots or exports user data.
- Notes:
  - `HostEffect::CaptureFrame`, with the RGBA delivered on a later frame.
  - `ExportFile { name, bytes }`: user directory on native, Blob download on web, save directory on libretro.

## Helpers and Documentation

### Gameplay and World Helpers

- Status: Open
- Source: plan [`0009`](archive/plans/0009-wasm-runtime-transform-foundations.md)
- Deferred because: Examples implement movement and camera-like layer transforms in game code; the framework has no gameplay systems.
- Revisit when: Games or helper crates need reusable physics, collision, tilemaps, parallax, level or scene formats, fixed-tick movement, or camera helpers.
- Notes: Helpers sit on top of the public `Game` and renderer API. A framework-owned camera object needs an ADR ([ADR 0011](adr/0011-logical-viewport-and-coordinates.md)).

### Complete Host-Author API Reference

- Status: Open
- Source: [ADR 0029](adr/0029-releases-and-docs-deploys.md), plan [`0035`](archive/plans/0035-learning-paths-and-construct-reference.md)
- Deferred because: The reference covers game-facing constructs. Host exports are classified and linked to the advanced host guide instead of explained member by member.
- Revisit when: External custom-host authors need exhaustive backend, transport, and extraction documentation.
- Notes: Keep guide Appendix B and the advanced host page. Do not hide mixed-purpose game methods by classifying their owning type as host-only.

### Packaging Commands In `rge-cli`

- Status: Open (v1)
- Source: [ADR 0103](adr/0103-rge-cli-builds-and-packages-games.md), `tools/rge-cli/`
- Deferred because: `cargo rge` covers the browser build, Android APKs, iOS apps and the asset index, and the docs teach a game in its own folder on the published crates (only the gallery's example pages show commands for a clone); what is left is evidence on devices.
- Revisit when: an APK from `cargo rge apk` is launched on a device, or an app from `cargo rge ios` is signed for and installed on one.
- Notes: The docs gallery keeps its own wasm build (ADR 0103). An APK from `cargo rge apk` has been checked as a file (CI on Linux and Windows, aapt2, apksigner) but not yet launched on a device. An app from `cargo rge ios` has been launched in a Simulator in CI; device signing and install have not been run.

## Closed

- **Generic store-backed asset handles:** `Handle<T>`, `BinaryAsset`, and custom loader outputs, in PR #1 (plans `0013.01`, `0015`).
- **Native desktop runtime, audio, and controllers:** PR #1 (plans `0028`–`0030`).
- **Libretro runtime:** PR #2 (plan `0036`). Remaining evidence is under Runtime Device Evidence.
- **Viewport and backing-store oversampling:** wasm DPR, TTF output-scale rasterization and snapping, native drawable-size routing, and libretro frontend scaling, in PR #1 and PR #2 (plans `0026.02`, `0026.03`, `0028`, `0036`). Font oversampling remains under Advanced Text Rendering.
- **Docs site and example metadata generator:** Zola site, generated example metadata, wasm gallery, learning paths, and game-facing reference, in PR #1 (plans `0031`, `0035`).
- **Texture upload budgeting:** per-frame byte budget with deferred draws on all three hosts, replacing the wasm-only glyph cap and pacing reset rebuilds (ADR 0020, branch `chore/refactor`). Geometry budgets remain open.
- **Wasm WebGL context loss and restore:** real `webglcontextlost` / `webglcontextrestored` handling with no WebGL calls while lost, GPU object rebuild, and `on_graphics_reset` on restore; verified in headless Chrome with `WEBGL_lose_context` (branch `chore/refactor`).
- **Background workers:** `ctx.workers` actors and `JobPool`s on OS threads (native, libretro) and Web Workers (wasm), with an inline fallback and test executor; built-in images decode off the browser main thread (ADR 0022, branch `chore/refactor`).
- **Persistent game storage:** `ctx.storage` key-value store with pluggable `StorageBackend`s and host defaults (files on desktop and libretro, IndexedDB on web) (ADR 0021, branch `chore/refactor`). Unblocks User-Rebindable Input.
- **Wasm decode bursts:** decodes run from a time-budgeted main-thread queue so bursts spread over frames, with slow-decode warnings (branch `chore/refactor`). Off-main-thread decoding remains open.
- **Stale indexed-image calls in the guide:** examples use `palette_variant` and `create_indexed_image(IndexedImageData)` (branch `perf/indexed-sprites`).
- **Palette variant memory footprint (spike):** decided in ADR 0030 and done on branch `perf/indexed-sprites`: GPU palette lookup from index textures and shared palette rows, index atlas pages for small indexed images, tiles for images larger than the maximum texture size, and a resident byte budget with least-recently-drawn eviction. Measurements are in `references/indexed-sprite-measurements.md`.
- **Sprite shader sampled the wrong texels:** the fragment shader computed its coordinate at `mediump` (fp16 on Mali and Adreno), which cannot address every texel of 2048- and 3200-wide textures. Shader variants now sample the varying directly unless the draw repeats, and skip the ColorTransform math without a color effect (branch `perf/indexed-sprites`).
- **Weighted blending over transparent texels:** the fixed shader writes premultiplied color and every blend mode lowers over it, so transparent texels never change the destination; `Add1`, `AddAlpha`, and `AddSrcDst` are removed as duplicates (ADR 0032, branch `feat/engine-gaps-v1`).
- **Texture prewarm and renderer capability queries:** `Renderer::prewarm`, `Renderer::has_pending_work`, `max_texture_size`, and `RenderStats::resident_texture_bytes` (ADR 0033, branch `feat/engine-gaps-v1`). Per-item local transforms (skew, two-stage scale) landed with ADR 0032.
- **Retained mesh extraction allocation:** `RenderMesh` shares its item's geometry and carries the transform, UV rectangle, and color modulation that hosts apply while filling vertex buffers, so warmed extraction allocates nothing (branch `feat/engine-gaps-v1`).
- **Sound playback completion:** `Audio::playback_status` reports Queued, Playing, Paused, or Stopped on every backend (branch `feat/engine-gaps-v1`).
- **Pan on wasm:** each Web Audio voice, resident or streamed media, plays through an explicit stereo gain, a splitter, two gains, and a merger that apply the software mixer's balance law (branch `feat/engine-gaps-v1`).
- **Software mixer resampling and output latency:** voices interpolate linearly between source frames (loop-aware), and the native pump refills the output ring to a target level each frame (PR #7), now reported as `queued_samples_after_push` in diagnostics (branch `feat/engine-gaps-v1`).
- **Streamed music: OGG and loop regions:** built-in loading streams OGG whose last page reports more than the resident budget, and the software mixer decodes it on the stream worker with lewton. `LoopRegion` takes seconds or sample frames with an open end, on resident and streamed sounds: sample-exact on the software mixer (passes end at the loop end and seek to the loop start), once per frame on browser media (ADR 0034, branch `feat/engine-gaps-v1`).
- **Wasm audio unlock contract, group volume, and stop-all:** `Audio::is_unlocked`; looping voices requested before a browser unlock stay queued and start on it, one-shots are dropped; `Audio::set_group_volume` and `stop_all` (ADR 0034, branch `feat/engine-gaps-v1`).
- **Game-fed PCM streams:** `Audio::create_pcm_stream`, `push_pcm`, and `pcm_stream_free_frames` on every host, with the `pcm-stream` example (ADR 0035, branch `feat/engine-gaps-v1`).
- **Native analog stick direction:** the native host negates gilrs' up-positive stick Y to the shared down-positive convention (branch `feat/engine-gaps-v1`).
- **Full physical keyboard vocabulary:** `KeyboardKey` covers the W3C `KeyboardEvent.code` physical set (107 keys) with `code` / `from_code`; the web host maps DOM codes through it and tracks keys in a 128-bit set (branch `feat/engine-gaps-v1`).
- **Frame time, pacing, and focus:** `ctx.time` (monotonic `elapsed`, `unix_time`, `pacing`: `Fixed { hz: 60 }` on libretro, `Variable` elsewhere) and `ctx.focused`; one 250 ms `dt` cap on every host; native waits for the display interval when vsync is unavailable (ADR 0037, branch `feat/engine-gaps-v1`).
- **Libretro system buttons and input capabilities:** RetroPad L3/R3 on any port drive `SystemButton::Back`/`Menu` (named in the descriptors); `ctx.input.capabilities()` reports whether the host has a keyboard and remaps controls itself (ADR 0036, branch `feat/engine-gaps-v1`).
- **Ordered input events, raw devices, and runtime bindings:** a shared `HostInput` collector replays timestamped key and pad changes on every host; `ctx.input.control_events()` and `device_events()`, `keyboard()`, and `controllers()`; sub-frame taps kept in `ButtonState`; `ctx.input_bindings` replaces keyboard bindings and assigns pad slots to players at runtime (ADR 0036, branch `feat/engine-gaps-v1`).
- **Shared GL and audio execution:** `engine-glow` and `engine-audio`, in PR #2 (plans `0036.01`, `0036.02`).
