# Engine Constitution

These are the decisions every plan in this repository must respect. They are **locked** — changing one is an explicit constitutional amendment, not a plan-level decision. If a plan proposes a change that conflicts with any rule below, the plan must declare the conflict in its `Locked Decisions` table prefixed with `[amendment]`, and the user must approve the amendment via Phase 4 before implementation begins. See *Amendment process* at the end of this file.

The body of these decisions originates in `spec/references/game-engine-guide.md`; that doc carries the full API material and rationale. This file is the curated, plan-facing summary — short bullets, no examples.

---

## 1. Error handling

- `anyhow::Error` for all fallible APIs.
- `thiserror` for concrete error types, downcastable from `anyhow::Error`.

## 2. `Game` trait contract

- A game implements `Game::config()`, `Game::loaders()`, `Game::new(ctx)`, `Game::frame(ctx)`, and (optionally) `Game::on_graphics_reset(ctx)`.
- The single entry point is `engine::run!(MyGame)`, which expands to the right platform shim per target. The same `Game` source compiles on native, web (wasm), and libretro.
- `Game::frame(ctx)` is the **only** per-frame callback. There is no fixed-tick / sync split. Frame cadence is owned by the host runner.
- `HostAdapter` is internal. Game authors never implement it.
- Resources may be created and used inside the same `frame(ctx)` call. There is no deferred-creation rule and no framework-enforced readiness gate.

## 3. Threading & concurrency

- The game thread is **single-threaded**. `Renderer` and `Audio` are not `Send`/`Sync`. `Game::frame` sees only synchronous calls.
- Loaders run on a host-runner-owned load pump (thread pool on native, async task on wasm, synchronous loop on libretro). Heavy parsing happens off the game thread on worker-capable platforms.
- `Game::frame(ctx)` never blocks on I/O or parsing.
- The load pipeline carries `Send + 'static` bounds unconditionally, with `Sync` added where the type is shared. Only pure Rust data crosses the pipeline — backend-native handles stay inside backend types.

## 4. Asset model

- Asset resources (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`) are **store-backed handles**. Built-in asset handles are slim `Copy` keys into centralized stores; generic/custom handles follow the same direction when implemented.
- Built-in asset resources have explicit owner-side unload/destroy calls. Unload/destroy is idempotent; non-idempotent operations on stale asset handles return `Err(StaleHandle)` and never panic.
- Runtime items (`Sprite`, `Mesh`, `Text`, `Layer`, `AudioGroup`) remain **ID-based** with explicit `destroy_*`. Destroy is **cascading + idempotent**; non-idempotent operations on stale IDs return `Err(StaleHandle)` and never panic.
- Asset handles can go stale after explicit unload/destroy. Generation checks must prevent stale handles from resolving to reused entries.

## 5. Loading model

- `Assets` is a subsystem distinct from `Renderer` and `Audio`. The game calls `assets.load_audio`, `load_image`, `load_ttf`, `load_binary`, or the generic `assets.load::<T>(path)`.
- **Submit-and-forget.** Every `load_*` call returns a store-backed handle synchronously; fetch, parse, and install complete asynchronously. Playback and sprite creation work on a still-loading handle (the voice queues; the sprite renders nothing until ready).
- **Loads are deduplicated** by `(path, asset type)`.
- Communication between framework and host runner uses **channels, not method pairs**: `Assets::load_channels()` returns `Some(LoadChannels { requests, completions })` exactly once at startup. The frame loop carries no per-frame drain/deliver ceremony.
- **Completions arrive out of order.** Parent loaders store child handles via `LoadDeps::load`; game code gates pure data dependencies through owner-side status/borrow APIs, while renderer-backed image dependencies that support pending creation should be built into pending renderer resources instead of being waited on first.
- A `Loader` has one parsing method (`fn load(&self, stream, deps) -> anyhow::Result<Self::Output>`) plus `fn extensions(&self) -> &'static [&'static str]`. Loaders do **not** receive `&mut Renderer` / `&mut Audio`.
- `Assets::prepare()` owns completion settling; hidden host-runner prepare bridges hand parsed image/font/sound payloads to `Renderer` and `Audio` for subsystem-owned install. Reference host runners call these between frames; game code never calls them directly.
- Loaders are extensible via `Assets::register_loader<L: Loader>(loader)`. Default coverage: WAV (`hound`), OGG (shared software worker decode on native/libretro and browser audio paths on wasm), MP3 (`puremp3` and streamed decode on native/libretro, browser audio paths on wasm), PNG and JPEG (`image`), TTF (`fontdue` or `rusttype`), raw bytes. Anything else is opt-in via `Game::loaders()`.
- Content loading uses seekable streams: `Box<dyn ReadSeek + Send + 'static>`.

