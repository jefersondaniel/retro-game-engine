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

### Palette Variant Memory Footprint (Spike)

- Status: In progress (branch `perf/indexed-sprites`). Decided in [ADR 0030](adr/0030-gpu-palettes-atlases-and-large-images.md). Done: shader variants, the GPU palette path (index textures, shared palette rows, no RGBA anywhere), tiles for images larger than the maximum texture size, and engine-managed index atlases. Remaining: byte-budget residency.
- Source: [ADR 0012](adr/0012-indexed-images-cpu-palettes.md), [ADR 0020](adr/0020-per-frame-texture-upload-budget.md), `crates/engine-core/src/renderer/resources.rs`
- Deferred because: Every `PaletteVariant` is a full RGBA8 conversion, held as a GPU texture and also as a CPU mirror kept for reset rebuilds, so each palette costs 8 bytes per source pixel; nobody has measured whether that holds up for large indexed sprite sets.
- Revisit when: Now, as an investigation spike, before games ship large indexed sprite sets with several palettes each.
- Notes:
  - Estimate from a real 281-sprite indexed set: 0.9 MiB compressed, 22 Mpx (21 MiB of indices), about 85 MiB of RGBA per palette on each of the CPU and GPU. Two such sets with one palette each reach about 340 MiB before backgrounds.
  - Measure resident CPU and GPU bytes, conversion time, and upload pacing on every host with a generated fixture of that size, including a tiled-GPU Android device.
  - Compare, in order:
    1. Rebuild variants from indices and palette after a reset instead of keeping the RGBA mirror.
    2. An optional 16-bit RGB5_A1 upload format (core in GLES2/WebGL1).
    3. LRU eviction of variants not drawn recently.
    4. Only if those fall short: an optional GPU palette lookup (an 8-bit index texture plus a 256×1 palette texture). This changes the "CPU-only conversion" principle and needs an ADR superseding 0012.
  - Also check whether variants can share atlases (see Advanced 2D Renderer Features).
  - Deliver the measurements and a recommended ADR.
  - Android measurements (2026-10-30, `tools/indexed-sprite-bench`, Samsung SM-J260M: Mali-T720, 900 MB RAM, armeabi-v7a; a real 281-sprite character set of 26.3 Mpx and 8 palettes, real stages with 3200x1072 and 3200x328 sprites, and HUD sets of 36 to 51 pieces with 20 to 26 palettes):
    - Conversion: today's per-pixel float conversion runs at 18 Mpx/s (1.5 s per palette for the character set); a 256-entry RGBA lookup table runs at 220 Mpx/s.
    - Memory: the character set holds 100 MiB of RGBA per palette, mirrored on the CPU, plus 25 MiB of indices. Trimming transparent margins saves nothing on data that is already cropped.
    - Upload: about 2 to 4 ms per MiB. A 3200x1072 stage sprite costs about 95 ms the first time it is shown as RGBA8 (35 ms of conversion with the table, 60 to 77 ms of upload and first draw) and 19 to 22 ms as an index texture. Tiling it into textures no larger than 2048 (the GLES2/WebGL1 baseline) adds almost nothing.
    - Draw: an index texture with a 256-entry palette lookup costs 10 to 20% more fragment time than RGBA8, with identical pixels. RGBA5551 is no faster to draw than RGBA8 and loses color depth.
    - Residency over 60 s of two players replaying the set's animations: a two-frame grace uploads 12 MiB/s (about 33 uploads/s). A byte-budget LRU instead uploads 4.9 MiB/s with 64 MiB of RGBA, 0.46 MiB/s with 16 MiB of index textures, and 0.35 MiB/s with 32 MiB.
    - Batching, measured on whole frames (stage, two characters, 31 to 40 HUD pieces): a texture per sprite takes 35 to 49 draws. Big sprites in their own textures plus small sprites in 2048x2048 atlas pages take 1 to 3 draws and cut 1.2 to 2 ms per frame for RGBA8. Index textures batch only with a palette atlas (one 256-wide row per palette, the row carried per vertex); a palette bound per draw leaves 23 to 32 draws. Index atlas plus palette atlas costs about the same frame time as today's RGBA texture per sprite (7.9 vs 8.0 ms, 4.1 vs 5.8 ms, 9.1 vs 8.3 ms) with a quarter of the texture memory and upload time.
    - Atlas pages must be sized to their content: a fixed 2048x2048 RGBA page for a few HUD pieces holds 16 MiB for 2 MiB of sprites. Pages are evicted whole, so they need a budget that holds the set's working pages: under a 64 MiB LRU the character set's RGBA pages thrash (265 MiB/s of uploads in the simulation), while its index pages fit a 32 MiB budget (0.53 MiB/s).
  - Three-GPU comparison (2026-10-30; the same frames on Mali-T720 above, Adreno 308 in a Moto E5 Play, and Utgard Mali-450 MP in a Fire TV Stick with fp16-only fragment shaders; medians of 5 runs; `BENCH_SHADER` swaps in the engine's own fragment shader):
    - The engine's sprite shader is the largest cost on every GPU: its ColorTransform math takes the whole frame from 2.6 / 3.7 / 8.0 ms (texture fetch only; Fire TV / Moto / J2, 1:1, RGBA texture per sprite) to 6.5 / 7.3 / 12.1 ms, and its computed coordinate adds 0.6 to 1.8 ms more.
    - The palette lookup adds 15 to 50% over a plain fetch (0.4 to 2.2 ms) on all three, less when the ColorTransform math dominates. On Utgard it is correct (identical pixels) and not slow as long as the coordinate comes straight from a varying.
    - One shared palette texture rewritten between draws is the slow design on every GPU (9.7 / 6.3 / 13.3 ms against 3.0 / 5.0 / 9.3 ms with a texture per palette); on Utgard it costs 3.3 times as much. Palettes need their own textures or atlas rows and must never be rewritten while a frame uses them.
    - Batching with atlases is the fastest layout on all three (RGBA hybrid 2.2 / 3.2 / 5.8 ms); 300 separate small sprites cost 13 / 17 / 29 ms against 11 to 12 / 8 to 14 / 12 to 20 ms in atlas pages.
    - The lookup-table conversion is 10 to 13 times faster than today's on all three (152 to 220 Mpx/s).
  - Recommendation, for all three GPUs without a capability switch: shader variants so draws without a color effect skip the ColorTransform math and draws without repeat sample the varying directly (the wrong-texel bug, now closed); the lookup-table conversion; a byte-budget LRU; no CPU RGBA mirror (rebuild from indices); engine-managed atlases for small resident sprites; big sprites in their own textures, tiled at 2048.
  - Recommendation for the indexed path: an ADR superseding 0012 (and the CPU-only principle) that adds index textures with palette textures and a palette atlas as an indexed storage mode, for 4 times less texture memory and upload and no conversion, at 0.4 to 2.2 ms per frame. A startup feature check picks shader variants (fragment `HIGH_FLOAT`, maximum texture size, vertex array objects), not the palette mode: every GPU measured, Utgard included, ran the palette path correctly.

### Weighted Blending Over Transparent Texels

- Status: Open (v1)
- Source: [ADR 0009](adr/0009-retained-mode-renderer.md), `crates/engine-gl/src/state.rs` (`weighted`), guide §3.6
- Deferred because: Found by code review and not yet reproduced. `AlphaSrcDst` and `AddSrcDst` scale the destination by the constant `dst` weight for every fragment of the quad, including fully transparent texels, so a masked sprite darkens its whole bounding rectangle.
- Revisit when: Before the first public release, or earlier if a game draws masked sprites with weighted blends (shadows, reflections, translucent effects).
- Notes:
  - Shader-free fix: premultiply after the color transform in the fixed shader, and lower every mode to `ONE, ONE_MINUS_SRC_ALPHA` with source scale `(src, 1 - dst)`.
  - This also stops `Add1`, and `AddSrcDst` with a color `add`, from lighting transparent texels.
  - It changes documented blend semantics: amend ADR 0009 and update the guide, docs, and `blend-clip`.
  - Add a pixel test over a masked sprite.

### Color Transform Order and Grayscale Weights

- Status: Open
- Source: [ADR 0009](adr/0009-retained-mode-renderer.md), `crates/engine-gl/src/shader.rs`, `crates/engine-core/src/renderer/color.rs`
- Deferred because: The fixed shader runs desaturate, multiply, add, then invert, with Rec.601 luma, so per-draw color effects defined with invert before the multiply, or with other grayscale weights, cannot be expressed exactly.
- Revisit when: A game drives palette-style color effects (flashes, tints, inversion, fades) through `ColorTransform` instead of re-converting palettes every frame.
- Notes:
  - Candidates: invert ahead of the multiply (check existing users), luma weights as a parameter, documenting that `color_mod` and `add` are signed and unclamped, and a constructor for the add/multiply/invert form.
  - The vertex layout can stay at 13 floats. Keep the CPU mirror in `renderer/color.rs` in sync.
  - Per-draw effects cost no texture uploads, which keeps ADR 0012's per-frame palette animation unnecessary.
  - Decide together with Weighted Blending Over Transparent Texels, in the same ADR 0009 amendment.

### Per-Item Affine Transforms

- Status: Open
- Source: [ADR 0009](adr/0009-retained-mode-renderer.md)
- Deferred because: Sprites and meshes take position, scale, rotation, origin, and flips; shear or a general affine is only available per layer.
- Revisit when: A game needs sheared shadows, skewed backgrounds, or a scale and flip applied in two stages, without a layer or a hand-built 4-vertex mesh per item.
- Notes: An optional `Transform2D` or skew on `SpriteInit`/`SpriteMutation` and on meshes, applied after the origin and before the position. This only changes extraction.

### Texture Prewarm and Renderer Capability Queries

- Status: Open
- Source: [ADR 0020](adr/0020-per-frame-texture-upload-budget.md), `crates/engine-core/src/renderer/install.rs`
- Deferred because: Textures upload on first draw, and a draw whose upload does not fit the per-frame budget is skipped for that frame. Games also cannot query the maximum texture size, which is only checked when a resource is created.
- Revisit when: A game cannot tolerate a sprite missing on the first frame it appears (for example an action frame mid-gameplay), or ships images larger than 2048 px on a side.
- Notes: `Renderer::prewarm(&[SpriteSource])`, paced by the same host-owned budget during loading screens, plus `max_texture_size()` so games can split large images. The budget stays host-owned, which fits ADR 0020.

### Geometry Upload Budgeting and Prompt Texture Deletion

- Status: Open
- Source: [ADR 0020](adr/0020-per-frame-texture-upload-budget.md), plans [`0027.04`](archive/plans/0027.04-gl-frame-target-state-commands.md), [`0016`](archive/plans/0016-image-readiness-install-semantics.md)
- Deferred because: ADR 0020 paces texture uploads (including reset rebuilds) with a per-frame budget, but every frame still uploads the full `BatchFrame` geometry span, and unloaded textures are deleted only after the residency grace window.
- Revisit when: Geometry-heavy scenes show upload cost, or games unload many large textures and need GPU memory back immediately.
- Notes: Candidates are uploading only the drawable part of the geometry, chunked/ring/fence buffer policies, map-buffer/orphaning choices, and a renderer-to-host seam for deleting textures right after unload. A game-configurable texture budget would need an ADR. Resident-byte stats in `RenderStats` would help games decide what to unload. Keep backend handles out of `Assets` and loader outputs.

### Index Atlas Compaction

- Status: Open
- Source: [ADR 0030](adr/0030-gpu-palettes-atlases-and-large-images.md), `crates/engine-core/src/renderer/index_atlas.rs`
- Deferred because: Pages are shelf-packed, and an unloaded image's space is reclaimed only when its whole page empties; games that load sprite sets up front, as measured, never need more.
- Revisit when: A game loads and unloads indexed images during play and its atlas pages keep growing, or page uploads show up in frame times.
- Notes:
  - Reuse holes (a free list per shelf, or repacking a page's live images into a new page between frames).
  - Adding an image re-uploads its whole page (4 MiB at 2048 x 2048) in the next frame. Images created during play would want sub-rectangle uploads (`texSubImage2D`), which `TextureAction` cannot express yet.
  - All pages of a large set upload in the first frames after loading, paced by the upload budget, so some sprites appear a frame or two late; see Texture Prewarm.

### Retained Mesh Extraction Allocation

- Status: Open
- Source: plan [`0027.01`](archive/plans/0027.01-core-extraction-scratch-seam.md)
- Deferred because: Primitive scratch makes warmed sprite/text extraction allocation-free, but each extracted `RenderMesh` still allocates owned vertex and index vectors.
- Revisit when: Mesh-heavy scenes show frame-time or allocation pressure, games rebuild meshes whenever the camera moves (perspective floor strips, tiled backgrounds), or primitive storage is redesigned.
- Notes: Keep this separate from `engine-gl` batch scratch.

### Advanced 2D Renderer Features

- Status: Open
- Source: [ADR 0009](adr/0009-retained-mode-renderer.md), [ADR 0026](adr/0026-gl-family-baseline-with-core-profile.md)
- Deferred because: The renderer covers sprites, atlases, palette variants, textured meshes, blend modes, rectangular clipping, and color transforms; other primitives were not needed yet.
- Revisit when: A game or helper needs any of these:
  - runtime atlas packing, or atlases over palette variants (one texture per indexed sprite means about one draw call per sprite);
  - dirty-rect glyph uploads;
  - reordering non-contiguous state;
  - texture arrays, materials, or custom shaders;
  - render targets, including a logical-resolution offscreen presentation mode so every host rasterizes identical pixels (needs an ADR under 0011);
  - untextured geometry or a solid-color source;
  - linear filtering on sprites;
  - GPU palette lookup (see the Palette Variant Memory Footprint spike);
  - full color matrices.
- Notes: Keep CPU mirrors for reset safety and WebGL details out of `engine-core`. Features above the WebGL1/GLES2 baseline must be optional paths ([ADR 0026](adr/0026-gl-family-baseline-with-core-profile.md)).

## Text

### Advanced Text Rendering

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md)
- Deferred because: TTF layout is one codepoint to one glyph with horizontal kerning, and output-scale handling uses `1/64` scale bins; there is no shaping or typography stack.
- Revisit when: A game needs shaping (HarfBuzz-class), fallback fonts, locale-aware wrapping, rich text, UI widgets, subpixel/LCD antialiasing, MSDF text, or tuning of the scale-bin cache from real examples.
- Notes: Reuse the shared render-quad seam. The Kenney TTF fixtures have no non-zero kerning pair, so stronger kerning tests need a new committed fixture.

### Text Measurement and Non-Uniform Text Scale

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md), `crates/engine-core/src/text/`
- Deferred because: Text has no measurement API, and its size is a uniform integer pixel size, so games cannot size boxes around text or draw bitmap text at fractional or unequal x/y scales without a layer per string.
- Revisit when: Menus or HUDs size elements from their text, or content authored at one resolution is scaled to another.
- Notes:
  - `measure_text(font, size, &str) -> Vec2` following the same layout rules as `Text`.
  - A per-item `scale(Vec2)` applied after layout.
  - Smaller items: a face index for TrueType collections (`.ttc`), and per-`Text` palette selection for indexed bitmap font pages (today each palette needs its own `Font`).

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
- Notes: Keep paths virtual and host-owned. Loaders never get raw filesystem access. Multiple and user-supplied sources, path case policy, and metadata queries are tracked in their own entries below.

