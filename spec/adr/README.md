# Architecture Decision Records

Each file here records one decision that is expensive to reverse, why we made
it, and what it costs. ADRs are short (20–40 lines) and describe the decision,
not the implementation steps. How the decision is carried out lives in the code,
its `//!` module comments, tests, and the commit or PR description.

## When to write one

Write an ADR when a change:

- adds, replaces, or removes an external dependency;
- fixes a public API shape that game code or host runners depend on;
- defines an on-disk, wire, or asset format;
- sets a cross-cutting invariant (threading, ownership, coordinates, units,
  draw order, lifecycle);
- changes a rule in [`../principles.md`](../principles.md) or reverses an
  earlier ADR.

Do not write one for choices that stay inside a module and can change without
touching callers. Explain those in a code comment instead.

## Format and lifecycle

- File name: `NNNN-kebab-case-title.md`, using the next free number. Never reuse
  a number.
- Copy [`TEMPLATE.md`](TEMPLATE.md). Status is `Accepted` or
  `Superseded by NNNN`.
- Merging the change that adds an ADR accepts it, so an ADR is written as
  `Accepted`; every ADR on `main` is accepted.
- Accepted ADRs are not rewritten. To change a decision, write a new ADR, mark
  the old one `Superseded by NNNN`, and update its row in the index. Fixing
  typos or broken links is fine.
- Add the ADR to the index below in the same change that implements it.
- If the ADR changes a principle, update `../principles.md` in the same change.

ADRs 0002–0019 were distilled on 2026-10-29 from the archived plans in
[`../archive/plans/`](../archive/plans/). Their `Origin` lines point to the plans
that hold the full history.