## 6. Renderer model

- The renderer is **retained-mode**: cache-friendly, safe across graphics reset, cheap per-frame updates.
- Indexed → RGBA conversion is **CPU-only**, no shader.
- The output `Viewport` is a **singleton** logical viewport owned by `Renderer`; it may be changed only through the approved renderer logical-viewport API and is not a runtime resource.
- Sprite items use a unified `SpriteSource` accepting `Image`, `AtlasRegion`, or `PaletteVariant`. Indexed/palette behavior stays at the resource level, not as a separate item kind.
- Per-item mutation is **typed**: `update_sprite`, `update_mesh`, `update_text`. There is no generic `update_item`.
- Draw order within a layer is `(layer.priority, item.z: i32, insertion_order)`. Ties break by insertion order.
- The framework rebuilds GPU objects from CPU mirrors automatically after a graphics-context reset. `Game::on_graphics_reset(ctx)` exists for any extra game-side reassertion.

## 7. Audio model

- The game-facing API is **direct-call**: `audio.play(sound, params)?`, `audio.stop(handle)`, `audio.set_params(handle, ...)`. There is no event queue.
- `AudioBackend` is a **host-runner seam**, not a game concern. Game code never imports a backend type.
- The wasm reference backend is `WebAudioBackend`, which consumes resident `Pcm`/`Encoded` and streamed browser-media payloads; `fill` is a no-op. The native reference backend is a software mixer that consumes resident PCM and streamed encoded payloads. The libretro backend shares the device-independent software mixer and resident/streamed decoding with native; its frontend owns audio output.
- Backend-native handles never cross into framework-owned types.
- On software-mixer backends, the host runner drives `Audio::fill` per platform's audio model (callback shim on native; push from `retro_run` on libretro). Libretro submits silence when nothing is playing so the frontend's audio clock advances.
- `AudioConfig { sample_rate, channels }` is consumed by software-mixer backends at construction; graph backends ignore it.

## 8. Platform independence

- No hard dependency on macroquad or miniquad.
- Game code contains no platform `#ifdef`s — the host runner owns input sampling, audio output, filesystem, and graphics context.
- Any framework or host-runner change must compile and behave correctly on **all three host targets**: native, web (wasm), libretro.

## 9. Non-goals

- **Save-state support is not part of the framework contract.** Games that need it implement it over their own gameplay state. There is no `SaveStateGame`, no `serialize_state` / `deserialize_state`, no restore protocol.
- The framework does not own a fixed-tick loop and does not impose simulation determinism. Deterministic gameplay (for libretro netplay, replays, rollback) is the game's responsibility.

---

## Amendment process

1. Identify the rule being amended; quote it.
2. Open a top-level plan (`spec/plans/NNNN-...md`) whose `Locked Decisions` table includes the amendment as a single entry, with the decision text prefixed by `[amendment]` (e.g. `"[amendment] Replace the default native audio backend"`). The tag is what permits editing this file as implementation Step 0.
3. Run the normal Phase 4 gate with the user. If approved, implementation Step 0 is to update this file and any affected sections of `spec/references/game-engine-guide.md` to match, then proceed with the implementation.
4. No code-level workaround is allowed for an unapproved amendment — review must block it.

## Platform amendment (0037)

The user cancelled standalone mobile development. Plan `0037` replaces the
previous four-host requirement with native desktop, web (wasm), and libretro.
Android/iOS app runners are outside scope; GLES and ARM remain libretro capabilities.