### User-Supplied Content Sources

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md), `crates/engine-wasm/src/loader.rs`, `crates/engine-native/src/app/loader.rs`, `crates/engine-libretro/src/core.rs`
- Deferred because: Assets come from one host-owned root: the working directory on native, the origin root on web, and the `.rge` marker's directory on libretro. Players cannot point a game at content they own, and the web build cannot read local files at all.
- Revisit when: A game ships without its content (mods, user-owned data packs), or is deployed under a URL subpath.
- Notes:
  - Mountable, host-owned sources: origin, directory, archive, and a user store.
  - Web: directory picker, drag-and-drop, or a zip, copied into OPFS or IndexedDB with an index. This is separate from `ctx.storage`, which has a 16 MiB cap.
  - Native: a content-root override (CLI or environment).
  - Wasm: a base-URL option for subpath deployments.
  - Libretro: game-declared content extensions.
  - Archives as a source add a dependency (ADR 0028).
  - Loaders still never touch files. Needs an ADR extending 0008.

### Asset Path Resolution and Metadata Queries

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md), `crates/engine-core/src/loading/path.rs`
- Deferred because: Paths are exact-case and reject `..` and `\`. The only way to learn whether a file exists is to load it and wait for the failure, which is a 404 on web. Every read is a whole file.
- Revisit when: A game loads content authored on case-insensitive filesystems, resolves files through search lists, or needs a small part of many large files (for example previews from a large roster of packed files).
- Notes:
  - Opt-in case-insensitive, component-wise resolution with an ambiguity error, and case-folded dedup keys.
  - `..` allowed while it stays inside the root.
  - Async `probe(path)` and `list(dir)`, answered from the source or its index.
  - Ranged reads: `Range` requests on web, seek on native and libretro.
  - Decide in one ADR together with User-Supplied Content Sources.

### Libretro Synchronous Load Pump

- Status: Open
- Source: [ADR 0022](adr/0022-threading-and-workers.md), `crates/engine-libretro/src/loader.rs`
- Deferred because: Libretro reads and decodes up to 8 requests per `retro_run` on the core thread with no time budget, so one large asset stalls video and audio for that frame.
- Revisit when: Libretro games load large assets after startup, for example between levels or matches.
- Notes: Time-budget the pump like the wasm decode queue, or move file reads and built-in decodes to engine threads; libretro already has OS threads (ADR 0022). Custom loaders on web are tracked in Wasm Off-Main-Thread Decoding.

### Full Default Loader Coverage

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md), [ADR 0015](adr/0015-audio-formats-and-budgets.md)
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

### Sound Playback Completion

- Status: Open (v1)
- Source: [ADR 0014](adr/0014-direct-call-audio.md)
- Deferred because: A `PlaybackHandle` cannot report that a non-looping sound finished, so games cannot sequence music or reuse voice slots without guessing durations.
- Revisit when: Before the first public release.
- Notes: Stay within the direct-call model (no event queue): for example a queryable playback state that becomes finished on every backend, including streamed wasm media. The core already learns of completion from backend `Finished` events. It is also needed for priority sound channels (do not interrupt a sound that is still playing) and for voice caps enforced by games. Previously listed under Audio Playback API Extensions.

### Audio Playback API Extensions

- Status: Open
- Source: [ADR 0014](adr/0014-direct-call-audio.md), [ADR 0015](adr/0015-audio-formats-and-budgets.md)
- Deferred because: Playback covers play/stop/params, groups, loop regions, and pause/resume on every host; richer control was not needed yet.
- Revisit when: A game needs any of these:
  - initial-paused playback, seeking, or position queries;
  - fades or crossfades;
  - completion callbacks (completion state is its own v1 entry);
  - loop tags or cue points embedded in assets;
  - streamed URL sources;
  - group gain buses or a stop-all;
  - game-supplied streamed PCM sources (software synths, tracker playback, custom codecs).
- Notes: Stay within the direct-call model. There is no event queue. Game-supplied streams conflict with ADR 0015's rule that games do not choose streaming, so they need a superseding ADR, and an AudioWorklet on web. Pan parity and streamed loop regions have their own entries.

### Pan on Wasm

- Status: Open (v1)
- Source: [ADR 0014](adr/0014-direct-call-audio.md), `crates/engine-wasm/src/audio/`
- Deferred because: The web backend ignores `PlayParams::pan`. There is no panner node, so positional sound works only on native and libretro.
- Revisit when: Before the first public release.
- Notes:
  - Use a per-voice splitter, two gains, and a merger implementing the software mixer's `stereo_gains` balance law. Do not use `StereoPannerNode`: it is equal-power and would diverge from the other hosts.
  - Apply live updates through `set_params`.
  - Add a host-conformance case.

### Streamed Music: OGG and Loop Regions

- Status: Open (v1)
- Source: [ADR 0014](adr/0014-direct-call-audio.md), [ADR 0015](adr/0015-audio-formats-and-budgets.md), `crates/engine-audio/src/audio/decoder.rs`, `crates/engine-audio/src/audio/stream.rs`
- Deferred because:
  - The software mixer streams only MP3, so OGG longer than 30 s fails on native and libretro, even though ADR 0015 says OGG streams there.
  - Streamed playback ignores `loop_region` on every host: wasm logs it, and the software path drops it silently.
  - Loop regions are `f32` seconds with an explicit end.
- Revisit when: Before the first public release, since the ADR and the code disagree. Earlier if a game ships long OGG music, or music with an intro followed by a loop section.
- Notes:
  - Stream OGG via `lewton` through the MP3 worker transport.
  - Add sample-frame loop constructors with an open end (end of file), and seek or decode forward on wrap in the stream worker.
  - Wasm media elements can only wrap best-effort from `currentTime`; sample-exact wrapping needs an AudioWorklet stream.
  - Amend ADR 0014's streamed-loop consequence. Until then, warn on the software path.

### Software Mixer Resampling and Output Latency

- Status: Open
- Source: `crates/engine-audio/src/audio/mixer.rs`, `crates/engine-native/src/app/runtime.rs`
- Deferred because: The software mixer resamples with nearest-neighbor, which sounds harsh on low-rate sources (8–22 kHz). Native output uses a 1 s ring with no target fill level or drift control, so its latency is unknown.
- Revisit when: Games use low-rate sound effects, or need tight audio/visual sync.
- Notes:
  - Linear interpolation in `Playback::mix_into` and in the streamed consumer: one extra read and lerp per sample, with no allocation.
  - Keep the native ring near 2–3 frames, trim or pad to absorb drift, and report the fill level in diagnostics.
  - Measure latency per host on a device with an audio sink.

### Wasm Audio Unlock Contract

- Status: Open
- Source: [ADR 0014](adr/0014-direct-call-audio.md), plan [`0026.01`](archive/plans/0026.01-wasm-runtime-diagnostics-lifecycle.md)
- Deferred because: Playback requested before the browser's audio unlock is dropped with a console diagnostic; games cannot observe unlock state.
- Revisit when: A game needs queued pre-unlock playback or a game-visible unlock state or callback, for example looping music started on its first screen, before any user gesture.
- Notes: This is a host contract question, not a game UI mandate. Games decide how to prompt the player.

### Browser Audio Automation Coverage

- Status: Open
- Source: plan [`0012`](archive/plans/0012-mp3-wav-audio-loaders.md)
- Deferred because: wasm audio caps, pending-install diagnostics, and Blob URL cleanup are covered only by unit tests and manual browser checks.
- Revisit when: wasm games load many audio assets at once, browser memory pressure shows up, or streamed media failures need cross-browser regression coverage.
- Notes: Exercise concurrent `decodeAudioData` limits, pending encoded bytes, media element and Blob URL caps, per-frame install polling, cleanup of rejected buffers, and codec error reporting under `wasm-bindgen-test` or an equivalent runner.

## Input

### Native Analog Stick Direction

- Status: Open (v1)
- Source: [ADR 0016](adr/0016-portable-input.md), `crates/engine-native/src/app/input/controller.rs`, `crates/engine-core/src/host/controller.rs`
- Deferred because: Found by code review and not tested with a pad. gilrs reports stick Y as up-positive, the native host passes it through unchanged, and the shared mapper treats negative Y as up, so pushing the left stick up most likely reads as Down on desktop.
- Revisit when: Before the first public release.
- Notes: Negate `LeftStickY` in the native host and add a test. The D-pad and the web and libretro paths are unaffected.

### Full Physical Keyboard Vocabulary

- Status: Open
- Source: [ADR 0016](adr/0016-portable-input.md), `crates/engine-core/src/input/config.rs`
- Deferred because: `KeyboardKey` has 45 keys: letters, digits, arrows, Enter, Escape, Space, and Shift. It lacks punctuation, function keys, Ctrl/Alt/Meta, Tab, editing and navigation keys, Pause, ScrollLock, and the numpad.
- Revisit when: A game's default layout or debug keys use any of these, for example when two players share one keyboard.
- Notes:
  - Extend to the W3C `KeyboardEvent.code` physical set, mapped on winit and the DOM.
  - Replace the wasm `u64` key mask with a bitset.
  - On web, document which keys the engine consumes. Browser shortcuts such as Ctrl+T and Ctrl+1..8 cannot be intercepted.

### Ordered Input Events Within a Frame

- Status: Open
- Source: [ADR 0016](adr/0016-portable-input.md), `crates/engine-core/src/input/snapshot.rs`
- Deferred because: Input is sampled as levels once per `frame`, so a press and release between two samples is lost, and the order of transitions within one frame is unknown.
- Revisit when: A game runs its own fixed tick at a rate other than the display's, or recognizes timed button sequences (combos, charge inputs, simultaneous presses).
- Notes:
  - A bounded, allocation-free list of control and raw transitions since the previous frame, with sequence numbers and host timestamps. Level snapshots stay.
  - Native: winit and gilrs events; gilrs events are drained and discarded today.
  - Web: DOM events with `timeStamp`.
  - Libretro: synthesized from polling.
  - This reports what the host saw and adds no framework tick, so it does not touch Fixed-Tick Input Buffering, Replay, and Netplay Semantics.

### Text Input and IME

- Status: Open
- Source: plan [`0003`](archive/plans/0003-portable-input-wasm.md)
- Deferred because: Input models physical controls only; `TextInputSnapshot` stays empty.
- Revisit when: Name entry, chat, console input, UI widgets, or editor tooling needs text.
- Notes: Keep text input separate from keyboard control mappings.

### Advanced Pointer, Touch, and Cursor Input

- Status: Open
- Source: plan [`0003`](archive/plans/0003-portable-input-wasm.md)
- Deferred because: Input models one primary pointer in logical coordinates.
- Revisit when: A feature needs multi-touch, pointer capture, wheel scrolling, mouse lock, custom cursors, or on-screen touch controls.
- Notes: Platform event details stay in host runners.

### User-Rebindable Input and Controller Profiles

- Status: Open (v1)
- Source: [ADR 0016](adr/0016-portable-input.md)
- Deferred because: Bindings are static game-declared keyboard defaults, and controllers use the fixed shared mapping.
- Revisit when: A game or editor needs user-configurable controls, game-declared gamepad bindings, persisted controller profiles, or localized button labels.
- Notes:
  - Design these together. Keep `KeyboardBinding` and `ActionBinding` host-neutral.
  - User bindings are saved through `ctx.storage` ([ADR 0021](adr/0021-persistent-game-storage.md)), not a separate mechanism; their stored format needs an ADR.
  - Bindings become owned runtime data, which supersedes ADR 0016's static `&'static` tables.
  - "Press a key or button" capture needs raw device snapshots: every key, plus per-slot physical buttons and axes, connection state, and a stable id and name.
  - Also needed: controller-to-player assignment and hot-plug events.
  - Libretro frontends do their own remapping, so expose an input capability flag that lets games hide their key-configuration screens there.
  - Decide whether rebinding is engine-owned or games map raw devices themselves. Doing both doubles the API surface.

