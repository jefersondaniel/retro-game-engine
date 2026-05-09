# 2D Runtime & Render Framework — Practical Usage Guide (Draft for Team Review)

**This is a generic, reusable 2D game engine.**
The framework's core is game-agnostic. Game-specific concerns (asset formats, coordinate systems, parallax DSLs, HUD layout) belong in a helper layer on top.

> **Motivation.** This framework was originally designed to host M.U.G.E.N-style fighting games. M.U.G.E.N-specific patterns (SFF assets, P1/P2 palette variants, parallax DSL, fighting-game HUDs) live in **Appendix A**, mapped onto the generic primitives in Sections 1–6.

**Purpose:** A **portable game framework** so you can write your game logic **once** and compile to multiple platforms: **Libretro (RetroArch), Mobile (Android/iOS), Web (WebAssembly), and Standalone desktop**.

**HostAdapter is the primary way to use this library.**

If your goal is to support **Libretro + Mobile + Web** (the main targets of this project), you implement `HostAdapter`. It is the contract that makes cross-platform compatibility automatic.

`HostAdapter` (`frame(ctx)` + `on_graphics_reset(ctx)`) is what enables:
- Graphics context reset handling (critical for mobile and web)
- Host-owned input, audio, and file loading
- The **same game code** running everywhere without platform-specific branches

What the framework deliberately does **not** do:
- It does not own a fixed-tick loop or impose simulation determinism. Game pacing is the HostAdapter's responsibility (use `ctx.dt`, or run your own accumulator). Libretro netplay and replays — if you want them — require deterministic gameplay logic on your side.
- It does not provide save-state support. If your game needs save-states, you serialize whatever gameplay state matters to you over an API of your own.

If you don't want `HostAdapter`, this library is not for you. There are many other lightweight renderers for single-platform games. This framework exists specifically to solve the **write once, run on Libretro + Mobile + Web** problem.

**Vocabulary used throughout this doc:**
- **framework** — this library.
- **HostAdapter** (or *HostAdapter impl*) — the user's game-side runtime that implements the `HostAdapter` trait.
- **host runner** — the platform-side loop (libretro shim, standalone window, web bootstrap, etc.) that drives `frame(ctx)` and owns the GL context, audio device, and filesystem.

**Key Decisions Already Locked:**
- `anyhow::Error` for all fallible APIs; `thiserror` for concrete error types (downcastable from `anyhow::Error`)
- **`HostAdapter::frame(ctx)`** as the single per-frame callback; **`on_graphics_reset(ctx)`** for context-loss recovery. No fixed-tick / sync split — pacing is host-runner owned, save-state support is not a framework concern
- No high-level `Game` trait (game logic lives in `HostAdapter::frame`)
- Retained-mode renderer for items — cache-friendly, safe across graphics reset, cheap per-frame updates
- **Asset resources are refcounted handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`). `Clone` is cheap; the underlying asset is freed automatically when the last clone is dropped *and* nothing inside the framework still references it. This replaces `destroy_*` calls for asset-like resources
- **Items (`Sprite`, `Mesh`, `Text`) and `Layer` and `AudioGroup` remain ID-based** with explicit `destroy_*` and cascading + idempotent semantics — they're per-frame retained graphics / runtime state, not reusable assets
- CPU-only indexed → RGBA conversion (no shader)
- **Single-threaded framework** (host runner services may be async; the HostAdapter sees only synchronous calls)
- No hard dependency on macroquad/miniquad
- **Loading is its own subsystem (`Assets`), separate from `Renderer` and `Audio`.** The HostAdapter calls `assets.load_audio(path) -> Sound`, `assets.load_image(path) -> Image`, `assets.load_ttf(path, size) -> Font`, `assets.load_binary(path) -> BinaryAsset`. `Renderer` keeps only the synchronous in-memory constructors (`create_image`, `create_indexed_image`, `create_ttf_font`, `create_bitmap_font`, …); `Audio` keeps only `create_sound`, `play`, `stop`, `set_params`, etc. **Submit-and-forget:** every `load_*` returns a refcounted handle synchronously; bytes / decode complete asynchronously. Playback / sprite creation works on a still-loading handle — the voice queues until ready, the sprite renders nothing until the image arrives. The HostAdapter never sees `LoadRequest` / `CompletedLoad` directly; those are host-runner-facing types on `Assets`
- **Loaders are extensible.** `Assets::register_loader<L: Loader>(loader)` adds a parser for new file extensions; `Assets::load::<T>(path) -> T` is the generic dispatch. Built-in shortcuts (`load_audio`, `load_image`, `load_ttf`, `load_binary`) are pre-registered loaders. Third parties register loaders for game-specific formats (SFF, SND, custom indexed archives) without engine changes. The host runner contract is just `path → StreamPayload`; format parsing lives framework-side
- Content loading uses **seekable streams** (`Box<dyn ReadSeek + 'static>`) for the host-runner → framework hop; `Send` bound gated by the `multi_thread_loaders` cargo feature (default-on for native; off for wasm/web)
- **Audio backend is a host-runner seam, not a HostAdapter concern.** `Audio` defines the HostAdapter-facing API surface (`create_sound`, `play`, `stop`, `set_params`, groups, `PlaybackHandle`); a pluggable `AudioBackend` trait owns mixing / playback / decode. The **host runner** picks the backend at startup based on the platform — the HostAdapter never imports a backend type and runs identically everywhere. Two reference backends ship: `CpuMixerBackend` (native + libretro; consumes `SoundPayload::Pcm`, drives `Audio::fill`) and `WebAudioBackend` (wasm; consumes `SoundPayload::Pcm` / `Encoded` / `Backend`, dispatches to Web Audio, `fill` is a no-op). `Audio::create_sound` accepts a `SoundPayload` enum so loaders (also host-runner-registered) can produce raw PCM, encoded bytes, or a backend-native handle — whichever the active backend understands. Picking a compatible loader/backend pair is the host runner's responsibility; the HostAdapter just calls `ctx.assets.load_audio(path)` and `ctx.audio.play(&sound, …)`
- Unified sprite item API: `SpriteSource` accepts an `Image`, `AtlasRegion`, or `PaletteVariant` handle; indexed/palette behavior stays at the resource level, not as a separate item kind
- Typed per-item mutations (`update_sprite`, `update_mesh`, `update_text`) — no generic `update_item`
- Per-item `z: i32` for stable draw order **within a layer** (ties break by insertion order). Full sort key is `(layer.priority, item.z, insertion_order)`
- **Cascading + idempotent destroy** for ID-based items / layers / groups; non-idempotent operations on stale IDs return `Err(StaleHandle)` (never panic). Asset handles never go stale — they live as long as anyone holds a clone
- Direct-call audio playback API (`audio.play(&sound, params)`, `audio.stop(handle)`, `audio.set_params`, …) — no event queue
- `Audio` is constructed by the host runner with the platform-appropriate `AudioBackend` (HostAdapter never sees the constructor). On software-mixer backends (`CpuMixerBackend`), the host runner pumps `Audio::fill` from its platform audio callback (cpal, libretro `audio_batch_cb`) outside `frame()`. On graph-based backends (`WebAudioBackend`) the platform handles output directly and `fill` is unused. `AudioConfig { sample_rate, channels }` is consumed by software-mixer backends at construction; graph backends ignore it
- **Singleton output `Viewport`** configured on `Renderer` at construction; not a runtime resource
- Resources can be created and used in the same `frame(ctx)` call — no deferred-creation rule, no resource-creation timing invariant
- **Save-state support is not part of the framework contract.** Games that need it implement it themselves over their own gameplay state; the framework provides no `SaveStateHostAdapter`, no `serialize_state`/`deserialize_state`, no restore protocol

---

## 1. Core Architecture: HostAdapter

### Primary Contract

```rust
pub trait HostAdapter {
    fn frame(&mut self, ctx: &mut FrameContext) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self, ctx: &mut FrameContext) -> anyhow::Result<()>;
    fn on_graphics_destroy(&mut self);
}
```

Each frame the host runner calls `host_adapter.frame(&mut ctx)` once. Inside `frame`, the HostAdapter:

- reads input via `ctx.input`
- requests assets via `ctx.assets.load_audio(path)` / `ctx.assets.load_image(path)` / `ctx.assets.load_ttf(path, size)` / `ctx.assets.load_binary(path)` (or `ctx.assets.load::<T>(path)` for any registered loader), which return refcounted handles immediately
- creates / updates / destroys retained renderer and audio runtime objects (sprites, meshes, text, layers, groups) via `ctx.renderer` / `ctx.audio`
- starts/stops audio via `ctx.audio.play(&sound, ...)` / `stop(handle)` / `set_params(handle, ...)`
- appends host effects to `ctx.host_effects`

After `frame` returns, the host runner submits the renderer for drawing, drains pending load requests from `ctx.assets`, and applies host effects produced this frame.

`on_graphics_reset` runs after the renderer has rebuilt GPU objects from CPU mirrors following a context reset. It gives the HostAdapter a chance to reassert any presentation state it owns outside the renderer's mirrors — most games leave it empty.

**Cross-platform what-you-get:**

- **Graphics reset safety**: Mobile and Web frequently lose the graphics context. The renderer rebuilds GPU objects from its CPU mirrors automatically; `on_graphics_reset(ctx)` exists for any extra reassertion the HostAdapter wants.
- **Host-owned services**: input sampling, audio output, and file loading are provided by the host runner. Your game code never calls platform APIs directly — no `#ifdef` for Android vs Web vs Libretro.
- **Same game code everywhere**: the HostAdapter sees only `ctx`. Libretro/standalone/mobile/web are host-runner concerns.

### FrameContext

```rust
pub struct FrameContext<'a> {
    pub frame:        u64,                   // monotonic frame counter
    pub dt:           std::time::Duration,   // elapsed time since previous frame
    pub input:        &'a SampledInputs,
    pub assets:       &'a mut Assets,
    pub renderer:     &'a mut Renderer,
    pub audio:        &'a mut Audio,
    pub host_effects: &'a mut Vec<HostEffect>,
}

pub struct SampledInputs {
    pub system:  SystemInputSnapshot,
    pub players: PlayerInputSet,
    pub pointer: PointerInputSnapshot,
    pub text:    TextInputSnapshot,
}

pub enum HostEffect {
    RequestQuit,
    RequestOutputSize { width: u32, height: u32 },
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
}
```

The host runner owns the outer loop, input sampling, filesystem, audio output, and graphics context. The HostAdapter owns game progression and emits effects/requests through `ctx`.

Resources can be created and used in the same `frame(ctx)` call. `ctx.assets.load_image(path)` returns an `Image` handle you may immediately pass to `ctx.renderer.create_sprite(...)` — the sprite renders nothing until the image's bytes arrive (typically a frame or two later); after that it draws normally. `ctx.assets.load_audio(path)` returns a `Sound` handle you may immediately pass to `ctx.audio.play(&sound, params)` — the voice is queued and starts producing audio as soon as the active audio backend has installed the loader's payload. There is no deferred-creation rule and no readiness gate.

The split is deliberate: **`Assets` owns I/O** (path → handle), **`Renderer` owns the runtime graph** (handle + init → drawable item), **`Audio` owns the mixer** (handle + params → playing voice). Adding a new asset kind only touches `Assets`; changing how sprites batch only touches `Renderer`.

### Loading: Submit-and-Forget

All asset loading goes through `ctx.assets`. Each call returns a refcounted handle synchronously. **Loads are deduplicated by `(path, asset type)`**: calling `ctx.assets.load_image("bg.png")` ten frames in a row returns ten clones of the same handle — only one `LoadRequest` is enqueued, only one fetch happens. This makes "load every frame" safe and lets `Loader::load`-spawned dependent loads share state across callers without bookkeeping. (For per-load parameters that change behavior, like `load_ttf(path, size)`, the dedup key includes those params.)