## Index

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-record-decisions-as-adrs.md) | Record decisions as ADRs instead of plans | Accepted |
| [0002](0002-three-hosts-one-game.md) | One `Game` implementation runs on native, wasm, and libretro | Superseded by 0024 |
| [0003](0003-workspace-crate-boundaries.md) | Workspace crate boundaries | Accepted; amended by 0099 (`engine-files`) and 0102 (published `rge-*` names) |
| [0004](0004-error-handling.md) | `anyhow` at API boundaries, `thiserror` for typed errors | Accepted |
| [0005](0005-single-threaded-game-thread.md) | Single-threaded game thread with host-owned load pumps | Superseded by 0022 |
| [0006](0006-store-backed-asset-handles.md) | Store-backed, owner-scoped `Copy` asset handles | Accepted |
| [0007](0007-submit-and-forget-loading.md) | Submit-and-forget loading over channels | Accepted |
| [0008](0008-custom-loaders-and-asset-paths.md) | Custom loaders, `Asset` marker, and virtual asset paths | Accepted |
| [0009](0009-retained-mode-renderer.md) | Retained-mode renderer with typed items | Accepted |
| [0010](0010-gl-family-baseline.md) | WebGL1/GLES2-compatible GL-family baseline | Superseded by 0026 |
| [0011](0011-logical-viewport-and-coordinates.md) | Logical viewport, projection, and coordinate conventions | Accepted; amended by 0100 (libretro frames no larger than the screen) |
| [0012](0012-indexed-images-cpu-palettes.md) | Indexed images become CPU-converted palette variants | Superseded by 0030 |
| [0013](0013-text-rendering.md) | One `Font`/`Text` path for TTF and bitmap fonts | Accepted; fonts read as 0072 says, fallback faces in 0073; amended by 0101 (`TextSnap::WhenMinified`) |
| [0014](0014-direct-call-audio.md) | Direct-call audio over a host-owned `AudioBackend` | Superseded by 0034 |
| [0015](0015-audio-formats-and-budgets.md) | Built-in audio formats, resident budget, and streaming | Superseded by 0035 |
| [0016](0016-portable-input.md) | Portable player input and controller mapping | Superseded by 0036 |
| [0017](0017-game-facing-api-style.md) | Game-facing API style | Accepted |
| [0018](0018-external-dependencies.md) | External dependency set and policy | Superseded by 0023 |
| [0019](0019-documentation-site.md) | Documentation site on Zola and Cloudflare Workers | Superseded by 0029 |
| [0020](0020-per-frame-texture-upload-budget.md) | Per-frame texture upload budget with deferred draws | Superseded by 0042 (who sets the budget) and 0069 (deferring drawn textures) |
| [0021](0021-persistent-game-storage.md) | Persistent game storage with pluggable backends | Accepted |
| [0022](0022-threading-and-workers.md) | Single-threaded game thread with message-passing workers | Accepted |
| [0023](0023-external-dependencies.md) | External dependency set and policy (serde and postcard) | Superseded by 0025 |
| [0024](0024-android-app-host.md) | One `Game` implementation also runs as an Android app | Superseded by 0027 |
| [0025](0025-external-dependencies.md) | External dependency set and policy (Android host) | Superseded by 0028 |
| [0026](0026-gl-family-baseline-with-core-profile.md) | GL-family baseline with a core-profile dialect for macOS | Accepted |
| [0027](0027-ios-app-host.md) | One `Game` implementation also runs as an iOS app | Accepted |
| [0028](0028-external-dependencies.md) | External dependency set and policy (iOS host) | Superseded by 0031 |
| [0029](0029-releases-and-docs-deploys.md) | Releases with release-please, and docs deployed per release | Accepted; amended by 0102 (crates.io publishing, GitHub Pages, CI on every pull request) |
| [0030](0030-gpu-palettes-atlases-and-large-images.md) | Indexed images draw with a GPU palette lookup, from atlases or tiles | Superseded by 0042 (who sets the resident budget only) and 0043 (image placement); amended by 0091 (a caller may give the largest index) and 0096 (the lookup is where the image is drawn) |
| [0031](0031-android-api-22-and-opensl-es.md) | Android apps run from API 22, with OpenSL ES audio | Superseded by 0038 (dependency set only) |
| [0032](0032-premultiplied-blending-and-color-transforms.md) | Premultiplied blending and palette-style color transforms | Accepted; amended by 0086 (untinted shader programs) |
| [0033](0033-texture-prewarm.md) | Texture prewarm requests within the upload budget | Accepted |
| [0034](0034-loop-regions-in-frames-on-every-sound.md) | Direct-call audio: loop regions in frames, group volume, and unlock queueing | Accepted; OGG seeks as 0090 says |
| [0035](0035-audio-formats-streaming-and-pcm-streams.md) | Audio formats, resident budget, streaming, and game-fed PCM streams | Superseded by 0090 (decoders only) |
| [0036](0036-input-events-raw-devices-and-runtime-bindings.md) | Input: shared collector, ordered events, raw devices, and runtime bindings | Accepted |
| [0037](0037-frame-time-pacing-and-focus.md) | Frame time, pacing, and focus on `FrameContext` | Accepted |
| [0038](0038-log-facade-and-window-effects.md) | Game logging through the `log` facade, window host effects, and the dependency set | Superseded by 0050 (dependency set only) |
| [0039](0039-asset-sources-and-queries.md) | Asset sources, path policy, metadata queries, and ranged reads | Accepted; amended by 0103 (`cargo rge asset-index` writes the index) |
| [0040](0040-logical-render-resolution.md) | Optional rendering at the logical resolution | Accepted; amended by 0084 (the web canvas store) and 0100 (libretro draws at its output size) |
| [0041](0041-explicit-image-shrinking.md) | Oversized mesh images warn, and only the game shrinks images | Accepted |
| [0042](0042-game-set-texture-budgets.md) | Games set the texture upload and resident budgets | Accepted |
| [0043](0043-explicit-atlases.md) | Images get their own texture; atlases are explicit | Superseded by 0068 (how unloaded space returns only) |
| [0044](0044-cached-layer-runs.md) | Unchanged layers are reused, and layer transforms move on the GPU | Superseded by 0052 (shared buffers and tail upload) and 0053 (shared-priority stamps); amended by 0101 (`TextSnap::WhenMinified` bakes only while minified) |
| [0045](0045-region-texture-uploads.md) | Textures that change in place upload only what changed | Accepted |
| [0046](0046-culling-at-extraction.md) | Items that cannot show are culled at extraction | Accepted |
| [0047](0047-missing-assets-fail-with-asset-not-found.md) | Missing assets fail with `AssetNotFound`; `take_binary` returns the bytes | Accepted |
| [0048](0048-honest-ranged-reads.md) | Ranged reads report what they fetched; the end of a file behaves the same everywhere | Accepted |
| [0049](0049-capped-offscreen-image-and-present-filter.md) | An offscreen image capped at the output, and a present filter | Accepted; amended by 0084 (the web canvas store), 0100 (libretro frames follow its rule) and 0101 (a scene drawn larger than the output) |
| [0050](0050-keep-the-screen-on.md) | Games choose when the screen stays on, and the dependency set | Superseded by 0068 (dependency set only) |
| [0051](0051-whole-layer-color.md) | A whole-layer color is a uniform folded in the vertex shader | Accepted |
| [0052](0052-a-gpu-buffer-per-layer-run.md) | Each layer run keeps its geometry in GPU buffers of its own, replaced whole | Accepted |
| [0053](0053-draw-order-per-layer.md) | Each layer keeps its own draw order | Accepted |
| [0054](0054-android-input-without-winit.md) | The Android host reads its own input queue | Accepted |
| [0055](0055-controller-rumble.md) | Controller rumble through `ctx.rumble` | Accepted |
| [0056](0056-layer-color-grey-and-invert.md) | A layer color can grey and invert, folded into each item's own | Accepted |
| [0057](0057-palette-text-hard-edged-fonts-and-font-metrics.md) | Palette text, hard-edged TrueType fonts and font metrics | Accepted; amended by 0063 (fonts of both page kinds) |
| [0058](0058-mesh-vertex-homogeneous-weight.md) | A mesh vertex carries a homogeneous weight for perspective | Accepted |
| [0059](0059-exact-blend-weights.md) | Blend weights are exact floats, not 255ths | Accepted |
| [0060](0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md) | A clear mode that keeps the frame in an offscreen image | Accepted; amended by 0101 (supersampled libretro frames go through the image) |
| [0061](0061-optional-loads-for-searches.md) | Optional loads for searches, and a content root that says where it came from | Accepted |
| [0062](0062-premultiplied-alpha-textures-and-image-filters.md) | Premultiplied-alpha textures, and images that choose their filter | Accepted |
| [0063](0063-bitmap-fonts-of-both-page-kinds.md) | Bitmap fonts of both page kinds, drawn in letter order | Accepted |
| [0064](0064-flush-requests-report-their-own-outcome.md) | Flush requests report their own outcome | Accepted |
| [0065](0065-ios-controllers-and-generic-browser-pads.md) | iOS controllers, and browser pads without the standard mapping | Accepted; amended by 0078 (pads SDL knows) |
| [0066](0066-frame-stages-recorded-only-when-compiled-in.md) | Frame stages recorded only when compiled in, and a present quad that stays | Accepted |
| [0067](0067-the-mix-rate-is-a-request-on-cpal-hosts.md) | The mix rate is a request on cpal hosts | Accepted; amended by 0105 (the opened stream settles the format, channels included) |
| [0068](0068-atlases-reuse-freed-space-and-free-what-nothing-draws.md) | Atlases reuse freed space, count their memory, and free only what nothing draws | Superseded by 0090 (dependency set only) |
| [0069](0069-what-a-frame-draws-always-uploads.md) | What a frame draws always uploads; the budget paces prewarm | Accepted |
| [0070](0070-adding-to-an-atlas-within-a-limit.md) | Adding to an atlas within a limit, and what each page holds | Accepted |
| [0071](0071-no-writes-into-textures-the-gpu-may-be-reading.md) | No writes into textures the GPU may still be reading | Accepted; amended by 0088 (which submissions the web host fences) |
| [0072](0072-truetype-outlines-read-when-drawn.md) | TrueType outlines read when a glyph is drawn | Superseded by 0090 (dependency set only) |
| [0073](0073-truetype-fallback-faces.md) | TrueType fonts draw missing characters from fallback faces | Accepted |
| [0074](0074-program-files-app-source.md) | `app://`: files shipped beside the program | Accepted |
| [0075](0075-repeated-frames-under-both-clear-modes.md) | Repeated frames under both clear modes | Accepted |
| [0076](0076-games-can-ask-whether-workers-run-in-the-background.md) | Games can ask whether workers run in the background | Accepted |
| [0077](0077-desktop-controller-mapping-tables.md) | The desktop host ships its own controller mapping tables | Accepted |
| [0078](0078-web-host-known-pad-layouts.md) | The web host reads pads SDL knows with their SDL layout | Accepted |
| [0079](0079-android-browser-pads-in-the-standard-order.md) | On Android the web host reads every pad in the standard order | Accepted |
| [0080](0080-games-can-be-fullscreen-on-touchscreens.md) | A game can be fullscreen on touchscreens | Accepted |
| [0081](0081-games-can-be-fullscreen-on-televisions.md) | A game can be fullscreen on televisions | Accepted |
| [0082](0082-the-web-host-checks-gl-errors-where-storage-is-allocated.md) | The web host checks GL errors only where texture storage is allocated | Accepted |
| [0083](0083-games-reserve-their-webassembly-memory-at-startup.md) | A game can reserve its WebAssembly memory at startup | Accepted |
| [0084](0084-the-web-host-lets-the-compositor-scale-a-logical-frame.md) | The web host lets the compositor scale a frame made at the logical size | Accepted |
| [0085](0085-the-web-host-asks-the-browser-each-frame-only-what-no-event-says.md) | The web host asks the browser each frame only what no event says | Accepted |
| [0086](0086-untinted-shader-programs.md) | Batches with no tint draw with untinted shader programs | Accepted |
| [0087](0087-a-frame-visits-the-layers-that-changed.md) | A frame visits the layers that changed, not every layer | Accepted |
| [0088](0088-the-web-host-fences-only-submissions-a-placement-may-need.md) | The web host fences only the submissions a placement may need | Accepted |
| [0089](0089-32-bit-arm-builds-assume-neon.md) | 32-bit ARM builds assume NEON | Accepted; amended by 0093 (the CPU renderer holds NEON assembly) |
| [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md) | `symphonia` decodes MP3 and OGG Vorbis, resident and streamed | Accepted; dependency set superseded by 0095 |
| [0091](0091-indexed-images-from-a-lent-buffer-with-a-known-largest-index.md) | Indexed images from a lent buffer, with a largest index the caller knows | Accepted |
| [0092](0092-a-cpu-renderer-and-a-host-for-gpu-less-sticks.md) | A CPU renderer (`engine-soft`) and a host for GPU-less sticks (`engine-sunxi`), a device host beside the five | Accepted |
| [0093](0093-the-cpu-renderers-vector-loops-are-neon-assembly-for-32-bit-arm.md) | The CPU renderer's vector loops for 32-bit ARM are NEON assembly | Accepted |
| [0094](0094-a-meshs-geometry-has-a-revision.md) | A mesh's geometry has a revision that changes with its vertices | Accepted |
| [0095](0095-the-cpu-renderer-draws-desktop-and-libretro-games.md) | The CPU renderer draws desktop and libretro games, chosen by the person running them and as a fallback from OpenGL; `softbuffer` shows it | Accepted; dependency set superseded by 0099 |
| [0096](0096-an-indexed-image-takes-its-palette-where-it-is-drawn.md) | An indexed image takes its palette where it is drawn, GPU or CPU; no host keeps an RGBA copy | Accepted |
| [0097](0097-vector-loops-for-other-processors-are-the-compilers.md) | The CPU renderer's loops for other processors are written for the compiler to vectorise, with AVX2 chosen at run time and one loop in intrinsics | Accepted |
| [0098](0098-whole-files-can-load-mapped.md) | Whole files can load mapped, as `FileBytes`: a read-only mapping where the host can map, else the heap | Accepted |
| [0099](0099-engine-files-maps-files-with-memmap2.md) | `engine-files` maps files for the native hosts, with `memmap2` | Accepted; dependency set superseded by 0100 |
| [0100](0100-libretro-frames-no-larger-than-the-screen.md) | Libretro frames are no larger than the screen by default (core option "Output size"), within a maximum that grows on demand; `libc` for the EGL probe | Accepted; amended by 0101 (core option "Output quality") and 0111 (the frame's right and top edges are drawn again past it) |
| [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) | Libretro frames smaller than the game are drawn at 1.5 times by default and scaled down (core option "Output quality"), and `TextSnap::WhenMinified` snaps text only while the scene is minified | Accepted; amended by 0111 (the frame's right and top edges are drawn again past it) |
| [0102](0102-crates-io-and-github-pages.md) | Crates on crates.io as `rge-*` with their library names kept, published by trusted publishing; docs on GitHub Pages; CI on every pull request | Accepted; amended by 0103 (`rge-cli` is published) and 0115 (`rge-vita` and `rge-net` are) |
| [0103](0103-rge-cli-builds-and-packages-games.md) | `rge-cli` (`cargo rge`) builds and packages games from their own folder: content root is the package folder, `[package.metadata.rge]`, artifacts from Cargo's messages, exact wasm-bindgen match without downloads; `web` and `asset-index` first | Accepted; amended by 0104 (icons in APKs) |
| [0104](0104-a-games-icon.md) | A game's icon comes with its window (`GameConfig::icon`, one PNG in the program) or its package (`icon`, `icon-foreground` and `icon-background` for `cargo rge apk`) | Accepted |
| [0105](0105-the-mix-follows-the-stream-that-opened.md) | The mix runs in the format of the stream that opened: the request, else the device's own rate, else its default config; cpal 0.18.2 at least | Accepted |
| [0106](0106-playstation-vita-host.md) | An experimental PlayStation Vita host (`rge-vita`) that draws with GXM, with a shader pair written in the crate; opt-in through `scripts/vita/build.sh` | Accepted; amended by 0114 (games outside the repository) and 0115 (published) |
| [0107](0107-a-webrtc-link-between-two-players.md) | A WebRTC link between two players (`rge-net`), on native hosts through `rtc` and in browsers through their own; the game brings the introducing texts | Accepted; amended by 0114 (path overrides on the Vita), 0115 (published) and 0116 (`finish` and `path`) |
| [0108](0108-sound-is-mixed-on-its-own-thread.md) | Hosts that own their sound output mix on a thread of their own; the game thread keeps `Audio`, and the two halves of the mixer talk through bounded queues | Accepted |
| [0109](0109-weighted-and-solid-palette-programs.md) | Untinted batches with blend weights, and those drawn through palettes of opaque and clear colors only, have shader programs of their own | Accepted |
| [0110](0110-images-whose-pixels-can-be-made-again.md) | `ImageData::made_again_by` says how to make an image's pixels again, so hosts that upload textures don't keep them in memory | Accepted |
| [0111](0111-libretro-frames-repeat-their-edges.md) | Libretro frames repeat their right and top edges in the frontend's framebuffer, so a frontend that smooths mixes no clear color into them | Accepted |
| [0112](0112-opaque-grey-pictures-at-one-byte-per-texel.md) | An opaque grey picture with a texture of its own takes one byte per texel where the GPU reads that as grey (`RendererBackendCaps::grey_textures`); found by the renderer, with nothing to set | Accepted |
| [0113](0113-a-game-is-told-the-heap-it-starts-with.md) | A game is told the heap it starts with: `FrameContext::available_heap_bytes`, `None` where it has no fixed size | Accepted |
| [0114](0114-vita-games-outside-the-engine.md) | Vita games outside the repository: files from a folder on the memory card, errors shown on the screen, `scripts/vita/build.sh --game` | Accepted; amended by 0115 (`rge-vita` is published) |
| [0115](0115-new-crates-are-published-in-beta.md) | New crates are published with the others, marked as beta until tried where they run: `rge-vita` and `rge-net` | Accepted |
| [0116](0116-a-link-finishes-and-tells-its-path.md) | `Link::finish` ends a link once the other side has every message, `Link::path` says direct or relayed, and `look_up_name` shares the look-up with a game on the Vita | Accepted |