### Libretro System Buttons

- Status: Open
- Source: [ADR 0016](adr/0016-portable-input.md), `crates/engine-libretro/src/input.rs`
- Deferred because: Libretro always passes an empty `SystemInputSnapshot`, so `SystemButton::Menu` and `Back` never fire there, and games have no keyboard to fall back on.
- Revisit when: A libretro game needs pause or back navigation.
- Notes: Map them from the RetroPad (for example Start, Select+Start, or L3/R3) and name the mapping in the input descriptors.

### Haptics and Libretro Keyboard Input

- Status: Open
- Source: [ADR 0016](adr/0016-portable-input.md), plan [`0036.03`](archive/plans/0036.03-libretro-host.md)
- Deferred because: Controller support covers browser standard gamepads, `gilrs` on desktop, and RetroPad polling. Haptics and libretro keyboard callbacks are not implemented.
- Revisit when: A game needs rumble, or libretro games need keyboard input.
- Notes: Libretro keyboard callbacks need their own ADR and may only be best-effort semantic keys if the frontend cannot provide physical positions compatible with `KeyboardKey`.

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
- Deferred because: All five hosts are implemented. Native desktop proof comes from the smoke and verifier scripts, which may report `not_available` without a display or audio device; on macOS the smoke script passes (six visual captures and a real audio callback) on an Apple M1 with macOS 26.5. The Windows (MSVC) build passes the same script under Wine 10.15 on Linux (`NATIVE_DESKTOP_SMOKE_TARGET=x86_64-pc-windows-msvc`), and its engine unit tests pass under Wine and on a Windows CI runner. Libretro proof comes from local RetroArch and Mesa GLES2/GLES3 harnesses. Android proof so far is manual runs on one device (Samsung SM-J260M, Mali-T720, Android 8.1, 32-bit): all 13 examples start and render, touch maps to exact logical coordinates in `logical-viewport`, and pause/resume keeps textures. iOS proof is Simulator runs (iOS 26.4) of all 13 examples; see iOS App Host Follow-ups.
- Revisit when: Examples are advertised as fully runnable on every host, or a release needs hardware-backed proof.
- Notes: Missing pieces: hardware-backed desktop evidence (a real GPU, audio device, and controllers in CI or a lab), more libretro frontends, physical ARM runtime validation, and Android runs on more GPUs (Adreno, PowerVR, 64-bit devices), iOS runs on a physical device, and a Windows run on real hardware (Wine forwards to the host GL driver, so Windows GPU drivers are untested). Keep compile checks, harness captures, and device evidence clearly separated in reports.