```rust
let punch: Sound       = ctx.assets.load_audio("punch.wav");
let bg:    Image       = ctx.assets.load_image("bg.png");
let hud:   Font        = ctx.assets.load_ttf("hud.ttf", 24);

// For game-specific archives (SFF, SND, custom indexed formats, …) — raw seekable bytes:
let sff: BinaryAsset   = ctx.assets.load_binary("char/kfm.sff");

// Generic dispatch: looks up the registered loader by file extension and asset type.
let snd: SndArchive    = ctx.assets.load::<SndArchive>("char/kfm.snd");
```

The four shortcuts (`load_audio`, `load_image`, `load_ttf`, `load_binary`) are pre-registered loaders for common formats. `load::<T>` is the open-ended path: a third-party crate calls `assets.register_loader(SffLoader)` once at startup and from then on every `assets.load::<SffSprite>("…sff")` runs that loader on the fetched bytes — no engine changes needed. `load_indexed_image` does not exist as a shortcut for the same reason as `load_audio` does: indexed pixel data has no universal file format. Game-specific archive parsers register a `Loader` (or fall back to `load_binary` and parse explicitly).

Each handle is a cheap `Clone`able `Arc`-wrapper. Internally each holds a state cell:

```rust
enum AssetState<T> {
    Loading,                   // request submitted, bytes / parse / install pending
    Ready(T),                  // payload available; ready to use
    Failed(anyhow::Error),     // load / parse / backend-install failed
}
```

The HostAdapter typically does not check the state — it just uses the handle:

- `ctx.audio.play(&punch, params)` on a `Loading` sound queues a voice that starts the moment the backend installs the payload. On a `Failed` sound it is a logged no-op.
- `ctx.renderer.create_sprite(SpriteSource::Image(bg.clone()), …)` on a `Loading` image creates the sprite immediately; the renderer skips drawing it until the bytes arrive, then draws normally.

For cases where readiness needs to be observed explicitly (binary archives that must be parsed, screen-flow gates, progress bars), every asset handle implements an `AssetHandle` trait:

```rust
pub trait AssetHandle: Clone + Send + Sync + 'static {
    fn is_ready(&self)   -> bool;
    fn is_loading(&self) -> bool;
    fn error(&self)      -> Option<&anyhow::Error>;
}
```

`BinaryAsset` additionally exposes `take() -> anyhow::Result<StreamPayload>` so a parser can consume the bytes once ready. (See *Resource Lifetime* below for how this composes with refcounting.)

#### Host runner ↔ framework: `LoadRequest` / `CompletedLoad`

Every `load_*` (and `load::<T>`) call enqueues a `LoadRequest` in `Assets`'s internal queue. The host runner drains and fulfills these requests from outside `frame(ctx)`. The host's job is uniform regardless of asset kind: take a path, return a seekable byte stream. Format parsing happens framework-side via the registered `Loader`.

```rust
pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

pub type LoadRequestId = u64;

pub struct LoadRequest {
    pub id:   LoadRequestId,
    pub path: String,
}

#[cfg(feature = "multi_thread_loaders")]
pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;
#[cfg(not(feature = "multi_thread_loaders"))]
pub type StreamPayload = Box<dyn ReadSeek + 'static>;

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<StreamPayload>,
}
```

Host-runner-facing methods on `Assets`:

```rust
impl Assets {
    pub fn drain_load_requests(&mut self) -> Vec<LoadRequest>;
    pub fn deliver_load(&mut self, completed: CompletedLoad);
}
```

Each frame the host runner: drains requests after `frame(ctx)`, ships them through whatever I/O it owns (filesystem, HTTP, libretro VFS, asset bundle, …), and feeds completions back via `assets.deliver_load` before the next `frame(ctx)`. `deliver_load` runs the registered `Loader` on the bytes inline (single-threaded; loaders are expected to be cheap parsers, not background workers); the loader produces an asset handle, and the framework binds it to the original `Loading` cell — flipping it to `Ready(...)` (or `Failed(...)` if the loader errored or no loader matches the extension). Any voices / sprites already attached to the handle pick up immediately. Image data lands in the renderer (uploads happen on the next frame) and the audio backend installs PCM / encoded blobs / native handles (queued voices unblock); the HostAdapter doesn't observe any of that.

**Where decoding lives.** Audio decoding happens in whichever piece of the pipeline is best positioned for the platform: a `WavLoader` may decode bytes to PCM and return `SoundPayload::Pcm` (native default), or it may return `SoundPayload::Encoded { bytes, mime }` and let `WebAudioBackend` decode via `AudioContext.decodeAudioData` (wasm). Image decoding stays where it is today — bytes flow into the renderer's GPU upload path, which decodes on upload. The framework still has no global `AudioFormat` enum and no decoder set; what's available is whatever loaders the host registered, plus whatever the active backend can install.

**Streamed payloads** carry a `Read + Seek` stream so indexed archives (SFF, packed atlases) can extract individual entries without buffering the whole file in helper memory. A host runner that has only a buffer can wrap one in `std::io::Cursor<Vec<u8>>`. Hosts whose backing store is naturally non-seekable (e.g. a forward HTTP body) materialize to a buffer first.

**Web fallback for streaming.** A v1 web host runner is free to satisfy the seekable contract by buffering the whole fetched file into a `Cursor<Vec<u8>>`. That works correctly for any archive size that fits in memory but is not memory-optimal for very large SFFs. A range-backed `ReadSeek` (HTTP `Range` requests, IndexedDB-cached chunks, etc.) can be added later without changing the HostAdapter contract — only the host runner's byte-fetch implementation changes.

**Send bound (cargo feature `multi_thread_loaders`).** On native targets the feature is enabled by default and `StreamPayload` is `Send + 'static`, so a worker thread can hand the stream into `Assets::deliver_load`. Web/wasm builds disable the feature; the host's byte-fetch path may then yield non-Send streams (e.g. a wrapper around a JS-backed reader). The framework itself is single-threaded either way.

#### Low-level escape hatches

For embedded assets, custom decoders, or in-memory generation, the consumer subsystems (`Renderer`, `Audio`) expose synchronous `create_*` constructors that take an already-prepared payload and return a `Ready` handle:

```rust
let img:  Image         = ctx.renderer.create_image(ImageData::Rgba8 { … })?;     // already ready
let idx:  IndexedImage  = ctx.renderer.create_indexed_image(indices, w, h)?;
let snd:  Sound         = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;
let font: Font          = ctx.renderer.create_ttf_font(TtfFontDesc { reader, size })?;
```

These cover three of the four `Assets::load_*` shortcuts (`load_audio` ↔ `create_sound`, `load_image` ↔ `create_image`, `load_ttf` ↔ `create_ttf_font`). `load_binary` has no `create_*` counterpart by design — its purpose is to ferry raw bytes in from outside the framework; if the bytes are already in memory, wrap them in a `Cursor<Vec<u8>>` and use them directly. These are the right primitives for tests, baked-in default assets, or `Loader` implementations that finish parsing inside `Loader::load` and return a `Ready` handle.

`create_sound` accepts the full `SoundPayload` (raw PCM, encoded bytes, or a backend-native handle) — see *Audio Contract* below for the variants and which payloads each backend accepts.

### HostAdapter Creation

```rust
pub trait HostAdapterFactory {
    type HostAdapter: HostAdapter;
    fn create(config: HostAdapterConfig) -> anyhow::Result<Self::HostAdapter>;
}

pub struct HostAdapterConfig {
    // Reserved for future host runner→HostAdapter configuration.
}
```

Host runners use `register_libretro_host_adapter::<MyHostAdapterFactory>()` or equivalent for standalone.

### Graphics Reset Rules

After the host runner receives a context reset:

1. Renderer rebuilds GPU objects from CPU mirrors internally.
2. `host_adapter.on_graphics_reset(&mut ctx)` — gives the HostAdapter a chance to reassert presentation if it kept any state that depends on the GL context outside the renderer's mirrors. Most games leave this empty.
3. Normal `frame(ctx)` resumes.

Game state is not affected by graphics reset — the framework does not touch HostAdapter state. CPU-side resource mirrors are owned by the renderer, so retained asset handles (`Image`, `Atlas`, `Font`, …) and ID-based items (`ItemId`, `LayerId`, …) stay valid across the reset.

### Frame Pacing

The framework does **not** own pacing.

- Standalone host runners can run any pacing strategy (vsync, fixed-timestep accumulator, free-run) and call `frame(ctx)` accordingly.
- Libretro normally calls one `frame(ctx)` per `retro_run()`.
- `ctx.dt` is whatever the host runner reports as elapsed time since the previous `frame` call.

Game logic that wants a fixed-rate simulation can run its own accumulator inside `frame(ctx)` — that's a HostAdapter concern, not a framework one.

### Threading

The framework is single-threaded: `Renderer` and `Audio` are not `Send`/`Sync`-safe across threads, and the HostAdapter is invoked sequentially inside `frame`. Host runner services (e.g. async file loading, the platform audio callback that pumps `Audio::fill`) may run on other threads, but they communicate with the HostAdapter only through `ctx` fields — never by calling into framework state from another thread.

### Host Runner Services (Seams)

```rust
// Input sampling: the host runner implements the `InputSource` trait (see §6)
// and feeds the result to each frame as `ctx.input: &SampledInputs`.

// Audio backend: the host runner picks the platform-appropriate AudioBackend
// at startup and constructs Audio with it, e.g.
//   let audio = Audio::new(Box::new(CpuMixerBackend::new(config)))?;     // native / libretro
//   let audio = Audio::new(Box::new(WebAudioBackend::new(audio_ctx))?);  // wasm
// The HostAdapter sees only `ctx.audio` with the same API regardless.

// Audio output (CpuMixerBackend only): the platform's audio callback
// (cpal on desktop, libretro `audio_batch_cb`) calls `Audio::fill(&mut [i16])`
// to drain interleaved PCM. WebAudioBackend's fill is a no-op; output is
// driven by the browser's audio graph.

// Loaders: the host runner registers parsers for file extensions at startup,
// e.g. assets.register_loader(WavLoader); assets.register_loader(PngLoader);
// (the framework ships defaults; third parties can add more).

// File loading is wired by the host runner pulling `LoadRequest`s from
// `Assets` and pushing back `CompletedLoad`s with raw bytes:
//   let reqs = assets.drain_load_requests();
//   /* fulfill (filesystem, fetch, libretro VFS, …) — fetch bytes only */
//   for completed in completions { assets.deliver_load(completed); }
// `deliver_load` runs the registered loader inline.
```

Host runners implement input sampling, choose and construct an `AudioBackend`, register the loaders compatible with that backend (and any platform-specific loaders), route the platform's audio callback into `Audio::fill` when applicable, and bridge file I/O via `Assets::drain_load_requests` / `Assets::deliver_load`. The HostAdapter communicates with the host runner only through `ctx` fields and the asset handles returned by `ctx.assets.load_*` / `ctx.assets.load::<T>` calls — it never touches `LoadRequest`, `CompletedLoad`, `Loader`, or any `AudioBackend` type directly. There is no separate `Filesystem` trait in the public framework API.

### Resource Lifetime

The framework **does not** model screen scopes, asset bundles, or "rooms." Lifetime management is split by resource kind:

- **Asset handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`) are refcounted. `Clone` is cheap; the framework keeps the underlying asset alive until the last clone is dropped *and* nothing inside the framework still references it (active sprite, pending atlas membership, in-flight playback). There is no `destroy_image`, no `destroy_sound`. The asset frees itself when no one needs it.
- **Items, layers, and groups** (`ItemId`, `LayerId`, `AudioGroupId`) are ID-based with explicit `destroy_*` and cascading + idempotent semantics. They model retained per-frame state (a sprite slot in a layer, a voice grouping for batch-stop) rather than reusable assets.
- **`PlaybackHandle`** is an event-scope handle for an active voice, not a resource — `stop` / `set_params` on a finished or unknown handle are no-ops.

**Rules:**

1. **Asset handles are immortal while in use.** As long as some `Image`/`Sound`/etc. clone is alive (in HostAdapter state, in a sprite, in an atlas, in a playing voice), the framework keeps the bytes / GPU object live. Drop the last clone and the asset is freed at the end of the frame.
2. **Items / layers / groups have explicit `create_*` + `destroy_*`** with cascading + idempotent destruction:
    - `renderer.destroy_layer(layer)` destroys all items in that layer. The asset clones those items held are dropped — assets free themselves naturally if nothing else references them.
    - `audio.destroy_group(group)` stops all active voices in the group and invalidates the group ID; the `Sound` clones the voices held are dropped.
    - `renderer.destroy_item(item)` removes a single item and drops its asset clones.
3. **Idempotent destroy.** Destroying an already-destroyed or unknown ID returns `Ok(())`. The M.U.G.E.N helper can tear down a screen by destroying its parent layer without first checking whether each child is still alive. `audio.stop(handle)` on a finished/unknown `PlaybackHandle` is also a no-op.
4. **Stale IDs never panic.** Any non-idempotent operation on a destroyed/unknown ID returns `Err(StaleHandle)`:
    ```rust
    renderer.destroy_layer(menu_layer)?;          // wipes children
    renderer.destroy_layer(menu_layer)?;          // Ok — idempotent
    renderer.update_sprite(stale_sprite_id, m)?;  // Err(StaleHandle)
    ```
5. **Asset handles never go stale.** A `Sound` clone is always usable: `play()` on it succeeds whether it is `Loading`, `Ready`, or `Failed` (with the queued / playing / no-op semantics described in *Audio Contract*). There is no `StaleHandle` variant for asset kinds.
6. **Sharing assets across screens is free.** Two layers can hold sprites whose `SpriteSource` clones the same `Image`. The image stays alive as long as either layer's items reference it. Tearing down one layer drops only that layer's clones; the image survives if the other layer still holds it.

This keeps the framework minimal while letting the M.U.G.E.N layer build whatever screen / scope policy it wants on top — without manual reference-counting bookkeeping for shared assets.

### Screen Lifecycle (Game Layer Only — Not in Core)

The core framework does **not** include a `Screen` trait.

**Reason:** Most games manage their own screen/state stack inside their `HostAdapter` implementation. Adding a formal `Screen` abstraction makes the framework more complex without adding enough value for everyone.

**Simpler model (recommended):**
- Your `HostAdapter` implementation owns a state machine (current screen/state).
- Inside `frame(ctx)`, you delegate to the current state — both for advancing simulation and for updating the renderer.

If a game wants a reusable screen stack, it can implement one **on top** of the core `HostAdapter` (as a separate crate or module). The cascading-destroy rule above makes per-screen layers a clean teardown unit.

### Audio Contract

Audio uses a retained, direct-call model with refcounted `Sound` handles. The HostAdapter loads sounds via `ctx.assets.load_audio(path)` (or builds them from an in-memory `SoundPayload` via `ctx.audio.create_sound(payload)`), plays them, and optionally stops them — all by calling methods on `ctx.audio` inside `frame`. The HostAdapter sees a single uniform API regardless of platform; the actual mixing / playback / decode is owned by an `AudioBackend` chosen by the host runner at startup.

**Audio backend is host-runner-side.** `Audio` is constructed off-frame as `Audio::new(Box::new(SomeBackend::new(...)))`. The HostAdapter never imports a concrete backend, never reads `AudioConfig`, and never branches on the platform. Two reference backends ship:

- **`CpuMixerBackend`** — software mixer in framework Rust code. Accepts `SoundPayload::Pcm` only. Drives `Audio::fill` from the host runner's platform audio callback (cpal on standalone, `audio_batch_cb` on libretro). Default for native / libretro / mobile.
- **`WebAudioBackend`** — bridge to the browser's Web Audio graph. Accepts `SoundPayload::Pcm` (uploaded to an `AudioBuffer`), `SoundPayload::Encoded` (decoded via `AudioContext.decodeAudioData`), or `SoundPayload::Backend(...)` (an already-constructed `AudioBuffer` ref). `Audio::fill` is a no-op — the browser owns output. Default for wasm.

A third party can write an `AudioBackend` for a target the framework hasn't seen yet (FMOD, Wwise, AAudio direct, …) and the HostAdapter doesn't change.

**`AudioConfig` is host-runner-facing:**

```rust
pub struct AudioConfig {
    pub sample_rate: u32,   // PCM output rate, e.g. 48_000
    pub channels:    u16,   // 2 = stereo
}
```

`AudioConfig` describes the software-mixer output format. `CpuMixerBackend::new(config)` consumes it; graph-based backends like `WebAudioBackend` ignore it (the browser controls output rate). The framework does not assume a tick rate; on `CpuMixerBackend` the platform's audio callback determines how often `Audio::fill` is called and how many samples are produced per call.

**`SoundPayload` and the loader/backend axis.** `Audio::create_sound` takes a `SoundPayload`:

```rust
pub enum SoundPayload {
    /// Pre-decoded interleaved PCM. Accepted by every backend.
    Pcm(DecodedPcm),
    /// Encoded bytes; the active backend decodes on install.
    /// `mime` is a hint (e.g. "audio/wav", "audio/ogg") — backends may sniff bytes.
    Encoded { bytes: Vec<u8>, mime: &'static str },
    /// Backend-native handle (e.g. a Web Audio `AudioBuffer` ref).
    /// The concrete type is defined by the active backend.
    Backend(Box<dyn BackendSound>),
}
```

`SoundPayload::Pcm` is the universal variant — every backend installs it. The other variants exist so a host-runner-registered loader can skip a redundant decode when the active backend can do better natively (e.g. on wasm, hand encoded bytes straight to the browser instead of decoding to PCM in Rust). HostAdapter code that uses the in-memory escape hatch (test fixtures, baked-in SFX) typically passes `SoundPayload::Pcm`; the other variants are mostly produced inside `Loader::load`. If a loader produces a payload the active backend cannot install, `create_sound` returns `Err` — the framework reports it as `Failed(LoadFailed)` on the `Sound` handle.

```rust
pub struct PlayParams {
    pub volume:  f32,                  // 0.0..=1.0
    pub pan:     f32,                  // -1.0..=1.0
    pub pitch:   f32,                  // 1.0 = normal; affects speed
    pub looping: bool,
    pub group:   Option<AudioGroupId>, // for batch stop
}

impl Default for PlayParams { /* volume = 1.0, pan = 0.0, pitch = 1.0, looping = false, group = None */ }
```

Audio handles and APIs:

```rust
// Load (high-level) — async under the hood, returns immediately.
let punch: Sound = ctx.assets.load_audio("punch.wav");

// Or build from an in-memory payload (low-level escape hatch on Audio).
let beep: Sound = ctx.audio.create_sound(SoundPayload::Pcm(decoded_pcm))?;

// Voice grouping for batch-stop is still ID-based.
let p1_voice: AudioGroupId = ctx.audio.create_group()?;

// Play. Works on any handle state — see "Play-on-loading" below.
let handle: PlaybackHandle = ctx.audio.play(&punch, PlayParams {
    volume: 1.0, group: Some(p1_voice), ..Default::default()
});

// Adjust / stop a single voice.
ctx.audio.set_params(handle, new_params);
ctx.audio.stop(handle);

// Batch-stop every active voice in a group.
ctx.audio.stop_group(p1_voice);

// Group destroy: stops members and invalidates the group ID.
ctx.audio.destroy_group(p1_voice)?;   // idempotent
```

There is **no `destroy_sound`**. The `Sound` handle frees itself when (a) no clones remain in HostAdapter state, (b) no active voices are playing it, and (c) no pending-play queue references it.

#### Play-on-loading semantics

`audio.play(&sound, params)` always succeeds and returns a `PlaybackHandle`. The voice's behavior depends on the sound's state at the moment of the call:

| State at `play()`        | Voice behavior                                                                  |
|--------------------------|---------------------------------------------------------------------------------|
| `Ready`                  | Voice starts producing audio on the next mix block (or the next browser graph tick on `WebAudioBackend`). |
| `Loading`                | Voice is queued. As soon as the matching `CompletedLoad` is delivered, the loader runs, and the backend installs the resulting payload, the voice starts. The handle is valid throughout. |
| `Failed(err)`            | Voice is a no-op (silent, finishes immediately). Diagnostic available via `Sound::error()`. |

`stop` / `set_params` are accepted at any state. A `stop()` on a queued voice cancels it before it ever produces audio.

`PlaybackHandle`s are allocated by the framework on every `play()`. Once a voice has finished (naturally, via `stop`, or because the sound failed to load), `stop` / `set_params` on its handle are no-ops returning `Ok(())`.

#### Mixing flow

```text
HostAdapter (inside frame)    → ctx.assets.load_audio / ctx.audio.create_sound / play / stop / set_params / …
Host runner (between frames)  → assets.deliver_load(completed)   (loader runs; backend installs payload; queued voices unblock)
Host runner (audio callback)  → audio.fill(&mut [i16])           (CpuMixerBackend only; WebAudioBackend's fill is a no-op)
```

`Audio::fill` delegates to the active backend. Software-mixer backends (`CpuMixerBackend`) produce interleaved PCM into the buffer; graph-based backends (`WebAudioBackend`) leave it empty since the browser handles output through its own audio graph. Mixing is independent of frame pacing — frame jitter or skipped frames don't cause audio glitches.

**Streamed BGM is deferred** to a future version. v1 plays sounds fully held in memory (PCM, encoded blob, or backend handle, depending on what the loader produced).

### Error Handling

`anyhow::Error` everywhere for rich error context and easy `?` propagation. The framework defines a few well-known concrete errors (using `thiserror`) that callers can downcast and pattern-match on without parsing strings:

- `StaleHandle { kind: HandleKind, id: u64 }` — using a destroyed/unknown ID in a non-idempotent operation. Only ID-based handles can stale: `Layer`, `Item`, `AudioGroup`, `Playback`. Asset handles (`Sound`, `Image`, …) cannot stale by construction.
- `LoadFailed { id: LoadRequestId, source: anyhow::Error }` — host runner could not fulfill a load, no loader was registered for the path's extension, the loader errored, or the active audio backend rejected the produced `SoundPayload`. Surfaces as `Failed(LoadFailed)` on the asset handle's state cell, queryable via `<Handle>::error()`.

All other errors propagate as `anyhow::Error`.

### Libretro Integration (Hidden from Game Code)

The primary public API for libretro targets is a single registration call:

```rust
my_game::register_libretro_host_adapter::<MyHostAdapterFactory>();
```

The libretro host runner:
- Converts libretro input into `SampledInputs`
- Constructs `Audio::new(Box::new(CpuMixerBackend::new(config)))` and registers default loaders (WAV/OGG via vendored Rust decoders, PNG/TTF passthrough)
- Drives the load bridge: drains `LoadRequest`s from `Assets`, fulfills them via libretro VFS, and feeds bytes back through `Assets::deliver_load` (which runs the registered `Loader` inline)
- Pumps `Audio::fill` from libretro's audio callback
- Handles framebuffer binding, GL state cleanup, and present logic
- Hides every libretro symbol from game code

**Result:** Your game works with `FrameContext`, asset handles, retained renderer primitives, and direct-call audio — nothing else.

---

## 2. Framework Priorities

In order:

1. **Retained mode** — so existing games port with minimal changes.
2. **Explicit `Image` + `IndexedImage` + `PaletteVariant` + `Atlas` + `Sound`** — full control, no hidden magic, easy to debug.
3. **CPU indexed → RGBA** — reliable performance on old tiled GPUs (no shader texture lookups).
4. **Singleton output `Viewport`** — set on `Renderer` at construction. Per-`Layer` `Transform2D` handles all in-game compositing. Game-specific coordinate systems live in a helper layer.
5. **Deterministic ordering** — `(layer.priority, item.z, insertion_order)` triples define draw order. No implicit reordering.
6. **Single-threaded + libretro friendly** — no thread surprises.
7. **Clean extension points** — Game-specific features (parallax DSLs, tiled backgrounds, mesh skew, dynamic palettes, .snd archives) are easy to add on top without polluting the core. New file formats plug in via `Assets::register_loader<L>`; new audio targets plug in via custom `AudioBackend` impls — both are host-runner-facing seams that leave the HostAdapter untouched.

---

## 3. Practical Examples

> The renderer does **not** handle input, mouse, keyboard, or gamepad. That belongs in your game code or a separate `InputContext`. All examples below assume you have your own input system.
>
> **Asset operations return refcounted handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`); items / layers / groups return / accept IDs (`ItemId`, `LayerId`, `AudioGroupId`). Either way the framework owns all state internally — handles and IDs are opaque.

### 3.1 Loading and Creating Images

#### High-level load (preferred)

```rust
let bg: Image = ctx.assets.load_image("bg.png");
```

Returns a refcounted handle immediately. The host runner fulfills the underlying load asynchronously; sprites built from the handle render nothing until the bytes arrive, then draw normally. Drop the handle and the asset frees itself once nothing else holds it.

Indexed images (palette-indexed pixel data) have no universal file format, so they go through the low-level `renderer.create_indexed_image` path below — typically fed by a helper that has parsed bytes obtained from `ctx.assets.load_binary`.

#### Low-level create (in-memory bytes)

```rust
let pixels: Vec<u8> = your_helper.decode_rgba("hero.png", &existing_bytes);
let image: Image = ctx.renderer.create_image(ImageData::Rgba8 {
    width:  64,
    height: 64,
    pixels,
})?;
```

`ImageData` is an enum so each format carries its size and bytes together — width/height can't drift from the buffer.

```rust
pub enum ImageData {
    Rgba8 { width: u32, height: u32, pixels: Vec<u8> },
    A8    { width: u32, height: u32, pixels: Vec<u8> },
    // future: more variants
}
```

`create_image` returns a `Ready` handle directly (the data is already decoded). Same shape applies to `create_indexed_image(indices, w, h) -> IndexedImage`, used by helper crates that parse game-specific formats (SFF, sprite sheets) themselves.

#### Indexed images and palette variants

Indexed pixel data is **not drawable on its own** — it's just indices into a palette that doesn't exist yet. To draw it, you pair it with a palette → `PaletteVariant`. (Assume `hero: IndexedImage` was produced by a helper from `create_indexed_image`.)

```rust
let team_red: PaletteVariant = ctx.renderer.get_or_create_palette_variant(
    &hero,
    red_palette,
    MaskPolicy::Index0Transparent,
)?;

let team_blue: PaletteVariant = ctx.renderer.get_or_create_palette_variant(
    &hero,
    blue_palette,
    MaskPolicy::Index0Transparent,
)?;
```

`get_or_create_palette_variant` is **deduped by `(source, palette, mask_policy)`** — calling it twice with the same inputs returns clones of the same handle (and shares the same converted RGBA texture on the GPU). The `IndexedImage` source stays alive as long as any derived `PaletteVariant` does.

To re-tint a variant later (only that variant; other variants sharing the source are untouched):

```rust
ctx.renderer.update_palette_variant(&team_red, new_red_palette)?;
```

**Why this shape?** The CPU index→RGBA conversion is non-trivial; it's chosen specifically to avoid shader texture lookups on tiled mobile GPUs. Caching the result per `(source, palette)` pair lets many sprites share one converted texture, and lets you re-tint one team without touching the other.

### 3.2 Updating Items — Typed Mutations

Each item kind has its own typed mutation struct and `update_*` method. Sprites are one item kind regardless of whether their source is RGBA, atlas-backed, or palette-backed; the source kind is carried by `SpriteSource`. Batching/optimization happens **internally** in the renderer.

```rust
// Sprite
let mut m = SpriteMutation::new(item_id);
m.set_position(100.0, 200.0);
m.set_scale(1.5);
m.set_color_mod(Color::rgba(255, 200, 200, 255));
m.set_z(10);                                // within-layer ordering
renderer.update_sprite(item_id, m)?;

// Sprite source swap (e.g. switch to a different palette variant)
let mut m = SpriteMutation::new(item_id);
m.set_source(SpriteSource::PaletteVariant(team_blue.clone()));
renderer.update_sprite(item_id, m)?;

// Mesh
let mut m = MeshMutation::new(item_id);
m.set_vertices(new_vertices);
renderer.update_mesh(item_id, m)?;

// Text
let mut m = TextMutation::new(item_id);
m.set_text("New text");
m.set_font_size(28);
m.set_color(Color::RED);
renderer.update_text(item_id, m)?;

// Layer transform (camera, parallax, etc.)
renderer.set_layer_transform(layer_id, transform)?;
```

**Key points:**
- Each item type has its own `update_*` method + mutation struct.
- Palette-backed sprites share the same transform/blend/clip logic as RGBA sprites.
- Palette operations stay on `PaletteVariant` handles; sprite items just point at a drawable source.
- The renderer can batch/optimize internally if desired.
- Game code stays simple and readable.

### 3.3 Atlases

```rust
let atlas: Atlas = renderer.create_atlas(AtlasConfig {
    size:   (1024, 1024),
    format: AtlasFormat::Rgba8,
})?;

renderer.add_image_to_atlas(&atlas, &bg_image,   Padding::one())?;
renderer.add_image_to_atlas(&atlas, &char_image, Padding::one())?;
renderer.upload_atlas(&atlas)?;

let bg_region: AtlasRegion = renderer.atlas_region(&atlas, &bg_image)?;

let bg_sprite = renderer.create_sprite(
    SpriteSource::AtlasRegion(bg_region),
    SpriteInit { layer: world_layer, ..Default::default() },
)?;
```

Both `Atlas` and `AtlasRegion` are refcounted handles. An `AtlasRegion` keeps a clone of its parent `Atlas`, so destroying the last `Atlas` clone while regions are still in use is impossible — the atlas survives until every region clone (and every sprite using one) is dropped.

### 3.4 Creating Sprites

`create_sprite` takes a `SpriteSource` plus a `SpriteInit` for per-item state. `SpriteMutation` can update the source and the same per-item state, so creation and update use one vocabulary.

**Decision:** `Sprite` and `IndexedSprite` are intentionally unified. Indexed data becomes drawable only after it is converted to a `PaletteVariant`; from that point onward it has the same item behavior as any other sprite source. Keeping one sprite item avoids duplicate transform, blend, clip, z-order, and lifecycle APIs while still letting the renderer branch internally by source kind for batching or texture binding.

```rust
pub enum SpriteSource {
    Image(Image),
    AtlasRegion(AtlasRegion),
    PaletteVariant(PaletteVariant),
}

pub struct SpriteInit {
    pub layer:     LayerId,
    pub z:         i32,                 // within-layer order; default 0
    pub position:  (f32, f32),
    pub scale:     f32,
    pub rotation:  f32,
    pub color_mod: Color,
    pub blend:     BlendMode,
    pub clip:      Option<ItemClip>,
    // ... mirrors SpriteMutation
}

let item = renderer.create_sprite(
    SpriteSource::PaletteVariant(team_red.clone()),
    SpriteInit {
        layer:    world_layer,
        z:        0,
        position: (200.0, 300.0),
        ..Default::default()
    },
)?;
```

`SpriteSource` owns a clone of the asset handle. The sprite keeps the source alive as long as the sprite exists; destroying the sprite (or its layer) drops the clone, which may free the asset if nothing else references it. Drawing a sprite whose source is still `Loading` produces nothing for that frame; once the bytes arrive the sprite draws normally with no further action by the HostAdapter.

### 3.5 Viewport & Coordinate Handling

**The renderer owns one singleton output `Viewport` configured at construction time. Coordinate math is NOT part of the renderer.**

| Component              | Responsibility |
|------------------------|----------------|
| **Renderer**           | One singleton `Viewport` + `Layer`s + `Transform2D` + items (sprites, meshes, text) |
| **Game Helper Layer**  | All coordinate conversion (authored spaces, camera, parallax, width-based scaling, etc.) |

This is the same model Godot's `RenderingServer` follows. It keeps the renderer fully generic.

The viewport is fixed at renderer construction (host-side) — the HostAdapter never resizes or recreates it. To request a different output size, emit `HostEffect::RequestOutputSize`; the host runner reconstructs `Renderer` if it needs to.

```rust
// Host-side construction (the host runner does this; HostAdapter never sees it):
//
//     let renderer = Renderer::new(RendererConfig {
//         viewport: ViewportConfig {
//             size:       (1280, 720),
//             projection: Projection::PixelPerfect, // or Letterbox, etc.
//         },
//         // ... backend-specific fields ...
//     })?;

// HostAdapter side: layers + transforms only.
let world_to_screen = game_helper.compute_world_transform(camera);
let hud_to_screen   = Transform2D::identity();

renderer.set_layer_transform(world_layer, world_to_screen)?;
renderer.set_layer_transform(hud_layer,   hud_to_screen)?;
```

### 3.6 Blending Modes

The renderer provides generic blend factor primitives. Game-specific blend syntax (e.g. M.U.G.E.N's `AS128D128`) is mapped in the helper layer (see Appendix A).

```rust
// Standard modes
BlendMode::None
BlendMode::Alpha          // standard alpha blend
BlendMode::Add            // additive
BlendMode::Subtract       // subtractive
BlendMode::Add1           // additive with full alpha (legacy)
BlendMode::AddAlpha       // additive with premultiplied RGB (correct AddAlpha)
BlendMode::Multiply       // multiply

// Custom source/destination weights
BlendMode::AlphaSrcDst { src: 128, dst: 128 }
BlendMode::AddSrcDst   { src: 200, dst:  55 }
```

Usage:

```rust
let mut m = SpriteMutation::new(item_id);
m.set_blend(BlendMode::AddAlpha);
renderer.update_sprite(item_id, m)?;

let mut m = SpriteMutation::new(item_id);
m.set_blend(BlendMode::AlphaSrcDst { src: 128, dst: 128 });
renderer.update_sprite(item_id, m)?;
```

All modes are implemented correctly for both GLES2 and modern GL backends, including the critical `AddAlpha` premultiplication rule (source RGB must be multiplied by final alpha).

### 3.7 Clipping

Per-item clip lives on the item's mutation; per-layer clip is its own setter (one is a property of an item, the other of a layer):

```rust
// Per-item
let mut m = SpriteMutation::new(item_id);
m.set_clip(Some(ItemClip {
    rect:  Rect::new(0, 0, 120, 12),
    space: ClipSpace::Layer, // or ClipSpace::Screen, ClipSpace::World
}));
renderer.update_sprite(item_id, m)?;

// Per-layer
renderer.set_layer_clip(hud_layer, ClipRect {
    x: 50, y: 30, w: 540, h: 420,
    space: ClipSpace::Screen,
})?;
```

### 3.8 Layers, Z-order, Camera & Parallax

The framework has two ordering levels:

- **Layer priority** (`LayerConfig { priority }`) — coarse grouping. Higher priority draws later (on top).
- **Item z** (`SpriteInit { z }`, `MeshInit { z }`, `TextInit { z }`) — fine-grained order **within** a layer. Higher z draws later. Ties break by insertion order.

The full sort key is `(layer.priority, item.z, insertion_order)`. All three are explicit and stable — there is no implicit reordering by the renderer.

```rust
let world_layer = renderer.create_layer(LayerConfig { priority: 0 })?;
let hud_layer   = renderer.create_layer(LayerConfig { priority: 100 })?;

// Camera applies only to world
renderer.set_layer_transform(world_layer, camera_transform)?;
renderer.set_layer_transform(hud_layer,   Transform2D::identity())?;

// Within world: characters at z=0, sparks/explods at z=100
let char_item  = renderer.create_sprite(
    SpriteSource::PaletteVariant(char_variant.clone()),
    SpriteInit { layer: world_layer, z: 0, ..Default::default() },
)?;
let spark_item = renderer.create_sprite(
    SpriteSource::Image(spark_image.clone()),
    SpriteInit { layer: world_layer, z: 100, ..Default::default() },
)?;

// HUD elements (fixed on screen, drawn above world by layer priority)
let score_text = renderer.create_text(TextInit {
    string:  "Score: 999".to_string(),
    font:    font.clone(),
    options: TextOptions::default(),
    layer:   hud_layer,
    z:       0,
    ..Default::default()
})?;
```

**Key points (matching Godot's `RenderingServer`):**
- `set_layer_transform(layer, transform)` only affects that specific layer.
- HUD layers never receive the camera transform.
- Any number of layers with arbitrary priorities.
- Within-layer ordering is fully deterministic via per-item `z` (no surprises, no implicit sorting).
- Game-specific parallax DSLs are implemented on top using per-element transforms or meshes — not renderer primitives. See Appendix A for a M.U.G.E.N example.

### 3.9 Skewed / Transformed Content (Mesh)

For skew, perspective, or any non-affine deformation, use a mesh:

```rust
let vertices = vec![
    Vertex { pos: [-100.0, -50.0], uv: [0.0, 0.0], color: Color::WHITE },
    Vertex { pos: [ 100.0, -50.0], uv: [1.0, 0.0], color: Color::WHITE },
    Vertex { pos: [ 120.0,  50.0], uv: [1.0, 1.0], color: Color::WHITE },
    Vertex { pos: [ -80.0,  50.0], uv: [0.0, 1.0], color: Color::WHITE },
];
let indices = vec![0, 1, 2, 2, 3, 0];

let skewed_bg = renderer.create_mesh(MeshInit {
    vertices,
    indices,
    texture: Some(MeshTexture::Image(bg_image.clone())),
    layer:   world_layer,
    z:       -10,                   // behind characters
})?;
```

Meshes give you full control for skew, perspective, etc.

### 3.10 Text (TTF + Bitmap Fonts)

#### TTF — high-level load

```rust
let hud: Font = ctx.assets.load_ttf("hud.ttf", 24);
```

`load_ttf(path, size)` returns a refcounted `Font` handle immediately. Text items built from it render nothing while the bytes are still in flight; they pop into view once the file lands.

#### TTF — low-level create (in-memory bytes)

```rust
// `ttf_reader` is a `Box<dyn ReadSeek + ...>` you already have in hand
let font: Font = ctx.renderer.create_ttf_font(TtfFontDesc {
    reader: ttf_reader,
    size:   24,
})?;
```

#### Bitmap fonts (built up front with a descriptor)

Bitmap fonts use the same Image/Atlas system as everything else. Build a `BitmapFontDesc` value (height, ascent, glyphs), then pass it to `create_bitmap_font` to get a `Font` handle. Mutations afterward go through `update_bitmap_font` like every other item kind.

```rust
let mut desc = BitmapFontDesc::new(BitmapFontMetrics {
    height: 24.0,
    ascent: 20.0,
});

let region_a = renderer.atlas_region(&my_atlas, &image_a)?;
desc.add_glyph('A', GlyphInfo {
    atlas_region: Some(region_a),
    advance:      13.0,
    align:        0.0,
});

let region_b = renderer.atlas_region(&my_atlas, &image_b)?;
desc.add_glyph('B', GlyphInfo {
    atlas_region: Some(region_b),
    advance:      14.0,
    align:        0.0,
});

desc.add_glyph(' ', GlyphInfo { advance: 6.0, ..Default::default() });

let font: Font = renderer.create_bitmap_font(desc)?;

// Add more glyphs later via mutation
let mut m = BitmapFontMutation::new(&font);
m.add_glyph('C', GlyphInfo { /* ... */ });
renderer.update_bitmap_font(&font, m)?;
```

#### Drawing text

```rust
let text_item = renderer.create_text(TextInit {
    string:  "Score: 999".to_string(),
    font:    hud.clone(),
    options: TextOptions { align: Align::Left, ..Default::default() },
    layer:   hud_layer,
    z:       0,
    ..Default::default()
})?;

// Cheap update — reuses the glyph cache
let mut m = TextMutation::new(text_item);
m.set_text("K.O.");
renderer.update_text(text_item, m)?;
```

For TTF, glyphs are rasterized once and packed into a texture atlas. For bitmap fonts, glyphs reference existing `AtlasRegion` clones (or full `Image` clones). Most text draws in a single batch.

### 3.11 Audio (Sounds, Groups, Playback)

Loading and playing a sound is two lines.

```rust
// At boot (or anywhere): submit-and-forget. Returns immediately.
self.punch = ctx.assets.load_audio("punch.wav");

// Optional: group instances so they can be stopped in bulk.
if self.p1_voice.is_none() {
    self.p1_voice = Some(ctx.audio.create_group()?);
}
```

```rust
// Anywhere later (same frame or any later frame): play it.
let handle: PlaybackHandle = ctx.audio.play(&self.punch, PlayParams {
    volume: 1.0,
    pan:    -0.2,
    group:  self.p1_voice,
    ..Default::default()
});
self.active_punches.push(handle);
```

If the sound's bytes haven't arrived yet, the voice is queued and starts the moment the backend installs the payload. You don't need to gate playback on a "ready" flag for typical SFX — the queueing happens for free. (See *Audio Contract* for the full state table.)

```rust
// Stop one instance
ctx.audio.stop(handle);

// Stop everything in a group (e.g. character KO'd, silence its voice channel)
ctx.audio.stop_group(p1_voice);
```

If you already have decoded PCM in memory (test fixtures, baked-in sound effects), use `create_sound`:

```rust
let beep: Sound = ctx.audio.create_sound(SoundPayload::Pcm(decoded_pcm))?;
```

`SoundPayload` has other variants (`Encoded`, `Backend`) that are accepted by some backends — but those are mostly produced inside `Loader::load`. HostAdapter code that uses the in-memory escape hatch typically passes `SoundPayload::Pcm`, which every backend accepts.

Both `assets.load_audio` and `audio.create_sound` produce the same `Sound` type, so call sites downstream are identical.

### 3.12 Releasing Resources

Lifetime split:

- **Asset handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`): drop the last clone and the asset frees itself once nothing inside the framework still references it. There is no `destroy_image` / `destroy_sound`.
- **Items / layers / groups** (`ItemId`, `LayerId`, `AudioGroupId`): explicit `destroy_*` with cascading + idempotent semantics.

```rust
// Tear down a whole screen by destroying its parent layer.
// Items in the layer are destroyed; the asset clones they held drop with them.
// Any image / sprite atlas no longer referenced anywhere frees automatically.
renderer.destroy_layer(menu_layer)?;       // cascades to items
audio.destroy_group(menu_voice)?;          // stops all menu voices, drops their Sound clones

// Idempotent — fine to call again
renderer.destroy_layer(menu_layer)?;       // Ok(())

// Stale IDs from non-idempotent calls return StaleHandle (never panic)
match renderer.update_sprite(stale_sprite, m) {
    Err(e) if e.is::<StaleHandle>() => { /* expected */ }
    other => other?,
}

// Releasing an asset is just dropping the handle:
self.menu_logo = None;          // drop the Image clone the HostAdapter held
                                // — frees the GPU texture once no sprite/atlas still references it
```

Sharing an atlas across two screens is free: each screen's items hold their own `AtlasRegion` clones, the parent `Atlas` survives until both screens have torn down.

---

## 4. Host Runner Example

Construction (once, at startup):

```rust
// Renderer (glosses over backend-specific config).
let mut renderer = Renderer::new(renderer_config)?;

// Pick the platform-appropriate audio backend. Same `Audio` type everywhere.
#[cfg(not(target_arch = "wasm32"))]
let mut audio = Audio::new(Box::new(CpuMixerBackend::new(AudioConfig {
    sample_rate: 48_000, channels: 2,
})))?;
#[cfg(target_arch = "wasm32")]
let mut audio = Audio::new(Box::new(WebAudioBackend::new(audio_context)?))?;

// Wire Assets to the live Renderer + Audio (internal channels).
let mut assets = Assets::new(/* … */);

// Register loaders compatible with the chosen backend.
// Native + libretro: Rust decoders produce SoundPayload::Pcm.
#[cfg(not(target_arch = "wasm32"))]
{
    assets.register_loader(WavPcmLoader);
    assets.register_loader(OggPcmLoader);
}
// Wasm: hand encoded bytes to the browser; WebAudioBackend decodes via decodeAudioData.
#[cfg(target_arch = "wasm32")]
{
    assets.register_loader(WavEncodedLoader);
    assets.register_loader(Mp3EncodedLoader);
}
// Common (image / font passthrough; renderer decodes on upload).
assets.register_loader(PngLoader);
assets.register_loader(JpegLoader);
assets.register_loader(TtfLoader);

// HostAdapter has no idea any of the above happened. ctx.audio.play(&sound, …) Just Works.
let mut host_adapter = MyHostAdapterFactory::create(HostAdapterConfig::default())?;
```

Frame loop:

```rust
loop {
    let dt = pacing.tick();             // host runner's pacing: vsync, fixed-step, free-run, …
    let input = input_source.sample_inputs();

    // Deliver any byte payloads fetched since the last frame. `deliver_load` runs
    // the registered loader on the bytes inline; the loader's output (SoundPayload,
    // image bytes, …) is routed to the right destination internally.
    for completed in fetcher.poll_completed() { assets.deliver_load(completed); }

    let mut host_effects = Vec::new();

    {
        let mut ctx = FrameContext {
            frame,
            dt,
            input:        &input,
            assets:       &mut assets,
            renderer:     &mut renderer,
            audio:        &mut audio,
            host_effects: &mut host_effects,
        };

        host_adapter.frame(&mut ctx)?;
    }

    // Pull new requests (HostAdapter populated them via ctx.assets.load_* / load::<T>).
    // Each request is just { id, path } — host fetches bytes only.
    fetcher.submit(assets.drain_load_requests());
    apply_host_effects(host_effects);

    renderer.render()?;
    // Audio is pumped independently by the platform audio callback,
    // which calls `audio.fill(&mut buffer)` (a no-op on graph-based backends).

    frame += 1;
}
```

Standalone host runners can use any pacing strategy (vsync, fixed-timestep accumulator, free-run). Libretro calls this body once per `retro_run()`. Switching platforms only changes the construction block — the frame loop and the HostAdapter are identical everywhere.

---

## 5. Summary — What the Team Should Review

**Current state (ready for feedback):**

- ✅ `HostAdapter` is the primary contract for portable games targeting Libretro + Mobile + Web.
- ✅ Single per-frame callback: `frame(ctx)` plus `on_graphics_reset(ctx)` for context-loss recovery. No fixed-tick / sync split, no save-state contract — those are HostAdapter-side concerns.
- ✅ **Three-subsystem split: `Assets` / `Renderer` / `Audio`.** Assets owns all I/O + the loader registry; Renderer owns the runtime graph + synchronous in-memory constructors (`create_image`, `create_indexed_image`, `create_ttf_font`, `create_bitmap_font`); Audio owns the playback API surface and delegates mixing/decoding to a host-runner-selected `AudioBackend`. Adding a new asset kind only touches `Assets`.
- ✅ **Submit-and-forget loading:** `ctx.assets.load_audio(path) -> Sound`, `ctx.assets.load_image(path) -> Image`, `ctx.assets.load_ttf(path, size) -> Font`, `ctx.assets.load_binary(path) -> BinaryAsset`, `ctx.assets.load::<T>(path) -> T` (generic dispatch via the loader registry). Returns refcounted handles synchronously; bytes complete asynchronously. The HostAdapter never sees `LoadRequest` / `CompletedLoad` / `Loader` / `AudioBackend` directly — those are host-runner-facing seams on `Assets` / `Audio`.
- ✅ **Extensible loaders.** `Assets::register_loader<L: Loader>(loader)` adds a parser keyed by file extension; built-in loaders for WAV/PNG/TTF/binary are pre-registered. Third parties (and platform-specific host runners) register new loaders without engine changes — the host contract is just `path → StreamPayload`.
- ✅ **Asset handles are refcounted** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`); cheap `Clone`, drop frees when no clone / sprite / voice still references the asset. No `destroy_image` / `destroy_sound`.
- ✅ Items / layers / groups (`ItemId`, `LayerId`, `AudioGroupId`) remain ID-based with explicit cascading + idempotent destroy. Stale IDs return `Err(StaleHandle)`.
- ✅ Retained-mode renderer with typed mutation methods (batching is internal). Resources can be created and used in the same `frame(ctx)` — sprites built on a `Loading` image render nothing until bytes arrive, then draw normally.
- ✅ Unified sprite item API: RGBA images, atlas regions, and palette variants all draw through `SpriteSource` (which carries an asset-handle clone).
- ✅ Safe graphics reset handling (IDs / handles survive; GPU objects rebuilt from CPU mirrors on demand).
- ✅ Deterministic ordering: `(layer.priority, item.z, insertion_order)`.
- ✅ Singleton output viewport set at construction; layers/z handle compositing.
- ✅ Direct-call audio API: `audio.play(&sound, params)` / `audio.stop(handle)` / `audio.set_params`; same surface on every platform. **Play-on-loading semantics:** `play()` on a not-yet-installed `Sound` queues a voice that starts the moment the backend reports it ready.
- ✅ **Pluggable audio backend (host-runner-side).** `AudioBackend` trait + two reference impls: `CpuMixerBackend` (software mix, drives `Audio::fill`; native + libretro + mobile) and `WebAudioBackend` (Web Audio bridge, accepts encoded blobs and PCM; wasm). The HostAdapter never imports a backend type — write once, run everywhere is preserved by host-runner-side selection. `Audio::create_sound(SoundPayload)` accepts `Pcm` (universal), `Encoded { bytes, mime }` (decoded by backend on install, e.g. via `decodeAudioData`), or `Backend(Box<dyn BackendSound>)` (already a backend-native handle). The framework still has no `AudioFormat` enum; what's available is what the host registered.
- ✅ Seekable streaming via `StreamPayload` (`Box<dyn ReadSeek + 'static>`) for the host → framework hop; `Send` bound gated by `multi_thread_loaders` cargo feature so wasm/web can opt out. Web hosts may buffer the whole file initially; range-backed readers are a later optimization that does not change the HostAdapter contract.
- ✅ Streamed BGM deferred (v1 holds sounds fully in memory; payload kind depends on the loader's output).
- ✅ `TaskRequest` (general async work) deferred — only file loading via `LoadRequest` / `CompletedLoad` (host-runner-facing) in v1.
- ✅ All game-specific logic (coordinate systems, camera, parallax, HUD, asset formats, .snd archives, blend DSL, save-state if needed) lives in helper layers / game code (see Appendix A for M.U.G.E.N).
- ✅ Canonical vocabulary: *framework* / *HostAdapter* / *host runner*.

**Open questions for the team:**
- Is the `HostAdapter` scope correct (thin enough)?
- Are the renderer mutation commands sufficient?
- Should we bring back a minimal `TaskRequest` system later?
- Any missing convenience helpers?

Please review and give feedback. We can refine before moving to implementation.

---

## 6. Public API Signatures (Draft)

All APIs use `anyhow::Result` for errors. Concrete error types like `StaleHandle` and `LoadFailed` derive `thiserror::Error` and can be downcast from `anyhow::Error`.

### Core HostAdapter

```rust
pub trait HostAdapter {
    fn frame(&mut self, ctx: &mut FrameContext) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self, ctx: &mut FrameContext) -> anyhow::Result<()>;
    fn on_graphics_destroy(&mut self);
}

pub trait HostAdapterFactory {
    type HostAdapter: HostAdapter;
    fn create(config: HostAdapterConfig) -> anyhow::Result<Self::HostAdapter>;
}

pub struct HostAdapterConfig {
    // Reserved for future host runner→HostAdapter configuration.
}
```

### FrameContext

```rust
pub struct FrameContext<'a> {
    pub frame:        u64,
    pub dt:           std::time::Duration,
    pub input:        &'a SampledInputs,
    pub assets:       &'a mut Assets,
    pub renderer:     &'a mut Renderer,
    pub audio:        &'a mut Audio,
    pub host_effects: &'a mut Vec<HostEffect>,
}

pub struct SampledInputs {
    pub system:  SystemInputSnapshot,
    pub players: PlayerInputSet,
    pub pointer: PointerInputSnapshot,
    pub text:    TextInputSnapshot,
}

pub enum HostEffect {
    RequestQuit,
    RequestOutputSize { width: u32, height: u32 },
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
}
```

### Asset handles (refcounted)

Every asset kind exposes the same shape: cheap `Clone`, drop frees when no clone / sprite / voice / atlas still references the asset.

```rust
/// Common shape — every asset handle exposes this.
pub trait AssetHandle: Clone + Send + Sync + 'static {
    fn is_ready(&self)   -> bool;
    fn is_loading(&self) -> bool;
    fn error(&self)      -> Option<&anyhow::Error>;
}

/// Marker trait for asset kinds that can be produced by a `Loader` and
/// returned from `Assets::load::<T>`. Implementation details (how the
/// framework mints a `Loading` handle and binds it to a loader's output)
/// are crate-internal and not part of the public surface.
pub trait Asset: AssetHandle {}

#[derive(Clone)] pub struct Sound          { /* Arc<…> */ } // impl Asset
#[derive(Clone)] pub struct Image          { /* Arc<…> */ } // impl Asset
#[derive(Clone)] pub struct IndexedImage   { /* Arc<…> */ }
#[derive(Clone)] pub struct PaletteVariant { /* Arc<…> */ }
#[derive(Clone)] pub struct Atlas          { /* Arc<…> */ }
#[derive(Clone)] pub struct AtlasRegion    { /* Arc<Atlas-clone + region index> */ }
#[derive(Clone)] pub struct Font           { /* Arc<…> */ } // impl Asset

/// Raw seekable bytes for game-specific archives (SFF, SND, …).
/// Implements `AssetHandle` and `Asset`; additionally exposes `take()` to
/// consume the payload once ready (the first successful `take` empties the
/// shared state cell, so subsequent calls — on this clone or any sibling —
/// return `Err`).
#[derive(Clone)] pub struct BinaryAsset { /* Arc<…> */ } // impl Asset
impl BinaryAsset {
    pub fn take(&mut self) -> anyhow::Result<StreamPayload>; // Err if not yet Ready or already taken
}

/// ID-based, retained graphics / runtime state (not assets).
pub type LayerId      = u64;
pub type ItemId       = u64;
pub type AudioGroupId = u64;

/// Event-scope handle for an active voice — not a resource.
pub type PlaybackHandle = u64;
```

`IndexedImage`, `PaletteVariant`, `Atlas`, and `AtlasRegion` are **not** `Asset`: they're produced by `Renderer` constructors (or by helper crates that parse archives), not by file-format loaders, so `Assets::load::<T>` never returns one. They're still refcounted with the same `AssetHandle` semantics.

### Assets

All asset I/O lives here. The HostAdapter calls the `load_*` / `load::<T>` methods; the host runner registers loaders at startup and drives the byte-fetch bridge.

```rust
pub struct Assets { /* ... */ }

impl Assets {
    /// Construction (host runner side; HostAdapter never sees it).
    /// `Assets` is constructed alongside the live `Renderer` and `Audio` and wires
    /// up internal dispatch channels to them — the exact signature is
    /// implementation-defined and not part of the HostAdapter-facing API.
    pub fn new(/* host-runner-supplied wiring to Renderer + Audio */) -> Self;

    // --- Loader registry (host-runner-facing; called at startup) ---
    //
    // Built-in loaders for common formats (PNG/JPEG → Image, TTF → Font,
    // WAV → Sound, raw bytes → BinaryAsset) are registered by the framework
    // when `Assets::new` runs — the host runner only needs to register
    // additional loaders (platform-specific audio, game-specific archives, …).
    // Registering a loader for an extension already claimed replaces the
    // previous registration; the most recently registered loader wins.

    pub fn register_loader<L: Loader>(&mut self, loader: L);

    // --- High-level (HostAdapter-facing): submit-and-forget ---
    //
    // Each call enqueues a LoadRequest internally and returns a refcounted handle
    // immediately. The handle is `Loading` until `deliver_load` runs the matching
    // registered loader on the fetched bytes.

    // Loads are deduplicated by (path, asset type, optional loader params).
    // Repeat calls return clones of the same handle and do not enqueue
    // a second LoadRequest — calling load_image every frame is safe.

    pub fn load_audio(&mut self, path: &str)                  -> Sound;       // shortcut for load::<Sound>
    pub fn load_image(&mut self, path: &str)                  -> Image;       // shortcut for load::<Image>
    pub fn load_ttf(&mut self,   path: &str, size_px: u32)    -> Font;        // size_px participates in the dedup key
    pub fn load_binary(&mut self, path: &str)                 -> BinaryAsset; // shortcut for load::<BinaryAsset>

    /// Generic dispatch. Looks up the loader registered for the path's
    /// extension and asset type `T`. Returns a `Loading` handle immediately;
    /// completion runs the loader inline inside the next `deliver_load`.
    /// If no loader matches, the handle resolves to `Failed(LoadFailed)`.
    pub fn load<T: Asset>(&mut self, path: &str) -> T;

    // --- Load bridge (host-runner-facing) ---
    //
    // After `frame(ctx)` returns, the host runner drains pending requests,
    // fulfills them (filesystem, fetch, libretro VFS, asset bundle, …) by
    // returning raw bytes, and pushes results back via `deliver_load` before
    // the next frame. `deliver_load` runs the registered loader on the bytes
    // inline, then flips the matching handle's state cell to `Ready(...)` (or
    // `Failed(...)`) — image bytes flow into the renderer's upload queue,
    // sound payloads into the active audio backend's `install`, raw bytes
    // into the BinaryAsset cell, custom asset payloads into their own cell.

    pub fn drain_load_requests(&mut self) -> Vec<LoadRequest>;
    pub fn deliver_load(&mut self, completed: CompletedLoad);
}
```

`Assets` is wired to the live `Renderer` and `Audio` instances at construction (host-side); that wiring is internal and not part of the HostAdapter-facing API.

### Loaders (extension point)

Loaders are how `Assets` learns about new file formats. The host runner registers them at startup; third-party crates can publish `Loader` impls for their game-specific archives. The HostAdapter only calls `load_*` / `load::<T>` and never interacts with the trait.

```rust
/// Parses a stream of bytes into an asset of type `Output`. Runs framework-side
/// inside `Assets::deliver_load`, on whatever thread that call happens on
/// (single-threaded by default; host-runner-driven).
pub trait Loader: Send + Sync + 'static {
    type Output: Asset;

    /// File extensions this loader claims, lowercase, no leading dot
    /// (e.g. `&["png"]`, `&["wav", "wave"]`).
    fn extensions(&self) -> &'static [&'static str];

    /// Run the parser. The loader may use `ctx.audio` / `ctx.renderer` / `ctx.assets`
    /// to construct the final asset (e.g. a WAV loader decodes PCM and calls
    /// `ctx.audio.create_sound(SoundPayload::Pcm(pcm))`).
    fn load(
        &self,
        stream: StreamPayload,
        ctx:    &mut LoadContext<'_>,
    ) -> anyhow::Result<Self::Output>;
}

/// Provided to `Loader::load`. Gives access to the framework subsystems the
/// loader needs to build assets, plus dependent-load helpers.
pub struct LoadContext<'a> { /* ... */ }

impl<'a> LoadContext<'a> {
    pub fn renderer(&mut self) -> &mut Renderer;
    pub fn audio(&mut self)    -> &mut Audio;
    pub fn assets(&mut self)   -> &mut Assets;

    /// Spawn a dependent load by path (e.g. an SFF that references a PAL).
    /// Returns a `Loading` handle that completes asynchronously, exactly like
    /// the HostAdapter-facing `Assets::load::<T>`.
    pub fn load<T: Asset>(&mut self, path: &str) -> T;
    pub fn load_binary(&mut self, path: &str)    -> BinaryAsset;
}
```

**Disambiguation when extensions overlap.** Loaders are keyed on the pair `(extension, TypeId of Output)`. Two loaders may register the same extension only if they produce different `Output` types — `Assets::load::<T>(path)` then dispatches by `T`. If the user calls a shortcut (`load_audio`) or generic `load::<T>` and no loader is registered for the matching `(extension, T)` pair, the handle resolves to `Failed(LoadFailed)`.

### Loading (host-runner-facing types)

The HostAdapter never touches these directly — it goes through `ctx.assets.load_*` / `ctx.assets.load::<T>`. The host runner uses them to bridge between `Assets`'s internal load queue and platform I/O. The host's contract is uniform: take a path, return seekable bytes.

```rust
pub type LoadRequestId = u64;

pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

#[cfg(feature = "multi_thread_loaders")]
pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;
#[cfg(not(feature = "multi_thread_loaders"))]
pub type StreamPayload = Box<dyn ReadSeek + 'static>;

pub struct LoadRequest {
    pub id:   LoadRequestId,
    pub path: String,
}

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<StreamPayload>,
}

pub struct DecodedPcm {
    pub samples:     Vec<i16>,    // interleaved
    pub sample_rate: u32,
    pub channels:    u16,
}
```

### Audio

```rust
pub struct AudioConfig {
    pub sample_rate: u32,   // PCM output rate, e.g. 48_000
    pub channels:    u16,   // 2 = stereo
}

pub struct PlayParams {
    pub volume:  f32,                  // default 1.0
    pub pan:     f32,                  // default 0.0
    pub pitch:   f32,                  // default 1.0
    pub looping: bool,                 // default false
    pub group:   Option<AudioGroupId>, // default None
}
impl Default for PlayParams { /* … */ }

/// Sound payload variants. Loaders produce one of these; the active backend
/// installs it into a `Sound` handle. `Pcm` is universal; `Encoded` and
/// `Backend` are accepted by backends that can decode / consume them.
pub enum SoundPayload {
    Pcm(DecodedPcm),
    Encoded { bytes: Vec<u8>, mime: &'static str },
    Backend(Box<dyn BackendSound>),
}

/// Marker trait for backend-native sound handles (e.g. a Web Audio `AudioBuffer`
/// reference). The concrete type is defined by the active `AudioBackend`.
/// Loaders that produce `SoundPayload::Backend(...)` must know which backend
/// they target; mismatches surface as `LoadFailed`.
pub trait BackendSound: std::any::Any + Send + 'static {}

pub struct Audio { /* contains Box<dyn AudioBackend> */ }

impl Audio {
    /// Construction (host runner side; HostAdapter never sees it).
    /// The host runner picks the backend appropriate for the platform —
    /// CpuMixerBackend on native / libretro / mobile, WebAudioBackend on wasm,
    /// or a custom impl. Same `Audio` type everywhere.
    pub fn new(backend: Box<dyn AudioBackend>) -> anyhow::Result<Self>;

    // --- High-level (HostAdapter-facing) ---
    //
    // Loading is on `Assets` (`ctx.assets.load_audio` / `ctx.assets.load::<Sound>`).
    // `Audio` only owns the synchronous in-memory constructor and the playback /
    // grouping API. Same surface on every platform — no backend types appear here.

    /// Build a `Ready` sound from an in-memory payload (test fixtures, baked-in
    /// SFX, custom decoders, loader output). The active backend installs the
    /// payload; if the backend can't accept the variant, returns `Err`.
    pub fn create_sound(&mut self, payload: SoundPayload) -> anyhow::Result<Sound>;

    pub fn create_group(&mut self) -> anyhow::Result<AudioGroupId>;
    pub fn destroy_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>; // idempotent; stops members

    /// Start playback. Always succeeds — see "Play-on-loading semantics" in §1.
    /// Returns a fresh `PlaybackHandle` valid until the voice finishes.
    pub fn play(&mut self, sound: &Sound, params: PlayParams) -> PlaybackHandle;

    /// Stop one playback instance. No-op if the voice has already finished.
    pub fn stop(&mut self, handle: PlaybackHandle);

    /// Stop every active voice in the group.
    pub fn stop_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>;

    /// Update playback parameters mid-flight. No-op for a finished voice;
    /// returns `Err(StaleHandle)` if the handle is unknown (never existed).
    pub fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> anyhow::Result<()>;

    // --- Mixer (platform audio callback) ---

    /// Drain the next `buffer.len()` interleaved i16 samples into `buffer`.
    /// Delegates to the active backend: software-mixer backends (CpuMixerBackend)
    /// produce real PCM; graph-based backends (WebAudioBackend) leave it empty
    /// and rely on the platform's own audio output. Called by the platform audio
    /// callback (cpal, libretro audio_batch_cb), typically on a different thread
    /// than `frame(ctx)`. The host runner is responsible for whatever
    /// synchronization the platform requires.
    pub fn fill(&mut self, buffer: &mut [i16]);
}
```

### AudioBackend (host-runner-facing seam)

`AudioBackend` is the trait the host runner picks an implementation of at startup. The HostAdapter never imports it, never names a concrete impl, and runs identically on every backend.

```rust
pub type BackendSoundId = u64;

pub trait AudioBackend: Send + 'static {
    /// Install a sound payload into the backend. Returns an opaque id the
    /// framework stores in the `Sound` handle's state cell once Ready.
    /// Backends reject payload variants they don't support with `Err`.
    fn install(&mut self, payload: SoundPayload) -> anyhow::Result<BackendSoundId>;

    /// Drop a previously-installed sound. Called when the last `Sound` clone
    /// drops and no active voice still references it.
    fn drop_sound(&mut self, id: BackendSoundId);

    fn play(&mut self, sound: BackendSoundId, params: PlayParams) -> PlaybackHandle;
    fn stop(&mut self, handle: PlaybackHandle);
    fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> anyhow::Result<()>;

    fn create_group(&mut self) -> AudioGroupId;
    fn destroy_group(&mut self, group: AudioGroupId);
    fn stop_group(&mut self, group: AudioGroupId);

    /// Software-mixer backends produce mixed PCM; graph-based backends leave
    /// the buffer untouched (output is handled by the platform's audio graph).
    fn fill(&mut self, _buffer: &mut [i16]) {}
}
```

**Reference backends (ship with the framework):**

```rust
/// Software mixer in framework Rust code. Default for native / libretro / mobile.
/// Accepts `SoundPayload::Pcm` only; rejects `Encoded` / `Backend` payloads
/// (a host runner that wants encoded support on these targets registers a
/// loader that decodes to PCM before calling `create_sound`).
pub struct CpuMixerBackend { /* … */ }
impl CpuMixerBackend {
    pub fn new(config: AudioConfig) -> Self;
}
impl AudioBackend for CpuMixerBackend { /* … */ }

/// Web Audio bridge for wasm host runners. Accepts every `SoundPayload` variant:
/// - `Pcm`        → uploaded to an `AudioBuffer` via `copyToChannel`.
/// - `Encoded`    → decoded via `AudioContext.decodeAudioData`, cached.
/// - `Backend(b)` → downcast to a concrete `WebAudioSound` (an `AudioBuffer` ref).
/// `fill` is a no-op — output is driven by the browser's audio graph.
pub struct WebAudioBackend { /* … */ }
impl WebAudioBackend {
    pub fn new(/* AudioContext handle */) -> anyhow::Result<Self>;
}
impl AudioBackend for WebAudioBackend { /* … */ }
```

A third party can implement `AudioBackend` for a target the framework hasn't seen yet (FMOD, Wwise, Android AAudio direct, …) without engine changes — and the HostAdapter doesn't move.

### Inputs

```rust
/// Implemented by the host runner; called once per frame to produce
/// the `SampledInputs` value surfaced to the HostAdapter as `ctx.input`.
pub trait InputSource {
    fn sample_inputs(&mut self) -> SampledInputs;
}
```

### Renderer (selected — full surface to be expanded)

```rust
pub enum SpriteSource {
    Image(Image),
    AtlasRegion(AtlasRegion),
    PaletteVariant(PaletteVariant),
}

pub struct Renderer { /* ... */ }

impl Renderer {
    // --- Construction (host runner side; shown for completeness) ---
    // pub fn new(config: RendererConfig) -> anyhow::Result<Self>;
    // RendererConfig carries `viewport: ViewportConfig` plus backend fields.
    // The HostAdapter never sees RendererConfig.

    // --- Images: synchronous in-memory constructors ---
    //
    // High-level path-based loading is on `Assets` (`ctx.assets.load_image`).
    // These are the in-memory escape hatches for tests, baked-in defaults, or
    // helper crates that have already parsed their own format.

    pub fn create_image(&mut self, data: ImageData) -> anyhow::Result<Image>;   // sync; handle returns Ready

    pub fn create_indexed_image(
        &mut self,
        indices: Vec<u8>,
        width:   u32,
        height:  u32,
    ) -> anyhow::Result<IndexedImage>;

    pub fn get_or_create_palette_variant(
        &mut self,
        source:  &IndexedImage,
        palette: Palette,
        policy:  MaskPolicy,
    ) -> anyhow::Result<PaletteVariant>;
    pub fn update_palette_variant(
        &mut self,
        variant: &PaletteVariant,
        palette: Palette,
    ) -> anyhow::Result<()>;

    // --- Atlases ---
    pub fn create_atlas(&mut self, config: AtlasConfig) -> anyhow::Result<Atlas>;
    pub fn add_image_to_atlas(
        &mut self,
        atlas:   &Atlas,
        image:   &Image,
        padding: Padding,
    ) -> anyhow::Result<()>;
    pub fn upload_atlas(&mut self, atlas: &Atlas) -> anyhow::Result<()>;
    pub fn atlas_region(&self, atlas: &Atlas, image: &Image) -> anyhow::Result<AtlasRegion>;
    // (No `destroy_atlas` — drop the last `Atlas` clone and it frees automatically.)

    // --- Layers (viewport is singleton, configured at construction) ---
    pub fn create_layer(&mut self, config: LayerConfig) -> anyhow::Result<LayerId>;
    pub fn set_layer_transform(&mut self, layer: LayerId, transform: Transform2D) -> anyhow::Result<()>;
    pub fn set_layer_clip(&mut self, layer: LayerId, clip: ClipRect) -> anyhow::Result<()>;
    pub fn destroy_layer(&mut self, layer: LayerId) -> anyhow::Result<()>; // idempotent; cascades to items

    // --- Items: typed create + typed update + destroy ---
    pub fn create_sprite(&mut self, source: SpriteSource, init: SpriteInit) -> anyhow::Result<ItemId>;
    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> anyhow::Result<()>;

    pub fn create_mesh(&mut self, init: MeshInit) -> anyhow::Result<ItemId>;
    pub fn update_mesh(&mut self, item: ItemId, mutation: MeshMutation) -> anyhow::Result<()>;

    pub fn create_text(&mut self, init: TextInit) -> anyhow::Result<ItemId>;
    pub fn update_text(&mut self, item: ItemId, mutation: TextMutation) -> anyhow::Result<()>;

    pub fn destroy_item(&mut self, item: ItemId) -> anyhow::Result<()>; // idempotent; works for any item kind

    // --- Fonts (synchronous in-memory constructors only; path-based load is on Assets) ---
    pub fn create_ttf_font(&mut self, desc: TtfFontDesc) -> anyhow::Result<Font>;
    pub fn create_bitmap_font(&mut self, desc: BitmapFontDesc) -> anyhow::Result<Font>;
    pub fn update_bitmap_font(
        &mut self,
        font:     &Font,
        mutation: BitmapFontMutation,
    ) -> anyhow::Result<()>;

    // --- Frame ---
    pub fn render(&mut self) -> anyhow::Result<()>;
}
```

### Errors

```rust
#[derive(Debug, thiserror::Error)]
#[error("stale handle: {kind:?} #{id}")]
pub struct StaleHandle {
    pub kind: HandleKind,
    pub id:   u64,
}

/// Handle kinds that can become stale. Asset handles (Sound/Image/…) cannot stale
/// by construction (they're refcounted), so they're not represented here.
/// `Playback` covers `set_params` on an unknown handle (`stop` on a finished
/// or unknown handle is a no-op).
#[derive(Debug, Copy, Clone)]
pub enum HandleKind {
    Layer, Item, AudioGroup, Playback,
}

#[derive(Debug, thiserror::Error)]
#[error("load failed for request #{id}")]
pub struct LoadFailed {
    pub id:     LoadRequestId,
    #[source] pub source: anyhow::Error,
}
```

**Note:** Supporting data types (`RendererConfig`, `ViewportConfig`, `LayerConfig`, `Transform2D`, `ClipRect`, text options, mesh fields, etc.) plus full mutation/init field listings will be expanded in the next iteration alongside the implementation.

---

## Appendix A: Implementing M.U.G.E.N on this Framework

This appendix shows how M.U.G.E.N-specific concepts map onto the generic primitives. **Nothing here is part of the framework core** — it lives in a M.U.G.E.N helper crate on top.

**Determinism and pacing are helper-owned.** The framework deliberately does not impose a fixed-tick loop. M.U.G.E.N's gameplay is canonically 60 Hz, and compatibility with original characters/stages depends on that. The helper runs its own accumulator inside `frame(ctx)` and steps fight logic at fixed 60 Hz regardless of `ctx.dt`; the framework's job is just to deliver inputs and accept render/audio commands. If your project needs libretro netplay or replay determinism, that's the helper's responsibility, not the framework's.

### A.1 SFF asset loading

SFF is M.U.G.E.N's sprite container format. It is **not** a renderer or assets concern — the framework only knows about the raw bytes and the final indexed pixel buffer. The helper has two integration patterns; **a typed archive loader is preferred** for any production use because the archive is shared (every fighter's animations pull from one SFF), and `BinaryAsset::take()` is one-shot — calling it consumes the stream cell, so subsequent callers (and clones) see `Err`.

**Pattern 1 — register an `SffArchive` Loader (preferred).** Publish an `SffArchive` asset type whose payload is the parsed sprite directory + on-demand frame access; register `SffArchiveLoader` once at startup. Gameplay calls `ctx.assets.load::<SffArchive>("char/kfm/kfm.sff")`, gets a refcounted handle, and reads frames through it — multiple callers share the parse without consuming any one-shot stream.

**Pattern 2 — parse from `BinaryAsset` (one-off code).** Use only when the archive truly has a single consumer (a quick test fixture, a one-off dump tool):

```rust
// At boot:
self.sff = ctx.assets.load_binary("char/kfm/kfm.sff");

// In a later frame, once the bytes have arrived:
if self.sff.is_ready() {
    let stream = self.sff.take()?;                               // consume the seekable bytes
    let parser = SffParser::new(stream)?;
    let frame  = parser.read_frame(/* group */ 5000, /* image */ 0)?;
    let img: IndexedImage = ctx.renderer.create_indexed_image(
        frame.indices, frame.width, frame.height,
    )?;
    self.kfm_indexed.insert((5000, 0), img);
}
```

The resulting `IndexedImage` is a refcounted handle; pair it with a palette to get a drawable `PaletteVariant`.

### A.2 P1 / P2 palette variants

Same character indices, different team colors, on screen at the same time:

```rust
let p1 = renderer.get_or_create_palette_variant(&img, p1_palette, MaskPolicy::Index0Transparent)?;
let p2 = renderer.get_or_create_palette_variant(&img, p2_palette, MaskPolicy::Index0Transparent)?;

let p1_item = renderer.create_sprite(
    SpriteSource::PaletteVariant(p1.clone()),
    SpriteInit {
        layer: world_layer, z: 0,
        position: (200.0, 300.0),
        ..Default::default()
    },
)?;
let p2_item = renderer.create_sprite(
    SpriteSource::PaletteVariant(p2.clone()),
    SpriteInit {
        layer: world_layer, z: 0,
        position: (600.0, 300.0),
        ..Default::default()
    },
)?;
```

### A.3 Stage parallax DSL

M.U.G.E.N stages express parallax with `delta`, `zoomdelta`, `windowdelta`, `scalestart`, `scaledelta`, controllers, etc. The helper computes a `Transform2D` per element from the camera state and pushes it via `set_layer_transform` (or per-mesh transforms for skewed elements):

```rust
for elem in stage.bg_elements() {
    let transform = mugen_helper::compute_bg_transform(elem, camera);
    renderer.set_layer_transform(elem.layer, transform)?;
}
```

Skewed elements (e.g. floor planes) use `create_mesh` with vertices computed by the helper.

### A.4 Stage `window` / `maskwindow`

Both are clipping rects in screen or stage space, mapped to per-layer or per-item clips:

```rust
renderer.set_layer_clip(stage_layer, ClipRect {
    x: stage.window.x, y: stage.window.y,
    w: stage.window.w, h: stage.window.h,
    space: ClipSpace::Screen,
})?;
```

### A.5 Fighting-game HUD (life bars, power bars)

Crop-from-edge for bar fill via per-item clip:

```rust
// Life bar — crop from the right (65% remaining)
let visible_w = (full_width as f32 * 0.65) as i32;
let mut m = SpriteMutation::new(life_bar);
m.set_clip(Some(ItemClip {
    rect:  Rect::new(0, 0, visible_w, full_height),
    space: ClipSpace::Layer,
}));
renderer.update_sprite(life_bar, m)?;
```

For HUD elements that need to scale a visible region (M.U.G.E.N's `.window` plus stretch behavior), use a mesh whose UVs cover only the visible portion of the source.

### A.6 M.U.G.E.N blend syntax (`AS128D128`, `A1`, `S`, …)

Maps directly onto the generic blend primitives:

| M.U.G.E.N        | Framework                                    |
|------------------|----------------------------------------------|
| `(none)`         | `BlendMode::None`                            |
| `A`              | `BlendMode::Alpha`                           |
| `A1`             | `BlendMode::Add1`                            |
| `AS<src>D<dst>`  | `BlendMode::AlphaSrcDst { src, dst }`        |
| `S`              | `BlendMode::Subtract`                        |

### A.7 Audio (.snd archives, character voice channels)

`.snd` is M.U.G.E.N's sound container. **Each entry is a WAV file** — the container does not normalize to raw PCM, but the format inside is always WAV by the M.U.G.E.N spec. (Stage BGM is OGG/MP3, but it lives outside `.snd` and is referenced by path in the stage `.def` — that path goes straight through `assets.load_audio`, which dispatches to whichever audio loader the host runner registered.)

#### Audio readiness is mandatory for M.U.G.E.N

The framework's *play-on-loading* convenience (a `play()` call on a still-loading `Sound` queues a voice that starts when the backend installs the payload) is appropriate for casual SFX where a missed frame doesn't matter. **It is not appropriate for fighting-game gameplay.** A punch SFX that drops because its PCM hadn't arrived yet is a correctness bug, not a cosmetic glitch — original M.U.G.E.N expects every entry in `.snd` to be available the moment fight logic runs.

The helper therefore enforces a strict readiness rule:

1. **Decode at load time.** Audio decoding happens during `Loader::load` (or inside `ctx.audio.create_sound` for the BinaryAsset path) — never deferred to `play()`. By the time a `Sound` handle becomes `Ready`, its PCM (or backend-installed payload) is fully available.
2. **Preload the bank.** The character-load step submits the `.snd` archive load and any auxiliary sounds before the fight screen is allowed to start.
3. **Gate fight start on readiness.** The pre-fight screen polls `archive.is_ready()` (or the equivalent on whatever loader is in use) and only transitions into combat once every required `Sound` is `Ready`. If a load fails, the helper surfaces the error (loading screen → error dialog) — it does not enter the fight with a broken bank.

Inside the running fight, gameplay code does *not* check readiness — by construction, every `Sound` in the bank is already `Ready`. `audio.play(&punch, params)` is a fire-and-forget call.

#### Integration pattern (preferred)

The helper publishes an `SndArchiveLoader` and an `SndArchive` asset type; the host runner registers it once at startup, and the pre-fight loader calls `ctx.assets.load::<SndArchive>("char/kfm/kfm.snd")`. The loader parses the container, reads each entry's WAV bytes, hands them to `ctx.audio.create_sound(...)` (decoding to PCM first on `CpuMixerBackend`, or as `SoundPayload::Encoded` on `WebAudioBackend`), and returns a `SndArchive` whose internal map exposes `(group, sound) → Sound`. Every `Sound` in the returned archive is already `Ready` — the loader does the decode work up front, exactly to satisfy the readiness rule above.

```rust
// Pre-fight load step:
self.snd = ctx.assets.load::<SndArchive>("char/kfm/kfm.snd");

// Pre-fight gate (each frame in the loading screen):
if !self.snd.is_ready() { return Ok(()); }   // stay on loading screen
if let Some(err) = self.snd.error()         { /* surface to UI, abort */ }

// Fight start: every Sound is Ready, no further checks needed.
```

#### Fallback: parse from `BinaryAsset`

For one-off helper code (test fixtures, dump tools), the same shape as SFF in A.1 works — load the archive bytes, extract entries by hand. Note that `BinaryAsset::take()` is one-shot, so this path is unsuitable for archives shared across multiple consumers:

```rust
// At boot:
self.snd = ctx.assets.load_binary("char/kfm/kfm.snd");

// In a later frame, once the bytes have arrived:
if self.snd.is_ready() {
    let stream = self.snd.take()?;                                       // consume seekable bytes
    let parser = SndParser::new(stream)?;
    for entry in parser.entries() {
        let wav_bytes  = parser.read_entry(entry)?;                      // a complete WAV file
        let pcm        = decode_wav(&wav_bytes)?;                        // helper-bundled (e.g. `hound`)
        let sound: Sound = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;
        self.bank.insert((entry.group, entry.sound), sound);             // (group, sound) → Sound
    }
}

// One AudioGroup per character keeps voice channels manageable
if self.p1_voice.is_none() {
    self.p1_voice = Some(ctx.audio.create_group()?);
}
```

A simpler shape works when each `.snd` entry has been pre-extracted to disk: just call `ctx.assets.load_audio(path)` per entry and let the registered audio loader do the work.

**Decode failures surface uniformly.** Whether the decode happens in the helper (returning `Err` from `decode_wav`), in a registered loader (`Loader::load` returns `Err`), or in the active audio backend (rejecting an unsupported `SoundPayload` variant), the failure is reported as `LoadFailed` on the handle's state cell: `play()` on a failed sound is a logged no-op and `Sound::error()` exposes the cause.

**`AudioGroupId` is an ownership bucket, not the full M.U.G.E.N channel model.** The framework's group is good for "stop every active sound that belongs to player 1" (KO, character switch) — that's the batch-stop use case. M.U.G.E.N's full channel semantics — `PlaySnd` channel routing, automatic replacement of an older instance on the same channel, persistent channel assignments per character, owner-channel arithmetic, sound-bank lookup by `(group, sound)` — stay in the helper. The helper owns the channel table and decides which `Sound` to play, which `PlaybackHandle` to `stop` for replacement, and which `AudioGroupId` to attach for batch-stop.

```rust
// PlaySnd 5000,0 with channel = p1's voice
if let (Some(punch), Some(group)) = (self.bank.get(&(5000, 0)), self.p1_voice) {
    let handle = ctx.audio.play(punch, PlayParams {
        group: Some(group),
        ..Default::default()
    });
    self.channel_table[ChannelId::P1Voice].active = Some(handle);
}

// Character KO'd — silence their channel (batch stop via group)
if let Some(group) = self.p1_voice {
    ctx.audio.stop_group(group)?;
}
```

`bank.get` returns a `&Sound`; `play` takes `&Sound`. Inside the running fight there is no per-call readiness check — the *bank-level* gate at fight start (see *Audio readiness is mandatory for M.U.G.E.N* above) guarantees every `Sound` is already `Ready`. Framework-level play-on-loading still works as a safety net (a missed preload won't crash, just go silent), but production fight logic must not depend on it.

### A.8 Z-order conventions for a fight scene

A typical layout:

| Layer       | Priority | Items (`z` within)                              |
|-------------|---------:|-------------------------------------------------|
| stage_back  |    -100  | back BG layers (`z` per element, painter-style) |
| world       |       0  | shadows (z=-10), characters (z=0), explods/sparks (z=100), reflections (z=-5) |
| stage_front |     100  | foreground BG layers in front of fighters       |
| hud         |    1000  | lifebars (z=0), portraits (z=10), text (z=20)   |
| menu        |    2000  | menu cells (z=0), portraits (z=10), cursor (z=100) |

Layer priority handles "lifebars must always be above stage front." Per-item `z` handles "this hit spark draws above this character."

---

**This is a draft.** Feedback from the team on naming, ownership, and missing pieces is welcome before finalizing the module structure.