### Android App Host Follow-ups

- Status: Open
- Source: [ADR 0024](adr/0024-android-app-host.md), `crates/engine-native/src/app/android.rs`, `crates/engine-native/src/app/input/controller_android.rs`, `scripts/android/build_apk.sh`
- Deferred because: The first Android slice runs games as debug-signed NativeActivity APKs with one touch pointer, key-event gamepads folded into one slot, and a GL context that is expected to survive a pause. That covers the examples on the test device, not every phone or a store release.
- Revisit when: A game ships to a store, needs more than one controller or analog sticks on Android, uses multi-touch, or a device loses its EGL context on resume.
- Notes:
  - Controllers: winit exposes Android gamepads only as key events without a device id, and no stick or hat axes. Per-device slots and analog input need `MotionEvent` axes from `android-activity` directly.
  - Touch: only the first finger drives the pointer. Multi-touch needs a portable touch snapshot (a public API shape and an ADR).
  - Context loss: `resume_surface` fails with an error if `eglMakeCurrent` fails; recreate the context and run the graphics-reset path instead.
  - Release packaging: release signing, Android App Bundles, version codes, icons, and 16 KB page-size alignment for newer devices.
  - Full screen: sticky immersive mode is always on. Display cutouts (notches) are not requested yet (`layoutInDisplayCutoutMode`, API 28+), and games cannot opt out; a `SetFullscreen` host effect (see Window and Display Host Effects) would cover both.
  - Back: games that ignore `SystemButton::Back` cannot be left with Back, only with Home. A default (finish on Back unless the game opts out) would be a host policy decision.
  - Evidence: no CI device or emulator run yet; CI only compiles the Android targets. When testing by hand, launch with the screen on: the test device's system force-stopped apps (`am_kill ... stop`) started while it was turning the screen off.

### iOS App Host Follow-ups

- Status: Open
- Source: [ADR 0027](adr/0027-ios-app-host.md), `crates/engine-native/src/app/gl/context_ios.rs`, `crates/engine-native/src/app/input/controller_none.rs`, `scripts/ios/build_app.sh`
- Deferred because: The first iOS slice runs games as app bundles in the Simulator with one touch pointer and no controllers. That covers the examples there, not a physical device or a store release.
- Revisit when: Testing on a device (first target: an iPhone 8 on iOS 16), a game needs controllers or multi-touch on iOS, or a game ships to the App Store.
- Notes:
  - Evidence: every example ran in the iOS 26.4 Simulator (iPhone 17) on an M1 Mac, including background and return. No physical device run yet, and touch was not exercised (the Simulator has no scripted tap). CI only compiles and links.
  - Device signing: `build_app.sh --device` embeds `IOS_PROVISIONING_PROFILE` and signs with its entitlements; untested on a device. `devicectl` installs only on iOS 17+, so an iPhone 8 needs Xcode's Devices window or another installer.
  - Controllers: read `GameController.framework` (`GCController`) into the portable controller snapshot.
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
  - Not built yet: `aarch64-pc-windows-msvc`, icons, version resources, and installers.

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

### Frame Pacing, Time, and Focus for Games

- Status: Open
- Source: [`principles.md`](principles.md) (non-goals), [ADR 0022](adr/0022-threading-and-workers.md), `crates/engine-core/src/game.rs`, host runtimes
- Deferred because:
  - `FrameContext` gives only `dt`, and each host derives it differently: native caps it at 250 ms, wasm does not cap it, and libretro uses a constant 1/60 s.
  - Games get no pacing mode, no monotonic or wall clock (`Instant` and `SystemTime` panic on `wasm32-unknown-unknown`), and no focus state.
- Revisit when: A game runs a fixed-step simulation, seeds randomness from time, measures its own frame cost, or pauses when the window loses focus.
- Notes:
  - Report, do not schedule. That keeps the "no framework-owned fixed tick" non-goal.
  - Add: a pacing mode (`Fixed { hz }` on libretro, `Variable` elsewhere), monotonic elapsed time, a wall-clock or entropy seed, and a focus or visibility flag.
  - Also: one shared dt cap applied on wasm too, and a native frame limiter for when the swap interval cannot be set (the `Poll` loop spins today).
  - Later: a configurable libretro frame rate via `SET_SYSTEM_AV_INFO`.
  - This is a public API shape, so it needs an ADR.

### Leveled Host Logging

- Status: Open
- Source: [ADR 0004](adr/0004-error-handling.md), `crates/engine-core/src/effects.rs`
- Deferred because: `HostEffect::ReportError` is the only portable output, libretro shows every report on screen, and `eprintln!` from game code is lost on web.
- Revisit when: Games need to log content warnings or diagnostics on every host.
- Notes: Add `HostEffect::Log { level, message }`, or a `log` facade, which is a new dependency and needs an ADR 0028 update. Route it to stderr (logcat on Android), the browser console, and the libretro logger, never the frontend OSD.

### Window and Display Host Effects

- Status: Open
- Source: [ADR 0024](adr/0024-android-app-host.md), `crates/engine-core/src/effects.rs`
- Deferred because: Host effects cover quit, output size, title, error reports, and graphics reset. There is no control over fullscreen, cursor, vsync, icon, or resizing, and native vsync is fixed at 1.
- Revisit when: A game offers display options in its settings.
- Notes:
  - `SetFullscreen` (on web, deferred to the next user gesture) and `SetCursorVisible`.
  - Native only: `SetVsync`, window icon, resizable flag. Libretro ignores all of them.
  - Related small queries: launch options (argv, URL query, `.rge` marker contents) and preferred locale.

### Frame Capture and File Export

- Status: Open
- Source: `crates/engine-glow/src/capture.rs`
- Deferred because: Framebuffer readback exists only for diagnostics and smoke tests, and games cannot hand a file to the user.
- Revisit when: A game offers screenshots or exports user data.
- Notes:
  - `HostEffect::CaptureFrame`, with the RGBA delivered on a later frame.
  - `ExportFile { name, bytes }`: user directory on native, Blob download on web, save directory on libretro.

## Helpers and Documentation

### Stale Indexed-Image Calls in the Guide

- Status: Open
- Source: `spec/references/game-engine-guide.md` (around line 448 and Appendix A)
- Deferred because: Found during review. The guide's indexed-image examples still use `get_or_create_palette_variant` and `create_indexed_image(indices, w, h)`. The current API is `palette_variant(...)` and `create_indexed_image(IndexedImageData)`.
- Revisit when: The guide is next edited, or when the palette variant spike changes the API anyway.
- Notes: Fix together with any API change from the Palette Variant Memory Footprint spike.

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
- **Sprite shader sampled the wrong texels:** the fragment shader computed its coordinate at `mediump` (fp16 on Mali and Adreno), which cannot address every texel of 2048- and 3200-wide textures. Shader variants now sample the varying directly unless the draw repeats, and skip the ColorTransform math without a color effect (branch `perf/indexed-sprites`).
- **Shared GL and audio execution:** `engine-glow` and `engine-audio`, in PR #2 (plans `0036.01`, `0036.02`).
