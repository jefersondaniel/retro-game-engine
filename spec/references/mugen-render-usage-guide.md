# 2D Runtime & Render Framework — Practical Usage Guide (Draft for Team Review)

**This is a generic, reusable 2D game engine.**
The framework's core is game-agnostic. Game-specific concerns (asset formats, coordinate systems, parallax DSLs, HUD layout) belong in a helper layer on top.

> **Motivation.** This framework was originally designed to host M.U.G.E.N-style fighting games. M.U.G.E.N-specific patterns (SFF assets, P1/P2 palette variants, parallax DSL, fighting-game HUDs) live in **Appendix A**, mapped onto the generic primitives in Sections 1–6.

**Purpose:** A **portable game framework** so you can write your game logic **once** and compile to multiple platforms: **Libretro (RetroArch), Mobile (Android/iOS), Web (WebAssembly), and Standalone desktop**.

**The `Game` trait is the primary way to use this library.**

If your goal is to support **Libretro + Mobile + Web** (the main targets of this project), you implement `Game` and call `engine::run!(MyGame)`. That single macro line is the entry point on every platform — the framework's reference host runners (`engine::native`, `engine::wasm`, `engine::libretro`) wrap your `Game` impl behind an internal `HostAdapter` trait and handle window, audio, input, and load-channel plumbing for you.

The `Game` trait (`config()`, `loaders()`, `new(ctx)`, `frame(ctx)`, optional `on_graphics_reset(ctx)`) is what enables:
- Graphics context reset handling (critical for mobile and web)
- Host-owned input, audio, and file loading
- The **same game code** running everywhere without platform-specific branches

What the framework deliberately does **not** do:
- It does not own a fixed-tick loop or impose simulation determinism. Simulation pacing is the game's responsibility (use `ctx.dt`, or run your own accumulator). Libretro netplay and replays — if you want them — require deterministic gameplay logic on your side.
- It does not provide save-state support. If your game needs save-states, you serialize whatever gameplay state matters to you over an API of your own.

If you don't want the `Game` trait, this library is not for you. There are many other lightweight renderers for single-platform games. This framework exists specifically to solve the **write once, run on Libretro + Mobile + Web** problem.

**Vocabulary used throughout this doc:**
- **framework** — this library.
- **game** (or *`Game` impl*) — the user's game-side runtime that implements the `Game` trait.
- **host runner** — the reference platform shim (`engine::native`, `engine::wasm`, `engine::libretro`) that owns the outer loop, the GL context, the audio device, and the filesystem.
- **HostAdapter** — internal trait the host runner drives once per platform tick. Game authors don't implement it directly; it's the seam between `Game` and the host runner.

**Key Decisions Already Locked:**
- `anyhow::Error` for all fallible APIs; `thiserror` for concrete error types (downcastable from `anyhow::Error`)
- **`Game` trait is the user-facing contract.** A game implements `Game::config()`, `Game::loaders()`, `Game::new(ctx)`, and `Game::frame(ctx)` (plus an optional `on_graphics_reset`). The single entry macro `engine::run!(MyGame)` emits the right platform shim per target — same source file on native, wasm, and libretro. The internal frame-driving trait is still called `HostAdapter`; reference host runners (`engine::native`, `engine::wasm`, `engine::libretro`) wrap a `Game` impl behind it so game authors never touch host-runner plumbing.
- **`Game::frame(ctx)`** is the single per-frame callback; **`on_graphics_reset(ctx)`** for context-loss recovery. No fixed-tick / sync split — frame-call cadence is host-runner owned, save-state support is not a framework concern
- Retained-mode renderer for items — cache-friendly, safe across graphics reset, cheap per-frame updates
- **Asset resources are refcounted handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`). `Clone` is cheap; the underlying asset is freed automatically when the last clone is dropped *and* nothing inside the framework still references it. This replaces `destroy_*` calls for asset-like resources
- **Items (`Sprite`, `Mesh`, `Text`) and `Layer` and `AudioGroup` remain ID-based** with explicit `destroy_*` and cascading + idempotent semantics — they're per-frame retained graphics / runtime state, not reusable assets
- CPU-only indexed → RGBA conversion (no shader)
- **Single-threaded game thread** (`Renderer` and `Audio` are not `Send`/`Sync`; `Game::frame` sees only synchronous calls). Loaders run on the host runner's worker — a thread pool on native, an async task on wasm, a synchronous loop on libretro — so heavy parsing happens off the game thread by default
- **`frame(ctx)` never blocks on I/O or parsing.** All loading is asynchronous from the game thread's perspective. The framework only enqueues `LoadRequest`s; the host runner runs the matching loader on its worker; completed payloads are bound to their handles and installed by subsystem `prepare` before the handles become `Ready`
- No hard dependency on macroquad/miniquad
- **Loading is its own subsystem (`Assets`), separate from `Renderer` and `Audio`.** The game calls `assets.load_audio(path) -> Sound`, `assets.load_image(path) -> Image`, `assets.load_ttf(path) -> Font`, `assets.load_binary(path) -> BinaryAsset`, or `assets.load::<T>(path) -> Handle<T>` for any registered loader. `Renderer` keeps only the synchronous in-memory constructors (`create_image`, `create_indexed_image`, `create_ttf_font`, `create_bitmap_font`, …); `Audio` keeps only `create_sound`, `play`, `stop`, `set_params`, etc. **Submit-and-forget:** every `load_*` returns a refcounted handle synchronously; bytes / parse / install complete asynchronously. Playback / sprite creation works on a still-loading handle — the voice queues until ready, the sprite renders nothing until the image arrives.
- **Channels, not method pairs, between framework and host runner.** `Assets::load_channels()` returns a `LoadChannels { requests, completions }` pair the host runner wires once at startup to whatever worker it owns (thread pool, async task, web worker, synchronous loop). The frame loop carries no per-frame `drain` / `deliver` ceremony. **Completions arrive in whatever order the worker produces them** — game code that needs ordering chains via `LoadDeps::load` for dependent loads.
- **`Loader` is a single-method trait.** `Loader::load(stream, &LoadDeps) -> Result<Self::Output>` parses bytes into the asset and may enqueue dependent loads through `LoadDeps`. Loaders do **not** receive `&mut Renderer` / `&mut Audio` — installing parsed data into engine resources is the subsystem's responsibility (see next bullet)
- **Engine subsystems own install via `prepare`.** `Renderer::prepare()` drains pending GPU uploads; `Audio::prepare()` drains pending backend installs. Asset handles produced by loaders carry their parsed payload in an internal `Installing` state until the matching subsystem's prepare step flips them to `Ready`. Reference host runners call `prepare` between frames; game code never calls it directly
- **Loaders are extensible.** `Assets::register_loader<L: Loader>(loader)` adds a parser for new file extensions; `Assets::load::<T>(path) -> Handle<T>` is the generic dispatch. **Default loader coverage** ships with the framework: WAV (`hound`) and OGG Vorbis (`lewton`) → `Sound`; PNG and JPEG (`image`) → `Image`; TTF (`fontdue` or `rusttype`) → `Font`; raw bytes → `BinaryAsset`. MP3 / FLAC / WebP / KTX2 / etc. are **not** framework defaults — game-side helpers register them via `Game::loaders()` if needed. Game authors register additional loaders by returning them from `Game::loaders()`; third-party crates publish `Loader` impls for game-specific formats (SFF, SND, custom indexed archives) without engine changes
- Content loading uses **seekable streams** (`Box<dyn ReadSeek + Send + 'static>`) for the host-runner → framework hop. The load pipeline carries unconditional `Send + 'static` bounds, with `Sync` added where the type is shared (`Loader`, `AssetHandle`, `PreparedPayload`, `Asset` — exact bounds in §6). The pipeline only carries pure Rust data; backend-native JS/native handles stay inside `AudioBackend` / GPU resources and never appear in `PreparedPayload` or asset state cells. No `multi_thread_loaders` feature gate
- **Audio backend is a host-runner seam, not a game concern.** `Audio` defines the game-facing API surface (`create_sound`, `play`, `stop`, `set_params`, groups, `PlaybackHandle`); a pluggable `AudioBackend` trait owns mixing / playback / decode. The reference host runner picks the backend at startup based on the platform — game code never imports a backend type and runs identically everywhere. Two reference backends ship: `CpuMixerBackend` (native + libretro + mobile; consumes `SoundPayload::Pcm`, drives `Audio::fill`) and `WebAudioBackend` (wasm; consumes `SoundPayload::Pcm` and `SoundPayload::Encoded`, dispatches to Web Audio, `fill` is a no-op). `Audio::create_sound` accepts a `SoundPayload` enum, and audio loaders produce `SoundData` from the same payload choices — raw PCM or encoded bytes, whichever the active backend understands. Backend-native handles (e.g. a Web Audio `AudioBuffer`) live entirely inside the backend implementation and never cross into framework-owned types
- Unified sprite item API: `SpriteSource` accepts an `Image`, `AtlasRegion`, or `PaletteVariant` handle; indexed/palette behavior stays at the resource level, not as a separate item kind
- Typed per-item mutations (`update_sprite`, `update_mesh`, `update_text`) — no generic `update_item`
- Per-item `z: i32` for stable draw order **within a layer** (ties break by insertion order). Full sort key is `(layer.priority, item.z, insertion_order)`
- **Cascading + idempotent destroy** for ID-based items / layers / groups; non-idempotent operations on stale IDs return `Err(StaleHandle)` (never panic). Asset handles never go stale — they live as long as anyone holds a clone
- Direct-call audio playback API (`audio.play(&sound, params)`, `audio.stop(handle)`, `audio.set_params`, …) — no event queue
- On software-mixer backends (`CpuMixerBackend`), the host runner drives `Audio::fill` according to the platform's audio model. On standalone, the host runner sets up a `Send`-able shim shared with the cpal callback thread: the game thread advances the shim by calling `Audio::fill` between frames, and the cpal callback drains it (`Audio` itself stays !Send). On libretro it is push — the host runner calls `Audio::fill` inside `retro_run` and submits the result via `audio_batch_cb`, including silence when nothing is playing (required to advance the frontend's audio clock). On graph-based backends (`WebAudioBackend`) the platform handles output directly and `fill` is unused. `AudioConfig { sample_rate, channels }` is consumed by software-mixer backends at construction; graph backends ignore it
- **Singleton output `Viewport`** configured on `Renderer` at construction; not a runtime resource
- Resources can be created and used in the same `frame(ctx)` call — no deferred-creation rule, no resource-creation timing invariant
- **Save-state support is not part of the framework contract.** Games that need it implement it themselves over their own gameplay state; the framework provides no `SaveStateGame`, no `serialize_state`/`deserialize_state`, no restore protocol

---

## 1. Core Architecture: `Game` trait

### Primary Contract

```rust
pub trait Game: Sized + 'static {
    /// One-time configuration consumed by the host runner at startup.
    fn config() -> GameConfig {
        GameConfig::default()
    }

    /// Loaders the game registers at startup (in addition to built-in
    /// PNG/JPEG/WAV/OGG/TTF/binary). Called once after `config()`.
    fn loaders() -> Vec<BoxedLoader> {
        Vec::new()
    }

    /// Called once after loaders are registered, before the first `frame`.
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self>;

    /// Called once per frame.
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;

    /// Optional: called after the renderer has rebuilt GPU objects from
    /// CPU mirrors following a context reset. Most games leave it empty.
    fn on_graphics_reset(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct GameConfig {
    pub title:               &'static str,
    pub internal_resolution: (u32, u32),
    pub audio:               AudioConfig,
}
```

A complete entry point per platform reduces to one macro line:

```rust
engine::run!(MyGame);
```

`run!` expands to `fn main()` on native, `#[wasm_bindgen(start)]` on wasm, and the libretro C-ABI exports under the `libretro` feature. The same `MyGame` source compiles on every target.

Inside `frame`, the game:

- reads input via `ctx.input`
- requests assets via `ctx.assets.load_audio(path)` / `ctx.assets.load_image(path)` / `ctx.assets.load_ttf(path)` / `ctx.assets.load_binary(path)` (or `ctx.assets.load::<T>(path)` for any registered loader), which return refcounted handles immediately
- creates / updates / destroys retained renderer and audio runtime objects (sprites, meshes, text, layers, groups) via `ctx.renderer` / `ctx.audio`
- starts/stops audio via `ctx.audio.play(&sound, ...)` / `stop(handle)` / `set_params(handle, ...)`
- appends host effects to `ctx.host_effects`

`frame(ctx)` never blocks on I/O or parsing. Loading is enqueued, fulfilled by the host runner's worker, and installed between frames — handles produced from `load_*` stay pending until they flip to `Ready` asynchronously without the game thread waiting.

`on_graphics_reset` runs after the renderer has rebuilt GPU objects from CPU mirrors following a context reset. It gives the game a chance to reassert any presentation state it owns outside the renderer's mirrors — most games leave it empty.

#### `HostAdapter` (internal)

Reference host runners (`engine::native`, `engine::wasm`, `engine::libretro`) wrap a `Game` impl behind an internal `HostAdapter` trait that drives the game callbacks (`frame(ctx)`, graphics-reset hooks, and graphics-destroy cleanup). Completion drain and subsystem `prepare` calls are host-runner responsibilities around that adapter. Game authors never implement `HostAdapter` directly — it's the seam between the public `Game` trait and the platform-specific host runner. Custom host runners (porting to a new platform) implement against `HostAdapter` and read `Game::config()` / `Game::loaders()` to wire themselves up; see *Appendix B*.

**Cross-platform what-you-get:**

- **Graphics reset safety**: Mobile and Web frequently lose the graphics context. The renderer rebuilds GPU objects from its CPU mirrors automatically; `Game::on_graphics_reset(ctx)` exists for any extra reassertion the game wants.
- **Host-owned services**: input sampling, audio output, and file loading are provided by the host runner. Your game code never calls platform APIs directly — no `#ifdef` for Android vs Web vs Libretro.
- **Same game code everywhere**: `Game::frame` sees only `ctx`. Libretro/standalone/mobile/web are reference-host-runner concerns.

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

The host runner owns the outer loop, input sampling, filesystem, audio output, and graphics context. The game owns progression and emits effects/requests through `ctx`.

Resources can be created and used in the same `frame(ctx)` call. `ctx.assets.load_image(path)` returns an `Image` handle you may immediately pass to `ctx.renderer.create_sprite(...)` — the sprite renders nothing until the image's bytes arrive (typically a frame or two later); after that it draws normally. `ctx.assets.load_audio(path)` returns a `Sound` handle you may immediately pass to `ctx.audio.play(&sound, params)` — the voice is queued and starts producing audio as soon as the active audio backend has installed the loader's payload. There is no deferred-creation rule and no framework-enforced readiness gate. (Strict-mode games — fighting / rhythm — may impose their own gate before allowing in-game `play()` calls; see *Audio Contract → Strict-mode note*.)

The split is deliberate: **`Assets` owns I/O** (path → handle), **`Renderer` owns the runtime graph** (handle + init → drawable item), **`Audio` owns the mixer** (handle + params → playing voice). Adding a new asset kind only touches `Assets`; changing how sprites batch only touches `Renderer`.

### Loading: Submit-and-Forget

All asset loading goes through `ctx.assets`. Each call returns a refcounted handle synchronously. **Loads are deduplicated by `(path, asset type)`**: calling `ctx.assets.load_image("bg.png")` ten frames in a row returns ten clones of the same handle — only one `LoadRequest` is enqueued, only one fetch happens. This makes "load every frame" safe and lets a `Loader`'s dependent loads (via `LoadDeps`) share state across callers without bookkeeping.

```rust
let punch: Sound       = ctx.assets.load_audio("punch.wav");
let bg:    Image       = ctx.assets.load_image("bg.png");
let hud:   Font        = ctx.assets.load_ttf("hud.ttf");

// For game-specific archives (SFF, SND, custom indexed formats, …) — raw seekable bytes:
let sff: BinaryAsset   = ctx.assets.load_binary("char/kfm.sff");

// Generic dispatch: looks up the registered loader by file extension and asset type.
// SndArchive is a `Handle<SndArchiveData>` typedef the helper publishes.
let snd: SndArchive    = ctx.assets.load::<SndArchiveData>("char/kfm.snd");
```

The four shortcuts (`load_audio`, `load_image`, `load_ttf`, `load_binary`) are pre-registered loaders for common formats. `load_ttf` loads the font file (outlines/metrics) — text size is specified per-text-item at creation/mutation time, not at load time. `load::<T>` is the open-ended path: a game returns `SffLoader` from `Game::loaders()` once at startup and from then on every `assets.load::<SffArchiveData>("…sff")` runs that loader on the fetched bytes and yields a `Handle<SffArchiveData>` (typically aliased as `SffArchive`) — no engine changes needed. `load_indexed_image` does not exist as a shortcut because indexed pixel data has no universal file format (unlike audio, where WAV/OGG are standard). Game-specific archive parsers register a `Loader` (or fall back to `load_binary` and parse explicitly).

Each handle is a cheap `Clone`able `Arc`-wrapper around a state cell holding the loaded value:

```rust
enum AssetState<T> {
    Loading,                   // request submitted; bytes / parse pending
    Installing(PreparedPayload), // parsed payload waiting for subsystem install
    Ready(T),                  // value available; ready to use
    Failed(anyhow::Error),     // load / parse / install failed
}
```

Handles are typed: built-in `Sound`, `Image`, `Font`, `BinaryAsset` are aliases (or thin newtypes) over a generic `Handle<T>` that wraps the value. Custom asset types are defined as plain data structs marked with `impl Asset for MyData {}`; the framework then provides `Handle<MyData>` as the loadable handle type. (See §6 for the trait shapes.)

The game typically does not check the state — it just uses the handle:

- `ctx.audio.play(&punch, params)` on a pending (`Loading` / `Installing`) sound queues a voice that starts the moment the audio backend installs the payload. On a `Failed` sound it is a logged no-op.
- `ctx.renderer.create_sprite(SpriteSource::Image(bg.clone()), …)` on a pending image creates the sprite immediately; the renderer skips drawing it until the image is ready, then draws normally.

For cases where readiness needs to be observed explicitly (binary archives that must be parsed, screen-flow gates, progress bars), every loadable asset handle (built-in `Sound` / `Image` / `Font` / `BinaryAsset` plus any `Handle<T>` produced by a registered `Loader`) implements an `AssetHandle` trait. (Renderer-constructed handles — `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion` — are constructed directly in `Ready` and don't carry a load state, so they don't implement `AssetHandle`.)

```rust
pub trait AssetHandle: Clone + Send + Sync + 'static {
    fn is_ready(&self)   -> bool;
    fn is_loading(&self) -> bool; // true while Loading or Installing
    fn error(&self)      -> Option<&anyhow::Error>;
}
```

To borrow the loaded value of a generic `Handle<T>`, call `handle.get() -> Option<HandleGuard<'_, T>>` — `Some(&T)` when `Ready`, `None` when `Loading`, `Installing`, or `Failed`. Built-in aliases (`Sound`, `Image`, …) inherit `get()` automatically; the newtype wrappers (`BinaryAsset`) can add domain-specific methods on top — `BinaryAsset` exposes `take() -> anyhow::Result<StreamPayload>` so a parser can consume the bytes once ready. (See *Resource Lifetime* below for how this composes with refcounting.)

#### Non-blocking guarantee

`Game::frame(ctx)` never blocks on I/O or parsing. The framework only enqueues `LoadRequest`s on a queue the host runner drains; the worker fetches bytes and runs `Loader::load` off the game thread; engine subsystems install the parsed data into their own pending-upload queues, drained between frames by `Renderer::prepare()` and `Audio::prepare()`. From the game's perspective, the only observable effect is that handles remain pending until they flip to `Ready` (or `Failed`) some number of frames after the `load_*` call.

**Completion ordering is not guaranteed.** Once decoding is parallel on a worker pool, completions come back in whatever order the worker produces them. Game code that needs a fixed order should chain dependent loads through `LoadDeps::load` inside a parent loader, not assume submission order.

#### Host runner ↔ framework: load channels

Every `load_*` (and `load::<T>`) call enqueues a `LoadRequest` on a channel the host runner reads from once at startup. Completed loads come back on a paired channel. The host's job is uniform regardless of asset kind: take a path plus requested asset type, return a seekable byte stream; the framework picks the matching loader and runs it on whichever worker the host wired the channels to.

```rust
pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

pub type LoadRequestId = u64;

pub struct LoadRequest {
    pub id:         LoadRequestId,
    pub path:       String,
    pub asset_type: std::any::TypeId,
}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<PreparedPayload>,
}

/// Boxed `Send + Sync + 'static` value carrying the loader's `Output`.
/// Downcast inside `Assets` against the `asset_type` recorded on the
/// originating `LoadRequest`.
pub type PreparedPayload = Box<dyn std::any::Any + Send + Sync + 'static>;
```

Host-runner-facing seam on `Assets`:

```rust
impl Assets {
    /// Take ownership of the load channels. Called once at startup by the
    /// reference host runner. Subsequent calls return `None`. The returned
    /// `requests` receiver and `completions` sender are wired to whatever
    /// worker the host owns — thread pool, async task, web worker,
    /// synchronous loop.
    pub fn load_channels(&mut self) -> Option<LoadChannels>;

    /// `Send + Sync + Clone` view of the registered loaders, suitable for
    /// driving `Loader::load` from a worker thread.
    pub fn decoder_registry(&self) -> DecoderRegistry;
}

pub struct LoadChannels {
    pub requests:    LoadRequestRx,    // host pulls requests
    pub completions: CompletedLoadTx,  // host pushes completions
}
```

The reference host runners ship a worker that consumes `requests`, fetches bytes through the platform's I/O (filesystem, fetch, libretro VFS, asset bundle, …), runs `decoders.run(&path, asset_type, stream)` to invoke the matching `Loader::load` off the game thread, and pushes a `CompletedLoad` carrying the loader's typed output back through `completions`. The framework drains the completions channel between frames and binds each parsed result to the originating handle's state cell as `Installing(...)`; the matching subsystem's `prepare` step flips it to `Ready(...)` (or `Failed(...)` if the loader errored, no loader matched, or the active subsystem rejected the payload). Any voices / sprites already attached pick up immediately. **No `drain_load_requests` / `deliver_load` API on `Assets` — channels replace the per-frame method pair.**

For game authors who do not write a host runner, this entire mechanism is invisible: `engine::run!(MyGame)` and the reference host crates handle channel wiring, worker spawning, and completion drain.

**Where parsing lives.** `Loader::load` runs on the host runner's worker, not the game thread. On native that's a Rayon-style pool, so multiple loads parse in parallel. On wasm it's the JS event loop (cooperative). On libretro it's the same thread as `frame`, drained between calls. The game thread only ever runs `Renderer::prepare` / `Audio::prepare` between frames, which install already-parsed data into engine resources (GPU upload, audio backend install) — work that is cheap by construction.

**Streamed payloads** carry a `Read + Seek` stream so indexed archives (SFF, packed atlases) can extract individual entries without buffering the whole file in helper memory. A host runner that has only a buffer can wrap one in `std::io::Cursor<Vec<u8>>`. Hosts whose backing store is naturally non-seekable (e.g. a forward HTTP body) materialize to a buffer first.

**Web fallback for streaming.** A web host runner is free to satisfy the seekable contract by buffering the whole fetched file into a `Cursor<Vec<u8>>`. That works correctly for any archive size that fits in memory but is not memory-optimal for very large SFFs. A range-backed `ReadSeek` (HTTP `Range` requests, IndexedDB-cached chunks, etc.) can be added later without changing the contract — only the host runner's byte-fetch implementation changes.

**Send bounds.** Public types across the load pipeline are unconditionally `Send + 'static` so they can flow worker→main through channels; types that are also *shared* require `Sync` on top. The exact split (declared in §6):

- `Send + 'static` (one-shot transfer): `StreamPayload`.
- `Send + Sync + 'static` (shared state — loader registry, asset cells, payload boxes): `Loader`, `AssetHandle`, `PreparedPayload`, `Asset` (marker on loader output value types).
- `'static` only (host-runner-owned, never crosses threads from the framework's perspective): `AudioBackend`. Concrete impls may hold non-`Send` resources (e.g. `WebAudioBackend`'s `AudioContext` / `AudioBuffer` JS handles); the host runner is responsible for any cross-thread plumbing it needs around them (see *Audio Contract* below).

These bounds are honest because **the load pipeline only carries pure Rust data.** Loader payloads are decoded PCM, encoded byte buffers, parsed structs — nothing JS-side. Backend-native handles (a Web Audio `AudioBuffer`, a native FMOD handle, a GPU texture descriptor) live entirely inside the backend implementation, indexed by opaque `BackendSoundId` / GPU resource ids stored in subsystem-owned sidecars. Those JS/native handles never enter asset state cells. We therefore do **not** rely on wasm-bindgen's auto-impls for `Send + Sync` (`JsValue` is `!Send + !Sync` in modern wasm-bindgen).

These are *capability* bounds — they enable native worker pools without forcing any work to actually cross threads. The game thread is still single-threaded; the worker shape (real thread pool on native, `spawn_local` task on wasm, synchronous loop on libretro) is the host runner's choice. (If a future target opts into wasm shared-memory threads, the same bounds become real cross-thread requirements without an API change.)

#### Low-level escape hatches

For embedded assets, custom decoders, or in-memory generation, the consumer subsystems (`Renderer`, `Audio`) expose synchronous `create_*` constructors that take an already-prepared payload:

```rust
let img:  Image         = ctx.renderer.create_image(ImageData::Rgba8 { … })?;     // Ready
let idx:  IndexedImage  = ctx.renderer.create_indexed_image(indices, w, h)?;       // Ready
let snd:  Sound         = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;         // Ready (Pcm path)
let font: Font          = ctx.renderer.create_ttf_font(TtfFontDesc { reader })?;        // Ready
```

These cover three of the four `Assets::load_*` shortcuts (`load_audio` ↔ `create_sound`, `load_image` ↔ `create_image`, `load_ttf` ↔ `create_ttf_font`). `load_binary` has no `create_*` counterpart by design — its purpose is to ferry raw bytes in from outside the framework; if the bytes are already in memory, wrap them in a `Cursor<Vec<u8>>` and use them directly. These are the right primitives for tests, baked-in default assets, or `Loader` implementations that finish parsing inside `Loader::load`. Font size is not part of font loading or creation — it's specified per-text-item at `create_text` / `update_text` time.

**Renderer `create_*` always returns `Ready`** — GPU upload is effectively synchronous from the caller's view on every backend (WebGL, native GL, Vulkan, Metal). **`Audio::create_sound` returns `Ready` synchronously for `SoundPayload::Pcm` on every backend.** For other payloads see the readiness rule in *Audio Contract* below — the only authoritative readiness check is `Sound::is_ready()`.

### Game Construction

The reference host runner builds the game once at startup, after `Renderer` / `Audio` / `Assets` are constructed and `Game::loaders()` are registered. The game receives a fully-wired `FrameContext` and may submit initial loads from `Game::new`:

```rust
fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
    Ok(Self {
        boot_logo: ctx.assets.load_image("ui/boot_logo.png"),
        // …
    })
}
```

The `engine::run!(MyGame)` macro emits the platform shim that calls `Game::config()` → `Game::loaders()` → builds the runtime → `Game::new(&mut ctx)` → runs the frame loop. Game authors writing a custom host runner instead read these methods directly and drive the internal `HostAdapter` trait themselves (see *Appendix B*).

### Graphics Reset Rules

After the host runner receives a context reset:

1. Renderer rebuilds GPU objects from CPU mirrors internally.
2. `Game::on_graphics_reset(&mut ctx)` — gives the game a chance to reassert presentation if it kept any state that depends on the GL context outside the renderer's mirrors. Most games leave this empty.
3. Normal `frame(ctx)` resumes.

Game state is not affected by graphics reset — the framework does not touch `Game` state. CPU-side resource mirrors are owned by the renderer, so retained asset handles (`Image`, `Atlas`, `Font`, …) and ID-based items (`ItemId`, `LayerId`, …) stay valid across the reset.

If the platform permanently destroys the graphics context (app killed, EGL surface torn down), the host runner calls `HostAdapter::on_graphics_destroy` which drops internal GPU state. The game is not running after this point — no game notification is needed.

### Frame Pacing

The framework does **not** own pacing.

- Standalone host runners can run any pacing strategy (vsync, fixed-timestep accumulator, free-run) and call `frame(ctx)` accordingly.
- Libretro normally calls one `frame(ctx)` per `retro_run()`.
- `ctx.dt` is whatever the host runner reports as elapsed time since the previous `frame` call.

Game logic that wants a fixed-rate simulation can run its own accumulator inside `frame(ctx)` — that's a game concern, not a framework one.

### Threading

The game thread is single-threaded: `Renderer` and `Audio` are not `Send`/`Sync`-safe across threads, and `Game::frame` is invoked sequentially. Loaders run on the host runner's worker — a thread pool on native, a `spawn_local` task on wasm, a synchronous loop on libretro — so heavy parsing happens off the game thread by default. Audio output is host-runner-shaped: on standalone the host runner sets up a small `Send`-able mixer-state shim shared with the cpal callback thread; the cpal callback drains the shim, and `Audio::fill` (called from the game thread between frames on `CpuMixerBackend`) advances the shim. Libretro is push-style — the host runner calls `Audio::fill` inline in `retro_run` and submits the result via `audio_batch_cb` (no separate audio thread, no shim needed). Both arrangements are host-runner-internal; `Audio` itself stays single-threaded.

Host runner services communicate with the game only through `ctx` fields and the asset handles `Assets` returns. They never call into `Renderer`, `Audio`, or game state from another thread.

### Host Runner Services (Seams)

The reference host runners (`engine::native`, `engine::wasm`, `engine::libretro`) wire all of the seams below internally. Game authors only see `ctx`. The seams are documented for completeness and for anyone porting to a new platform (see *Appendix B*).

```rust
// Input sampling: the host runner implements the `InputSource` trait (see §6)
// and feeds the result to each frame as `ctx.input: &SampledInputs`.

// Audio backend: the host runner picks the platform-appropriate AudioBackend
// at startup and constructs Audio with it, e.g.
//   let audio = Audio::new(Box::new(CpuMixerBackend::new(config)))?;     // native / libretro / mobile
//   let audio = Audio::new(Box::new(WebAudioBackend::new(audio_ctx)?))?;  // wasm
// The game sees only `ctx.audio` with the same API regardless.

// Audio output (CpuMixerBackend only): the host runner drives `Audio::fill`
// according to the platform model.
//   - cpal on desktop: pull. The host runner sets up a Send-able
//     mixer-state shim shared with the cpal callback thread. The
//     game thread calls `Audio::fill(&mut buf)` between frames to
//     advance the shim's PCM ring; the cpal callback drains it.
//     `Audio` itself stays !Send.
//   - libretro: push. Each `retro_run`, the host runner calls
//     `Audio::fill(&mut buf)` itself and submits the result via
//     `audio_batch_cb(&buf, frames)`. Silence must still be submitted
//     when nothing is queued — required to advance the frontend's
//     audio clock.
// WebAudioBackend's fill is a no-op; output is driven by the browser's
// audio graph.

// Loaders: registered at startup from `Game::loaders()`. The framework ships
// defaults for PNG/JPEG/WAV/OGG/TTF/binary; the game adds more by returning them
// from `Game::loaders()`. Third-party crates publish loader impls for
// custom formats (SFF, SND, …).

// Load channels: the host runner reads `LoadChannels { requests, completions }`
// from `Assets::load_channels()` once at startup. Its worker drains
// `requests`, fetches bytes via the platform's I/O, runs `Loader::load`
// off the game thread, and pushes typed `CompletedLoad`s back through
// `completions`. The framework drains the completions channel between frames.

// Subsystem prepare: between frames the host runner calls `Renderer::prepare`
// and `Audio::prepare` to install parsed asset payloads into engine
// resources (GPU upload, audio backend install). Cheap by construction.
```

A host runner implements input sampling, picks an `AudioBackend`, plumbs the platform's audio output to `Audio::fill` (directly inside `retro_run` on libretro; through a `Send`-able shim shared with the cpal callback thread on standalone), wires `LoadChannels` to its worker, and runs the per-frame sequence: `Renderer::prepare` → `Audio::prepare` → `Game::frame` → `Renderer::render`. Game code communicates with the host runner only through `ctx` fields and the asset handles returned by `ctx.assets.load_*` / `ctx.assets.load::<T>` calls — it never touches `LoadRequest`, `CompletedLoad`, `Loader`, or any `AudioBackend` type directly. There is no separate `Filesystem` trait in the public framework API.

### Resource Lifetime

The framework **does not** model screen scopes, asset bundles, or "rooms." Lifetime management is split by resource kind:

- **Asset handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`) are refcounted. `Clone` is cheap; the framework keeps the underlying asset alive until the last clone is dropped *and* nothing inside the framework still references it (active sprite, pending atlas membership, in-flight playback). There is no `destroy_image`, no `destroy_sound`. The asset frees itself when no one needs it.
- **Items, layers, and groups** (`ItemId`, `LayerId`, `AudioGroupId`) are ID-based with explicit `destroy_*` and cascading + idempotent semantics. They model retained per-frame state (a sprite slot in a layer, a voice grouping for batch-stop) rather than reusable assets.
- **`PlaybackHandle`** is an event-scope handle for an active voice, not a resource — `stop` on a finished or unknown handle is a no-op; `set_params` on a finished handle is a no-op, but on an unknown handle returns `Err(StaleHandle)`.

**Rules:**

1. **Asset handles are immortal while in use.** As long as some `Image`/`Sound`/etc. clone is alive (in game state, in a sprite, in an atlas, in a playing voice), the framework keeps the bytes / GPU object live. Drop the last clone and the asset is freed at the end of the frame.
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
5. **Asset handles never go stale.** A `Sound` clone is always usable: `play()` on it succeeds whether it is still pending (`Loading` / `Installing`), `Ready`, or `Failed` (with the queued / playing / no-op semantics described in *Audio Contract*). There is no `StaleHandle` variant for asset kinds.
6. **Sharing assets across screens is free.** Two layers can hold sprites whose `SpriteSource` clones the same `Image`. The image stays alive as long as either layer's items reference it. Tearing down one layer drops only that layer's clones; the image survives if the other layer still holds it.

This keeps the framework minimal while letting the M.U.G.E.N layer build whatever screen / scope policy it wants on top — without manual reference-counting bookkeeping for shared assets.

### Screen Lifecycle (Game Layer Only — Not in Core)

The core framework does **not** include a `Screen` trait.

**Reason:** Most games manage their own screen/state stack inside their `Game` impl. Adding a formal `Screen` abstraction makes the framework more complex without adding enough value for everyone.

**Simpler model (recommended):**
- Your `Game` impl owns a state machine (current screen/state).
- Inside `frame(ctx)`, you delegate to the current state — both for advancing simulation and for updating the renderer.

If a game wants a reusable screen stack, it can implement one **on top** of the core `Game` trait (as a separate crate or module). The cascading-destroy rule above makes per-screen layers a clean teardown unit.

### Audio Contract

Audio uses a retained, direct-call model with refcounted `Sound` handles. The game loads sounds via `ctx.assets.load_audio(path)` (or builds them from an in-memory `SoundPayload` via `ctx.audio.create_sound(payload)`), plays them, and optionally stops them — all by calling methods on `ctx.audio` inside `frame`. Game code sees a single uniform API regardless of platform; the actual mixing / playback / decode is owned by an `AudioBackend` chosen by the host runner at startup.

**Audio backend is host-runner-side.** `Audio` is constructed off-frame as `Audio::new(Box::new(SomeBackend::new(...)))`. Game code never imports a concrete backend, never reads `AudioConfig`, and never branches on the platform. Two reference backends ship:

- **`CpuMixerBackend`** — software mixer in framework Rust code. Accepts `SoundPayload::Pcm` only. Output is host-runner driven via `Audio::fill`: on standalone the host runner advances a `Send`-able shim from the game thread between frames and the cpal callback drains it; the libretro host runner calls `Audio::fill` from inside `retro_run` and pushes the buffer via `audio_batch_cb`. Default for native / libretro / mobile.
- **`WebAudioBackend`** — bridge to the browser's Web Audio graph. Accepts `SoundPayload::Pcm` (uploaded to an `AudioBuffer` synchronously) and `SoundPayload::Encoded` (decoded via `AudioContext.decodeAudioData` — asynchronous; the resulting `AudioBuffer` is stored backend-internally and the `Sound` flips to `Ready` when `poll_installs` reports completion). `Audio::fill` is a no-op — the browser owns output. Default for wasm.

A third party can write an `AudioBackend` for a target the framework hasn't seen yet (FMOD, Wwise, AAudio direct, …) and game code doesn't change.

**`AudioConfig` is host-runner-facing:**

```rust
#[derive(Default)]
pub struct AudioConfig {
    pub sample_rate: u32,   // PCM output rate, e.g. 48_000
    pub channels:    u16,   // 2 = stereo
}
```

`AudioConfig` describes the software-mixer output format. `CpuMixerBackend::new(config)` consumes it; graph-based backends like `WebAudioBackend` ignore it (the browser controls output rate). The framework does not assume a tick rate; on `CpuMixerBackend` the host runner decides how often `Audio::fill` is called (each `retro_run` on libretro; once per game-thread frame to refill the cpal shim on standalone) and how many samples are produced per call.

**`SoundPayload` and the loader/backend axis.** `Audio::create_sound` takes a `SoundPayload`:

```rust
#[derive(Clone)]
pub enum SoundPayload {
    /// Pre-decoded interleaved PCM. Accepted by every backend; installs synchronously.
    Pcm(DecodedPcm),
    /// Encoded bytes; the active backend decodes on install.
    /// `mime` is a hint (e.g. "audio/wav", "audio/ogg") — backends may sniff bytes.
    /// Some backends decode synchronously (CpuMixerBackend doesn't accept Encoded
    /// at all and rejects it); some decode asynchronously (WebAudioBackend uses
    /// `decodeAudioData`). See the readiness invariant below.
    Encoded { bytes: Vec<u8>, mime: &'static str },
}
```

`SoundPayload::Pcm` is the universal variant — every backend installs it synchronously, and the resulting `Sound` is `Ready` immediately. `SoundPayload::Encoded` exists so a registered loader can skip a redundant decode when the active backend can do better natively (e.g. on wasm, hand encoded bytes straight to `decodeAudioData` instead of decoding to PCM in Rust). Game code that uses the in-memory escape hatch (test fixtures, baked-in SFX) typically passes `SoundPayload::Pcm`; `Encoded` is mostly produced inside `Loader::load`. If the active backend rejects the variant (e.g. `CpuMixerBackend` rejecting `Encoded`), `create_sound` returns `Err` synchronously; if the variant is accepted but install is async, the `Sound` starts in `Loading` and flips to `Ready` once `Audio::prepare` drains the backend's `poll_installs`.

**No `SoundPayload::Backend` variant.** Backend-native handles (e.g. a Web Audio `AudioBuffer` ref) live entirely inside the backend's private state, indexed by `BackendSoundId`. They are never embedded in `SoundPayload`, never carried across `PreparedPayload`, and never appear in framework-owned asset cells. This keeps the load pipeline pure Rust end-to-end.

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
// Pcm: returns Ready synchronously. Encoded: per-backend (see Readiness invariant).
let beep: Sound = ctx.audio.create_sound(SoundPayload::Pcm(decoded_pcm))?;

// Voice grouping for batch-stop is still ID-based.
let p1_voice: AudioGroupId = ctx.audio.create_group()?;

// Play. Works on any handle state — see "Play-on-loading" below.
let handle: PlaybackHandle = ctx.audio.play(&punch, PlayParams {
    volume: 1.0, group: Some(p1_voice), ..Default::default()
});

// Adjust / stop a single voice.
ctx.audio.set_params(handle, new_params)?;
ctx.audio.stop(handle);

// Batch-stop every active voice in a group.
ctx.audio.stop_group(p1_voice)?;

// Group destroy: stops members and invalidates the group ID.
ctx.audio.destroy_group(p1_voice)?;   // idempotent
```

There is **no `destroy_sound`**. The `Sound` handle frees itself when (a) no clones remain in game state, (b) no active voices are playing it, and (c) no pending-play queue references it.

#### Play-on-loading semantics

`audio.play(&sound, params)` always succeeds and returns a `PlaybackHandle`. The voice's behavior depends on the sound's state at the moment of the call:

| State at `play()`        | Voice behavior                                                                  |
|--------------------------|---------------------------------------------------------------------------------|
| `Ready`                  | Voice starts producing audio on the next mix block (or the next browser graph tick on `WebAudioBackend`). |
| `Loading` / `Installing` | Voice is queued. The voice starts once `is_ready()` flips — i.e. once fetch + parse/decode + backend install have all finished (one `prepare` tick for synchronous-install paths; possibly several for async). The handle is valid throughout. |
| `Failed(err)`            | Voice is a no-op (silent, finishes immediately). Diagnostic available via `Sound::error()`. |

`stop` / `set_params` are accepted at any state. A `stop()` on a queued voice cancels it before it ever produces audio.

`PlaybackHandle`s are allocated by the framework on every `play()`. Once a voice has finished (naturally, via `stop`, or because the sound failed to load), `stop` on its handle is a no-op and `set_params` returns `Ok(())`.

#### Readiness invariant

`Sound::is_ready()` returns `true` **iff fetch + parse/decode + active-backend install are all complete.** `play()` itself never decodes and never installs — those happen during the load pipeline (worker → `Audio::prepare`). A `play()` on a not-yet-ready sound queues a voice; the queued voice starts once readiness flips. **`Sound::is_ready()` is the only authoritative readiness check.**

Install behavior depends on the payload and the active backend:

- **`Pcm` installs synchronously on every backend.** `Sound::is_ready()` is `true` immediately after `create_sound(Pcm)` returns, and within one `Audio::prepare` tick after a loaded sound's payload reaches the backend.
- **Other payloads install according to the active backend:**
  - Unsupported payloads fail immediately (`create_sound` returns `Err`; loaded sounds resolve to `Failed`).
  - Synchronously supported payloads return `Ready` on the same `prepare` tick.
  - Async-supported payloads return `Loading` and become `Ready` through `Audio::prepare` — possibly across multiple ticks until the backend's `poll_installs` reports completion.

This rule is future-proof: it does not tie readiness semantics to specific backend names. From the game's perspective the multi-tick async install is invisible — the loading screen runs a few extra frames.

#### Strict-mode note (compatibility-critical games)

The play-on-loading convenience above is appropriate for casual SFX, ambient audio, and background music — anywhere a missed first frame is not a correctness bug. **It is not appropriate for games whose timing fidelity matters** (fighting games, rhythm games, anything driving simulation off audio events). Strict/compat games must:

1. Submit all audio loads up front, before gameplay can emit playback calls.
2. Gate gameplay on `Sound::is_ready()` for every required `Sound` before any in-game `play()` call is allowed.

See *Appendix A.7* for the M.U.G.E.N enforcement of this rule.

#### Mixing flow

```text
Game        (inside frame)    → ctx.assets.load_audio / ctx.audio.create_sound / play / stop / set_params / …
Host worker (off thread)      → fetch bytes; Loader::load(stream, &deps) → SoundData (wrapping SoundPayload)
Host runner (between frames)  → audio.prepare()                 (advances pending installs in active backend; queued voices unblock as installs complete)
Host runner (audio output)    → audio.fill(&mut [i16])          (CpuMixerBackend only; called from the game thread to advance a Send shim drained by the cpal callback on standalone, called inside retro_run + pushed via audio_batch_cb on libretro; no-op on WebAudioBackend)
```

`Audio::fill` delegates to the active backend. Software-mixer backends (`CpuMixerBackend`) produce interleaved PCM into the buffer; graph-based backends (`WebAudioBackend`) leave it empty since the browser handles output through its own audio graph. Mixing is independent of frame pacing — frame jitter or skipped frames don't cause audio glitches.

**Streamed BGM is not in scope.** Sounds are played fully held in memory (PCM or encoded blob, depending on what the loader produced). Streaming-from-disk decoders can be added later as a separate audio path without changing the existing `Sound` / `Audio` contract.

### Error Handling

`anyhow::Error` everywhere for rich error context and easy `?` propagation. The framework defines a few well-known concrete errors (using `thiserror`) that callers can downcast and pattern-match on without parsing strings:

- `StaleHandle { kind: HandleKind, id: u64 }` — using a destroyed/unknown ID in a non-idempotent operation. Only ID-based handles can stale: `Layer`, `Item`, `AudioGroup`, `Playback`. Asset handles (`Sound`, `Image`, …) cannot stale by construction.
- `LoadFailed { id: LoadRequestId, source: anyhow::Error }` — host runner could not fulfill a load, no loader was registered for the path's extension, the loader errored, or the active audio backend rejected the produced `SoundPayload`. Surfaces as `Failed(LoadFailed)` on the asset handle's state cell, queryable via `<Handle>::error()`.

All other errors propagate as `anyhow::Error`.

### Libretro Integration (Hidden from Game Code)

The primary public API for libretro targets is the same `engine::run!(MyGame)` macro used on every other platform. Building with the `libretro` cargo feature emits the C-ABI exports the libretro frontend expects:

```rust
engine::run!(MyGame);   // expands to libretro `retro_*` exports under feature = "libretro"
```

The reference libretro host runner:
- Converts libretro input into `SampledInputs`
- Constructs `Audio::new(Box::new(CpuMixerBackend::new(config)))` and registers default loaders (PNG/JPEG via `image`, WAV/OGG via `hound`/`lewton`, TTF via `fontdue`/`rusttype`, raw bytes → `BinaryAsset`)
- Wires `Assets::load_channels()` to a per-tick worker that drains requests, fetches bytes via libretro VFS, runs `Loader::load`, and pushes typed completions back
- Calls `Renderer::prepare` and `Audio::prepare` between frames so installs land before the next `frame(ctx)`
- Calls `Audio::fill(&mut buf)` once per `retro_run` and submits the buffer via `audio_batch_cb(&buf, frames)`, even when nothing audible is queued (silence advances the frontend's audio clock — skipping submission causes pacing drift)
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
7. **Clean extension points** — Game-specific features (parallax DSLs, tiled backgrounds, mesh skew, dynamic palettes, .snd archives) are easy to add on top without polluting the core. New file formats plug in via `Game::loaders()` (or `Assets::register_loader<L>` for custom host runners); new audio targets plug in via custom `AudioBackend` impls — both are host-runner-facing seams that leave game code untouched.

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

`SpriteSource` owns a clone of the asset handle. The sprite keeps the source alive as long as the sprite exists; destroying the sprite (or its layer) drops the clone, which may free the asset if nothing else references it. Drawing a sprite whose source is still `Loading` produces nothing for that frame; once the bytes arrive the sprite draws normally with no further action by the game.

### 3.5 Viewport & Coordinate Handling

**The renderer owns one singleton output `Viewport` configured at construction time. Coordinate math is NOT part of the renderer.**

| Component              | Responsibility |
|------------------------|----------------|
| **Renderer**           | One singleton `Viewport` + `Layer`s + `Transform2D` + items (sprites, meshes, text) |
| **Game Helper Layer**  | All coordinate conversion (authored spaces, camera, parallax, width-based scaling, etc.) |

This is the same model Godot's `RenderingServer` follows. It keeps the renderer fully generic.

The viewport is fixed at renderer construction (host-side) — game code never resizes or recreates it. To request a different output size, emit `HostEffect::RequestOutputSize`; the host runner reconstructs `Renderer` if it needs to.

```rust
// Host-side construction (the host runner does this; game code never sees it):
//
//     let renderer = Renderer::new(RendererConfig {
//         viewport: ViewportConfig {
//             size:       (1280, 720),
//             projection: Projection::PixelPerfect, // or Letterbox, etc.
//         },
//         // ... backend-specific fields ...
//     })?;

// Game side: layers + transforms only.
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
    string:    "Score: 999".to_string(),
    font:      font.clone(),
    font_size: 24,
    options:   TextOptions::default(),
    layer:     hud_layer,
    z:         0,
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
let hud: Font = ctx.assets.load_ttf("hud.ttf");
```

`load_ttf(path)` returns a refcounted `Font` handle immediately (font outlines/metrics, no size baked in). Text items built from it render nothing while the bytes are still in flight; they pop into view once the file lands. Font size is specified per-text-item at `create_text` / `update_text` time.

#### TTF — low-level create (in-memory bytes)

```rust
// `ttf_reader` is a `Box<dyn ReadSeek + ...>` you already have in hand
let font: Font = ctx.renderer.create_ttf_font(TtfFontDesc {
    reader: ttf_reader,
})?;
```

#### Bitmap fonts (built up front with a descriptor)

Bitmap fonts use the same Image/Atlas system as everything else. Build a `BitmapFontDesc` value (height, ascent, glyphs), then pass it to `create_bitmap_font` to get a `Font` handle. Mutations afterward go through `update_bitmap_font`, following the same typed-mutation pattern as other renderer operations.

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
    string:    "Score: 999".to_string(),
    font:      hud.clone(),
    font_size: 24,
    options:   TextOptions { align: Align::Left, ..Default::default() },
    layer:     hud_layer,
    z:         0,
    ..Default::default()
})?;

// Cheap update — reuses the glyph cache
let mut m = TextMutation::new(text_item);
m.set_text("K.O.");
renderer.update_text(text_item, m)?;
```

Font size is a per-text-item property, not a font-level property. The same `Font` handle can be shared across text items at different sizes. For TTF, glyphs are rasterized on demand at the requested size and cached in a texture atlas. For bitmap fonts, glyphs reference existing `AtlasRegion` clones (or full `Image` clones) and `font_size` controls scaling. Most text draws in a single batch.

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

If the sound's bytes haven't arrived yet, the voice is queued and starts the moment the backend installs the payload. You don't need to gate playback on a "ready" flag for typical SFX — the queueing happens for free. (See *Audio Contract* for the full state table. **Strict-mode games** — fighting/rhythm — must instead preload and gate on `Sound::is_ready()`; see *Audio Contract → Strict-mode note* and *Appendix A.7*.)

```rust
// Stop one instance
ctx.audio.stop(handle);

// Stop everything in a group (e.g. character KO'd, silence its voice channel)
ctx.audio.stop_group(p1_voice)?;
```

If you already have decoded PCM in memory (test fixtures, baked-in sound effects), use `create_sound`:

```rust
let beep: Sound = ctx.audio.create_sound(SoundPayload::Pcm(decoded_pcm))?;
```

`SoundPayload` has one other variant (`Encoded { bytes, mime }`) accepted by some backends — but it's mostly produced inside `Loader::load`. Game code that uses the in-memory escape hatch typically passes `SoundPayload::Pcm`, which every backend accepts and installs synchronously (the returned `Sound` is `Ready` immediately).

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
self.menu_logo = None;          // drop the Image clone the game held
                                // — frees the GPU texture once no sprite/atlas still references it
```

Sharing an atlas across two screens is free: each screen's items hold their own `AtlasRegion` clones, the parent `Atlas` survives until both screens have torn down.

---

## 4. End-to-End Example

A complete game lives in one source file. The `engine::run!` macro emits the right entry point per target — no `#[cfg(target_arch = "...")]` blocks in user code.

```rust
// src/lib.rs — the whole game

use engine::prelude::*;
use mugen_formats::{SffLoader, SndLoader, AirLoader, DefLoader};

pub struct MugenGame {
    state: GameState,
}

enum GameState {
    Boot,
    TitleScreen { bg: Image, theme: Sound, theme_started: bool },
    Loading { p1: PendingChar, p2: PendingChar },
    Fight(Fight),
}

#[derive(Clone)]
struct PendingChar {
    sff: SffArchive,
    snd: SndArchive,
    air: AirScript,
}
impl PendingChar {
    fn is_ready(&self) -> bool {
        self.sff.is_ready() && self.snd.is_ready() && self.air.is_ready()
    }
}

impl Game for MugenGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "MUGEN-rs",
            internal_resolution: (320, 240),
            audio: AudioConfig { sample_rate: 48_000, channels: 2 },
        }
    }

    fn loaders() -> Vec<BoxedLoader> {
        vec![
            BoxedLoader::new(SffLoader),
            BoxedLoader::new(SndLoader),
            BoxedLoader::new(AirLoader),
            BoxedLoader::new(DefLoader),
        ]
    }

    fn new(_ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self { state: GameState::Boot })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match &mut self.state {
            GameState::Boot => {
                self.state = GameState::TitleScreen {
                    bg:            ctx.assets.load_image("ui/title.png"),
                    theme:         ctx.assets.load_audio("ui/title.ogg"),
                    theme_started: false,
                };
            }
            GameState::TitleScreen { theme, theme_started, .. } => {
                if theme.is_ready() && !*theme_started {
                    ctx.audio.play(theme, PlayParams::default());
                    *theme_started = true;
                }
                if ctx.input.system.start_pressed() {
                    self.state = GameState::Loading {
                        p1: load_char(ctx, "kfm"),
                        p2: load_char(ctx, "kfm"),
                    };
                }
            }
            GameState::Loading { p1, p2 } => {
                if p1.is_ready() && p2.is_ready() {
                    self.state = GameState::Fight(Fight::start(ctx, p1.clone(), p2.clone()));
                }
            }
            GameState::Fight(fight) => fight.tick(ctx),
        }
        Ok(())
    }
}

fn load_char(ctx: &mut FrameContext<'_>, slug: &str) -> PendingChar {
    let dir = format!("char/{slug}");
    PendingChar {
        // The aliases on the right are Handle<T> typedefs from `mugen_formats`:
        //   pub type SffArchive = Handle<SffArchiveData>; etc.
        sff: ctx.assets.load::<SffArchiveData>(&format!("{dir}/{slug}.sff")),
        snd: ctx.assets.load::<SndArchiveData>(&format!("{dir}/{slug}.snd")),
        air: ctx.assets.load::<AirScriptData> (&format!("{dir}/{slug}.air")),
    }
}

engine::run!(MugenGame);
```

**What lives where:**

| Concern | Location |
|---|---|
| Game logic | `MugenGame::frame` |
| Game-specific loaders | `Game::loaders()` |
| Resolution / window title / audio config | `Game::config()` |
| Window creation, GL context, swap chain | `engine::native::run` (and platform peers) |
| Audio backend selection (`CpuMixerBackend` / `WebAudioBackend` / …) | reference host runner |
| Thread pool, `LoadChannels` wiring, decoder registry, worker loop | reference host runner |
| Per-frame `Renderer::prepare` / `Audio::prepare` calls | reference host runner |
| Input mapping (gamepad → `SampledInputs`) | reference host runner |
| Per-loader `load` and dependent loads | the loader crate (`mugen-formats`, third party, …) |
| `is_ready()` polling, sprite/voice queueing, refcounted lifecycle | framework internals |

**Per-target packaging.** Cargo builds the right artifact:

- `cargo run -p my-game` → native binary (`engine::run!` expands to `fn main()`).
- `wasm-pack build --target web` → wasm bundle (`engine::run!` expands to `#[wasm_bindgen(start)]`).
- `cargo build --features libretro --crate-type cdylib` → libretro core (`engine::run!` expands to the C-ABI exports).

The `MugenGame` source file does not change between targets. Reference host runners do all the platform-specific work behind the macro; custom host runners (porting to a new platform) live outside this section — see *Appendix B*.

---

## 5. Summary — What the Team Should Review

**Current state (ready for feedback):**

- ✅ **`Game` trait + `engine::run!(MyGame)` macro** as the public contract. Game authors implement `config()`, `loaders()`, `new()`, `frame()` (+ optional `on_graphics_reset`); the macro emits the right entry shape per target. Reference host runners (`engine::native`, `engine::wasm`, `engine::libretro`) wrap the game behind an internal `HostAdapter` trait so the same source compiles on every platform.
- ✅ Single per-frame callback: `Game::frame(ctx)` plus `on_graphics_reset(ctx)` for context-loss recovery. No fixed-tick / sync split, no save-state contract — those are game-side concerns.
- ✅ **`frame(ctx)` never blocks on I/O or parsing.** Loading is asynchronous from the game thread; loaders run on the host runner's worker (thread pool on native, async task on wasm, synchronous loop on libretro); engine subsystems install parsed data via `Renderer::prepare` / `Audio::prepare` between frames. Completion ordering is not guaranteed — chain dependent loads through `LoadDeps::load`.
- ✅ **Three-subsystem split: `Assets` / `Renderer` / `Audio`.** Assets owns all I/O + the loader registry; Renderer owns the runtime graph + synchronous in-memory constructors (`create_image`, `create_indexed_image`, `create_ttf_font`, `create_bitmap_font`) + GPU-upload prepare; Audio owns the playback API surface, delegates mixing/decoding to a host-runner-selected `AudioBackend`, and runs backend-install prepare. Adding a new asset kind only touches `Assets`.
- ✅ **Submit-and-forget loading:** `ctx.assets.load_audio(path) -> Sound`, `ctx.assets.load_image(path) -> Image`, `ctx.assets.load_ttf(path) -> Font`, `ctx.assets.load_binary(path) -> BinaryAsset`, `ctx.assets.load::<T>(path) -> Handle<T>` (generic dispatch via the loader registry). Returns refcounted handles synchronously; bytes / parse / install complete asynchronously. Font size is not a load parameter — it's specified per-text-item at creation/mutation time. The game never sees `LoadRequest` / `CompletedLoad` / `Loader` / `AudioBackend` directly — those are host-runner-facing seams.
- ✅ **Channels at construction, not method pairs.** `Assets::load_channels()` returns a `LoadChannels { requests, completions }` pair the host runner wires to its worker once at startup. The frame loop carries no per-frame `drain` / `deliver` ceremony.
- ✅ **Single-method `Loader` trait.** `fn load(&self, stream, &LoadDeps) -> Result<Self::Output>`. Loaders parse only; `LoadDeps` lets them enqueue dependent loads. Engine subsystems own install (GPU upload, audio backend install) via `Renderer::prepare` / `Audio::prepare`. Game authors register loaders by returning them from `Game::loaders()`; built-in loaders for PNG/JPEG/WAV/OGG/TTF/binary are pre-registered.
- ✅ **Asset handles are refcounted** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`, `AtlasRegion`, `Font`, `BinaryAsset`); cheap `Clone`, drop frees when no clone / sprite / voice still references the asset. No `destroy_image` / `destroy_sound`.
- ✅ Items / layers / groups (`ItemId`, `LayerId`, `AudioGroupId`) remain ID-based with explicit cascading + idempotent destroy. Stale IDs return `Err(StaleHandle)`.
- ✅ Retained-mode renderer with typed mutation methods (batching is internal). Resources can be created and used in the same `frame(ctx)` — sprites built on a `Loading` image render nothing until bytes arrive, then draw normally.
- ✅ Unified sprite item API: RGBA images, atlas regions, and palette variants all draw through `SpriteSource` (which carries an asset-handle clone).
- ✅ Safe graphics reset handling (IDs / handles survive; GPU objects rebuilt from CPU mirrors on demand).
- ✅ Deterministic ordering: `(layer.priority, item.z, insertion_order)`.
- ✅ Singleton output viewport set at construction; layers/z handle compositing.
- ✅ Direct-call audio API: `audio.play(&sound, params)` / `audio.stop(handle)` / `audio.set_params`; same surface on every platform. **Play-on-loading semantics:** `play()` on a not-yet-installed `Sound` queues a voice that starts the moment `Audio::prepare` installs the payload into the active backend.
- ✅ **Pluggable audio backend (host-runner-side).** `AudioBackend` trait + two reference impls: `CpuMixerBackend` (software mix, drives `Audio::fill`; native + libretro + mobile; consumes `SoundPayload::Pcm` only) and `WebAudioBackend` (Web Audio bridge, accepts `Pcm` synchronously and `Encoded` asynchronously via `decodeAudioData`; wasm). Game code never imports a backend type — write once, run everywhere is preserved by host-runner-side selection. `Audio::create_sound(SoundPayload)` accepts `Pcm` (universal, synchronous Ready) and `Encoded { bytes, mime }` (per-backend support; may install asynchronously and start in `Loading`). Backend-native handles never appear in framework types — they live inside the backend, indexed by `BackendSoundId`. The framework still has no `AudioFormat` enum; what's available is what the host registered.
- ✅ Seekable streaming via `StreamPayload` (`Box<dyn ReadSeek + Send + 'static>`) for the host → framework hop. Send/Sync bounds across the load pipeline are unconditional across all targets (Send for one-shot transfer types; Send+Sync for shared types — see §6 for the split). They enable native multi-threading; on wasm they're trivially satisfied because the pipeline only carries pure Rust data — JS-side state lives inside backend implementations, never inside framework-owned types. Web hosts may buffer the whole file initially; range-backed readers are a later optimization that does not change the contract.
- ✅ Streamed BGM not in scope (sounds held fully in memory; payload kind depends on the loader's output).
- ✅ `TaskRequest` (general async work) not in scope — only file loading via `LoadRequest` / `CompletedLoad` (host-runner-facing).
- ✅ All game-specific logic (coordinate systems, camera, parallax, HUD, asset formats, .snd archives, blend DSL, save-state if needed) lives in helper layers / game code (see Appendix A for M.U.G.E.N).
- ✅ Canonical vocabulary: *framework* / *game* (the user's `Game` impl) / *host runner* (reference platform shim) / *HostAdapter* (internal trait the host runner drives).

**Open questions for the team:**
- Is the `Game` trait scope correct (thin enough)?
- Are the renderer mutation commands sufficient?
- Should we bring back a minimal `TaskRequest` system later?
- Any missing convenience helpers?

Please review and give feedback. We can refine before moving to implementation.

---

## 6. Public API Signatures (Draft)

All APIs use `anyhow::Result` for errors. Concrete error types like `StaleHandle` and `LoadFailed` derive `thiserror::Error` and can be downcast from `anyhow::Error`.

### Core `Game` trait

```rust
pub trait Game: Sized + 'static {
    fn config()  -> GameConfig                         { GameConfig::default() }
    fn loaders() -> Vec<BoxedLoader>                   { Vec::new() }
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self>;
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct GameConfig {
    pub title:               &'static str,
    pub internal_resolution: (u32, u32),
    pub audio:               AudioConfig,
}

/// Type-erased loader, produced by `BoxedLoader::new(MyLoader)`.
/// `Game::loaders()` returns a `Vec<BoxedLoader>` so multiple `Output`
/// types can live in one collection.
pub struct BoxedLoader { /* type-erased Loader + recorded TypeId */ }
impl BoxedLoader {
    pub fn new<L: Loader>(loader: L) -> Self;
}
```

#### Entry macro

```rust
engine::run!(MyGame);
```

Expands per target:

| Target           | Expansion                                                     |
|------------------|---------------------------------------------------------------|
| native (default) | `fn main() -> anyhow::Result<()> { engine::native::run::<MyGame>() }` |
| wasm32           | `#[wasm_bindgen(start)] pub fn __engine_start() { engine::wasm::run::<MyGame>().unwrap() }` |
| `feature = "libretro"` | The libretro C-ABI exports (`retro_init`, `retro_run`, …) routed through `engine::libretro::run::<MyGame>()` |

#### Internal `HostAdapter` trait (custom host runners)

```rust
/// Implemented by reference host runners; not by game authors. A custom
/// host runner reads `Game::config()` and `Game::loaders()`, builds the
/// runtime, and drives this trait once per platform tick.
pub trait HostAdapter {
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;
    /// Called when the platform permanently destroys the graphics context
    /// (app killed, EGL surface torn down). The impl drops internal GPU
    /// state without game notification — the game is not running after this.
    fn on_graphics_destroy(&mut self);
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

The framework splits the asset model into two pieces: a **value type** (the parsed data a loader produces) and a **handle** (the cheap `Clone`able refcounted reference game code holds).

```rust
/// Marker trait for value types produced by a `Loader` and wrapped in
/// `Handle<T>`. No methods — just a bound. Custom asset authors define a
/// data struct and add `impl Asset for MyData {}`.
pub trait Asset: Send + Sync + 'static {}

/// Common shape exposed by every asset handle.
pub trait AssetHandle: Clone + Send + Sync + 'static {
    fn is_ready(&self)   -> bool;
    fn is_loading(&self) -> bool; // true while Loading or Installing
    fn error(&self)      -> Option<&anyhow::Error>;
}

/// Generic refcounted handle wrapping the loaded value `T`. Internally:
/// `Arc<RwLock<AssetState<T>>>`. Cheap `Clone`. The asset frees when the
/// last clone is dropped *and* nothing inside the framework still
/// references it (sprite source, atlas membership, in-flight playback).
pub struct Handle<T: Asset> { /* Arc<…> */ }
impl<T: Asset> Clone        for Handle<T> { /* … */ }
impl<T: Asset> AssetHandle  for Handle<T> { /* … */ }
impl<T: Asset> Handle<T> {
    /// Borrow the loaded value, or `None` if the handle is `Loading`,
    /// `Installing`, or `Failed`. Returns a guard that releases the
    /// underlying lock on drop.
    pub fn get(&self) -> Option<HandleGuard<'_, T>>;
}

/// Built-in value types — the pure Rust payloads that live inside the
/// matching `Handle<…>`. The state cell flips to `Ready` only once the value
/// is fully usable: decode complete *and* the relevant engine subsystem has
/// finished its install (GPU upload for images/fonts, backend install for
/// sounds). Backend-native handles and GPU ids are stored in subsystem-owned
/// sidecars keyed by the asset handle; they never appear in these payload
/// values or in `PreparedPayload`.
pub struct SoundData { /* wraps the decoded or encoded SoundPayload */ }
                                 impl Asset for SoundData       {}
pub enum   ImageData { /* Rgba8, A8 — see §3.1 for variants */ }
                                 impl Asset for ImageData       {}
pub struct FontData;             impl Asset for FontData        {}
pub struct BinaryAssetData;      impl Asset for BinaryAssetData {}

/// Built-in handle aliases. Game code uses these names; they're typedefs
/// over `Handle<…Data>` (or thin newtypes when extra methods are needed).
pub type Sound       = Handle<SoundData>;
pub type Image       = Handle<ImageData>;
pub type Font        = Handle<FontData>;

/// `BinaryAsset` is a thin newtype because it adds the `take()` method.
pub struct BinaryAsset(Handle<BinaryAssetData>);
impl AssetHandle for BinaryAsset { /* delegates to inner */ }
impl BinaryAsset {
    /// Consume the seekable bytes once `Ready`. The first successful
    /// `take` empties the shared state cell; subsequent calls — on this
    /// clone or any sibling — return `Err`.
    pub fn take(&mut self) -> anyhow::Result<StreamPayload>;
}

/// Renderer-constructed refcounted handles. Not loadable (no `Loader`
/// produces them); produced by `Renderer::create_*` or by helper crates
/// that parse archives. They carry the same refcounted `Clone` shape as
/// loadable handles but don't go through the load pipeline, so there's no
/// `is_loading` state to report — they're constructed directly in `Ready`.
#[derive(Clone)] pub struct IndexedImage   { /* Arc<…> */ }
#[derive(Clone)] pub struct PaletteVariant { /* Arc<…> */ }
#[derive(Clone)] pub struct Atlas          { /* Arc<…> */ }
#[derive(Clone)] pub struct AtlasRegion    { /* Arc<Atlas-clone + region index> */ }

/// ID-based, retained graphics / runtime state (not assets).
pub type LayerId      = u64;
pub type ItemId       = u64;
pub type AudioGroupId = u64;

/// Event-scope handle for an active voice — not a resource.
pub type PlaybackHandle = u64;
```

**The split mirrors Bevy's vocabulary** (data type derives `Asset`; handles are separate refcounted references) **but skips Bevy's typed central store** (`Assets<T>` resource). We don't have ECS to make `Res<Assets<T>>` ergonomic, and hot-reload / weak handles aren't in scope, so `Handle<T>` wraps `Arc<RwLock<AssetState<T>>>` directly. Game code calls `handle.get()` to borrow the value; the underlying lock is uncontended in practice (game thread only).

`IndexedImage`, `PaletteVariant`, `Atlas`, and `AtlasRegion` are not `Handle<…>` because they're never produced by file-format loaders — `Assets::load::<T>` never returns one. They're refcounted on their own (`Arc`-wrapped) and constructed in `Ready` state by `Renderer` methods.

### Assets

All asset I/O lives here. The game calls the `load_*` / `load::<T>` methods; the host runner registers loaders at startup, drains the load channel onto its worker, and pushes typed completions back.

```rust
pub struct Assets { /* ... */ }

impl Assets {
    /// Construction (host runner side; game never sees it).
    /// `Assets` is constructed alongside the live `Renderer` and `Audio` and wires
    /// up internal dispatch channels to them — the exact signature is
    /// implementation-defined and not part of the game-facing API.
    pub fn new(/* host-runner-supplied wiring to Renderer + Audio */) -> Self;

    // --- Loader registry (host-runner-facing; called at startup) ---
    //
    // Default loaders shipped by the framework:
    //   • PNG, JPEG          → Image    (via `image` crate)
    //   • TTF                → Font     (via `fontdue` / `rusttype`)
    //   • WAV, OGG Vorbis    → Sound    (via `hound`, `lewton`)
    //   • <any extension>    → BinaryAsset (raw bytes, terminal fallback)
    //
    // MP3 / FLAC / WebP / KTX2 / GIF / BMP / etc. are NOT defaults —
    // game-side helpers register them via `Game::loaders()` if needed.
    //
    // Reference host runners additionally register every loader returned
    // from `Game::loaders()`. Registering a loader for an `(extension,
    // Output type)` pair already claimed replaces the previous
    // registration; the most recently registered loader wins.

    pub fn register_loader<L: Loader>(&mut self, loader: L);
    pub fn register_boxed(&mut self, loader: BoxedLoader);

    // --- High-level (game-facing): submit-and-forget ---
    //
    // Each call enqueues a LoadRequest internally and returns a refcounted handle
    // immediately. The handle is `Loading` until the load channel completes,
    // `Installing` while a parsed payload waits for subsystem install, and
    // `Ready` after the matching subsystem's `prepare` step installs the result.

    // Loads are deduplicated by (path, asset type).
    // Repeat calls return clones of the same handle and do not enqueue
    // a second LoadRequest — calling load_image every frame is safe.

    pub fn load_audio(&mut self, path: &str)                  -> Sound;       // shortcut for load::<SoundData>
    pub fn load_image(&mut self, path: &str)                  -> Image;       // shortcut for load::<ImageData>
    pub fn load_ttf(&mut self,   path: &str)                   -> Font;        // loads font outlines; size is per-text-item
    pub fn load_binary(&mut self, path: &str)                 -> BinaryAsset; // wraps load::<BinaryAssetData> in the BinaryAsset newtype

    /// Generic dispatch. Looks up the loader registered for the path's
    /// extension and asset value type `T`. Returns a `Loading` handle
    /// immediately; completion runs the loader on the host runner's
    /// worker and the matching subsystem's `prepare` step installs the
    /// result before the next `frame(ctx)`. If no loader matches, the
    /// handle resolves to `Failed(LoadFailed)`.
    pub fn load<T: Asset>(&mut self, path: &str) -> Handle<T>;

    // --- Load bridge (host-runner-facing) ---
    //
    // Wired once at startup. The reference host runners do this internally;
    // custom host runners call these methods themselves.

    /// Take ownership of the load request / completion channels. Called once
    /// at startup. Subsequent calls return `None`.
    pub fn load_channels(&mut self) -> Option<LoadChannels>;

    /// `Send + Sync + Clone` view of the registered loaders. The host runner
    /// hands clones to its worker pool; each worker calls
    /// `decoders.run(&path, asset_type, stream)` to invoke the matching
    /// `Loader::load` off the game thread.
    pub fn decoder_registry(&self) -> DecoderRegistry;
}

pub struct LoadChannels {
    pub requests:    LoadRequestRx,
    pub completions: CompletedLoadTx,
}

#[derive(Clone)]
pub struct DecoderRegistry { /* Arc<Inner>; Send + Sync */ }
impl DecoderRegistry {
    /// Find the loader for `(path extension, asset_type)` and run it on
    /// `stream`. Returns the boxed `Output`; `Assets` downcasts against the
    /// requested `asset_type` recorded on the originating `LoadRequest`.
    pub fn run(
        &self,
        path:       &str,
        asset_type: std::any::TypeId,
        stream:     StreamPayload,
    ) -> anyhow::Result<PreparedPayload>;
}
```

`Assets` is wired to the live `Renderer` and `Audio` instances at construction (host-side); that wiring is internal and not part of the game-facing API.

### Loaders (extension point)

Loaders are how `Assets` learns about new file formats. Game authors return them from `Game::loaders()`; third-party crates publish `Loader` impls for their archives. Game code only calls `load_*` / `load::<T>` and never interacts with the trait.

A loader has **one** responsibility: parse bytes into the asset's `Output`. Installing the parsed payload into engine resources (GPU upload, audio backend install) is the subsystem's responsibility, drained between frames by `Renderer::prepare` / `Audio::prepare`.

```rust
/// Parses a stream of bytes into a value of type `Output`. Runs on the host
/// runner's worker (off the game thread on platforms with worker threads;
/// cooperatively on single-threaded targets). The framework wraps the
/// returned value in a `Handle<Output>` and binds it to the originating
/// load request.
pub trait Loader: Send + Sync + 'static {
    /// The value type the loader produces. Pure data — no handle, no
    /// engine-resource access. `Asset` is a marker trait (`Send + Sync +
    /// 'static`).
    type Output: Asset;

    /// File extensions this loader claims, lowercase, no leading dot
    /// (e.g. `&["png"]`, `&["wav", "wave"]`).
    fn extensions(&self) -> &'static [&'static str];

    /// Parse `stream` into an `Output`. The loader does **not** receive
    /// `&mut Renderer` / `&mut Audio` — engine resource creation is
    /// deferred to the subsystem's `prepare` step. `LoadDeps` lets the
    /// loader enqueue dependent loads (e.g. an SFF that references a PAL
    /// palette file); the returned handles flow through the same load
    /// pipeline.
    fn load(
        &self,
        stream: StreamPayload,
        deps:   &LoadDeps,
    ) -> anyhow::Result<Self::Output>;
}

/// Provided to `Loader::load`. Send + Sync; lets a loader spawn child loads
/// without touching the renderer or audio.
pub struct LoadDeps { /* sender into the load-request channel + dedup table */ }

impl LoadDeps {
    /// Enqueue a dependent load by path. Returns a `Loading` handle
    /// (`Handle<T>` or built-in alias) exactly like the game-facing
    /// `Assets::load::<T>`.
    pub fn load<T: Asset>(&self, path: &str)             -> Handle<T>;
    pub fn load_image (&self, path: &str)                -> Image;
    pub fn load_audio (&self, path: &str)                -> Sound;
    pub fn load_ttf   (&self, path: &str)                -> Font;
    pub fn load_binary(&self, path: &str)                -> BinaryAsset;
}
```

**Disambiguation when extensions overlap.** Loaders are keyed on the pair `(extension, TypeId of requested asset value)`. Two loaders may register the same extension only if they produce different asset value types — `Assets::load::<T>(path)` then dispatches by `T`. If the user calls a shortcut (`load_audio`) or generic `load::<T>` and no loader is registered for the matching `(extension, T)` pair, the handle resolves to `Failed(LoadFailed)`.

### Loading (host-runner-facing types)

Game code never touches these directly — it goes through `ctx.assets.load_*` / `ctx.assets.load::<T>`. The host runner uses them to bridge between `Assets`'s load channels and platform I/O. The host's contract is uniform: pull a path plus requested asset type, fetch seekable bytes, run the matching loader via `DecoderRegistry`, push a typed completion back.

```rust
pub type LoadRequestId = u64;

pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

pub struct LoadRequest {
    pub id:         LoadRequestId,
    pub path:       String,
    pub asset_type: std::any::TypeId,
}

/// Boxed `Send + Sync + 'static` value carrying the loader's `Output`. The
/// framework downcasts inside `Assets` against the `asset_type` recorded on
/// the originating `LoadRequest`; mismatches surface as `LoadFailed`. Sync
/// because the boxed `Output` is an `Asset` (which is `Send + Sync`) and may
/// live in shared state cells once the asset is bound.
pub type PreparedPayload = Box<dyn std::any::Any + Send + Sync + 'static>;

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<PreparedPayload>,
}

/// Receiver / sender halves of the load channels. Concrete types are
/// implementation-defined (e.g. `crossbeam_channel::Receiver` on native,
/// `futures_channel` on wasm). Both halves are `Send + 'static`.
pub struct LoadRequestRx   { /* ... */ }
pub struct CompletedLoadTx { /* ... */ }

#[derive(Clone)]
pub struct DecodedPcm {
    pub samples:     Vec<i16>,    // interleaved
    pub sample_rate: u32,
    pub channels:    u16,
}
```

### Audio

```rust
#[derive(Default)]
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
/// installs it into a `Sound` handle. Both variants are pure Rust data —
/// backend-native handles never appear here. `Clone` so helpers can fan a
/// composite-asset payload (e.g. an `.snd` archive entry) into multiple
/// `Sound` handles via `Audio::create_sound`.
#[derive(Clone)]
pub enum SoundPayload {
    /// Pre-decoded interleaved PCM. Accepted by every backend; installs
    /// synchronously (the resulting `Sound` is `Ready` on return).
    Pcm(DecodedPcm),
    /// Encoded bytes; the active backend decodes on install. May install
    /// synchronously (some native backends) or asynchronously (e.g.
    /// `WebAudioBackend` via `decodeAudioData`). Backends that don't
    /// support encoded payloads reject the variant synchronously
    /// (`Err`); accepted-but-async installs return a `Sound` that
    /// starts in `Loading`. `mime` is a hint (e.g. "audio/wav",
    /// "audio/ogg") — backends may sniff bytes.
    Encoded { bytes: Vec<u8>, mime: &'static str },
}

pub struct Audio { /* contains Box<dyn AudioBackend> */ }

impl Audio {
    /// Construction (host runner side; game code never sees it).
    /// The host runner picks the backend appropriate for the platform —
    /// CpuMixerBackend on native / libretro / mobile, WebAudioBackend on wasm,
    /// or a custom impl. Same `Audio` type everywhere.
    pub fn new(backend: Box<dyn AudioBackend>) -> anyhow::Result<Self>;

    // --- High-level (game-facing) ---
    //
    // Loading is on `Assets` (`ctx.assets.load_audio` / `ctx.assets.load::<SoundData>`).
    // `Audio` only owns the synchronous in-memory constructor and the playback /
    // grouping API. Same surface on every platform — no backend types appear here.

    /// Build a `Sound` from an in-memory payload (test fixtures, baked-in
    /// SFX, custom decoders, loader output). The active backend handles
    /// install according to the payload:
    ///
    /// - `SoundPayload::Pcm` installs synchronously on every backend; the
    ///   returned `Sound` is `Ready` on return.
    /// - Other payloads install according to the active backend:
    ///   unsupported payloads fail immediately (`Err`); synchronously
    ///   supported payloads return `Ready`; async-supported payloads
    ///   return a `Sound` that starts in `Loading` and becomes `Ready`
    ///   through `Audio::prepare`.
    ///
    /// `Sound::is_ready()` is the only authoritative readiness check.
    pub fn create_sound(&mut self, payload: SoundPayload) -> anyhow::Result<Sound>;

    pub fn create_group(&mut self) -> anyhow::Result<AudioGroupId>;
    pub fn destroy_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>; // idempotent; stops members

    /// Start playback. Always succeeds — see "Play-on-loading semantics" in §1.
    /// Returns a fresh `PlaybackHandle` valid until the voice finishes.
    pub fn play(&mut self, sound: &Sound, params: PlayParams) -> PlaybackHandle;

    /// Stop one playback instance. No-op if the voice has already finished
    /// or the handle is unknown (never existed).
    pub fn stop(&mut self, handle: PlaybackHandle);

    /// Stop every active voice in the group.
    pub fn stop_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>;

    /// Update playback parameters mid-flight. No-op for a finished voice;
    /// returns `Err(StaleHandle)` if the handle is unknown (never existed).
    pub fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> anyhow::Result<()>;

    // --- Install bridge (host-runner-facing) ---

    /// Advance pending installs in the active audio backend. Called by
    /// the host runner between frames, before the next `Game::frame`.
    /// The framework drains its internal completion channel
    /// automatically as part of this cycle. Cheap by
    /// construction — heavy decode happened on the worker inside
    /// `Loader::load`.
    ///
    /// On backends with synchronous install (e.g. `CpuMixerBackend`),
    /// every install completes during this call and affected pending
    /// `Sound` handles flip to `Ready` (or `Failed`).
    ///
    /// On backends with asynchronous install (e.g. `WebAudioBackend`'s
    /// `Encoded` path, which uses `decodeAudioData`), some installs
    /// may not finish in this call. Those sounds stay `Loading` and
    /// finish on a subsequent `prepare`. Game code observes only
    /// `is_ready()` — the multi-tick install is invisible above the
    /// readiness invariant.
    pub fn prepare(&mut self) -> anyhow::Result<()>;

    // --- Mixer (platform audio callback) ---

    /// Drain the next `buffer.len()` interleaved i16 samples into `buffer`.
    /// Delegates to the active backend: software-mixer backends (CpuMixerBackend)
    /// produce real PCM; graph-based backends (WebAudioBackend) leave it empty
    /// and rely on the platform's own audio output. Always called from the
    /// game thread (`Audio` is !Send) — the host runner is responsible for
    /// whatever cross-thread plumbing the platform's audio output requires:
    ///   - cpal on standalone: the host runner sets up a Send-able shim
    ///     shared with the cpal callback thread. The game thread calls
    ///     `Audio::fill` between frames to refill the shim's ring; the
    ///     cpal callback drains it. `Audio` itself never crosses threads.
    ///   - libretro: the host runner calls `Audio::fill` once per
    ///     `retro_run` and submits the result via `audio_batch_cb(&buf,
    ///     frames)`. Submit silence when nothing is queued — required to
    ///     advance the frontend's audio clock.
    pub fn fill(&mut self, buffer: &mut [i16]);
}
```

### AudioBackend (host-runner-facing seam)

`AudioBackend` is the trait the host runner picks an implementation of at startup. Game code never imports it, never names a concrete impl, and runs identically on every backend.

```rust
pub type BackendSoundId = u64;

pub enum BackendInstall {
    Ready(BackendSoundId),
    Pending(BackendSoundId),
}

pub trait AudioBackend: 'static {
    /// Begin installing a sound payload into the backend. Returns whether
    /// the opaque id is immediately usable (`Ready`) or reserved for an
    /// asynchronous install (`Pending`). Pending sounds are not usable yet —
    /// `play()` queues the voice until completion lands via `poll_installs`.
    /// Backends reject payload variants they don't support with `Err`
    /// (rejection is synchronous; no id is allocated).
    fn install(&mut self, payload: SoundPayload) -> anyhow::Result<BackendInstall>;

    /// Drain completion events for previously-`install`-ed `Pending` sounds.
    /// Each item is `(id, Ok(()))` for a successful install or `(id, Err(_))`
    /// for a failed one. `Audio::prepare` calls this once per tick and flips
    /// the corresponding `Sound` handle states. Backends with only
    /// synchronous installs return an empty vector.
    fn poll_installs(&mut self) -> Vec<(BackendSoundId, anyhow::Result<()>)> {
        Vec::new()
    }

    /// Drop a previously-installed sound. Called when the last `Sound` clone
    /// drops and no active voice still references it. Implementations must
    /// also handle drops of ids that are still pending install (cancellation).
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
/// Accepts `SoundPayload::Pcm` only; rejects `Encoded` payloads synchronously
/// (a host runner that wants encoded support on these targets registers a
/// loader that decodes to PCM before producing the payload).
pub struct CpuMixerBackend { /* … */ }
impl CpuMixerBackend {
    pub fn new(config: AudioConfig) -> Self;
}
impl AudioBackend for CpuMixerBackend { /* … */ }

/// Web Audio bridge for wasm host runners. Accepts both `SoundPayload` variants:
/// - `Pcm`     → uploaded to an `AudioBuffer` via `copyToChannel` (synchronous).
/// - `Encoded` → decoded via `AudioContext.decodeAudioData` (asynchronous;
///               the backend returns `BackendInstall::Pending(id)`, stores
///               the resulting `AudioBuffer` keyed by that id, and reports
///               completion through `poll_installs`).
/// `fill` is a no-op — output is driven by the browser's audio graph.
pub struct WebAudioBackend { /* … */ }
impl WebAudioBackend {
    pub fn new(/* AudioContext handle */) -> anyhow::Result<Self>;
}
impl AudioBackend for WebAudioBackend { /* … */ }
```

A third party can implement `AudioBackend` for a target the framework hasn't seen yet (FMOD, Wwise, Android AAudio direct, …) without engine changes — and game code doesn't move.

### Inputs

```rust
/// Implemented by the host runner; called once per frame to produce
/// the `SampledInputs` value surfaced to the game as `ctx.input`.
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
    // Game code never sees RendererConfig.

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

    // --- Install bridge (host-runner-facing) ---

    /// Install all parsed image / font payloads pending from
    /// completed loads into GPU resources. Called by the host runner
    /// between frames, before the next `Game::frame`. The framework
    /// drains its internal completion channel automatically as part of
    /// this cycle. Cheap by construction — heavy
    /// decode happened on the worker inside `Loader::load`. Flips
    /// affected `Image` / `Font` handles from `Installing` to `Ready` (or
    /// `Failed` if GPU upload errored).
    pub fn prepare(&mut self) -> anyhow::Result<()>;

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

**Pattern 1 — composite asset + helper materialization (preferred).** Publish an `SffArchiveData` asset value type whose loader output is *parsed indexed-pixel data* — sprite directory + per-frame `(indices, width, height)` buffers, no engine handles. The `SffLoader` registers via `Game::loaders()`; gameplay calls `ctx.assets.load::<SffArchiveData>("char/kfm/kfm.sff")` and gets a `Handle<SffArchiveData>` (typedef'd as `SffArchive` in the helper). Once `is_ready()`, the helper materializes drawable resources in the pre-fight phase by calling `ctx.renderer.create_indexed_image(...)` per sprite (and `get_or_create_palette_variant` for each team palette). This mirrors the SND pattern in A.7 — the loader is a pure parser, the helper does the engine-resource construction.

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

`.snd` is M.U.G.E.N's sound container. **Each entry is a WAV file** — the container does not normalize to raw PCM, but the format inside is always WAV by the M.U.G.E.N spec. (Stage BGM is OGG or MP3, lives outside `.snd`, and is referenced by path in the stage `.def`. OGG goes straight through `assets.load_audio` — it's a default framework loader. MP3 stage BGM requires the M.U.G.E.N helper to register an MP3 loader on top of the framework defaults; MP3 is not shipped by the framework itself.)

#### Audio readiness is mandatory for M.U.G.E.N

The framework's *play-on-loading* convenience (a `play()` call on a still-loading `Sound` queues a voice that starts when the backend installs the payload) is appropriate for casual SFX where a missed frame doesn't matter. **It is not appropriate for fighting-game gameplay.** A punch SFX that drops because its PCM hadn't arrived yet is a correctness bug, not a cosmetic glitch — original M.U.G.E.N expects every entry in `.snd` to be available the moment fight logic runs.

The helper therefore enforces a strict readiness rule:

1. **Decode at load time.** Audio decoding happens during `Loader::load` (off the game thread on the host runner's worker) — never deferred to `play()`. The archive that lands in the loaded handle carries fully-decoded `SoundPayload`s.
2. **Preload the bank.** The character-load step submits the `.snd` archive load (and any auxiliary sounds) before the fight screen is allowed to start.
3. **Materialize the bank into `Sound` handles.** Once the archive is `is_ready()`, the helper iterates its entries and calls `ctx.audio.create_sound(payload)` per entry to produce real `Sound` handles, building a `(group, sound) → Sound` bank in helper state.
4. **Gate fight start on per-`Sound` readiness.** Some backends (e.g. `WebAudioBackend` consuming `SoundPayload::Encoded`) install asynchronously; the bank is only safe to use once every `Sound` reports `is_ready()`. The pre-fight screen polls until all entries are `Ready`, then transitions into combat. If a load or install fails, the helper surfaces the error (loading screen → error dialog) — it does not enter the fight with a broken bank.

Inside the running fight, gameplay code does *not* check readiness — by construction, every `Sound` in the bank is already `Ready`. `audio.play(&punch, params)` is a fire-and-forget call.

#### Integration pattern (preferred): composite asset + helper materialization

The loader contract (single-method `Loader::load(stream, &LoadDeps) -> Output`) gives a loader no access to `Renderer` or `Audio` — it can't directly produce engine resources like `Sound` handles. The clean pattern is **composite asset, helper materialization**: the loader produces parsed/decoded *data*; the helper turns that data into `Sound` handles in the pre-fight phase using `ctx.audio.create_sound(...)`.

```rust
// Helper-published value type — plain data marked Asset:
pub struct SndArchiveData {
    pub entries: HashMap<(u16, u16), SoundPayload>,   // (group, sound) -> decoded payload
}
impl Asset for SndArchiveData {}

// Ergonomic alias for the handle game code holds:
pub type SndArchive = Handle<SndArchiveData>;

// Helper-published loader. Runs on the host runner's worker:
impl Loader for SndLoader {
    type Output = SndArchiveData;
    fn extensions(&self) -> &'static [&'static str] { &["snd"] }
    fn load(&self, mut stream: StreamPayload, _deps: &LoadDeps)
        -> anyhow::Result<SndArchiveData>
    {
        let parser = SndParser::new(&mut stream)?;
        let mut entries = HashMap::new();
        for entry in parser.entries() {
            let wav  = parser.read_entry(&entry)?;            // raw WAV bytes
            let pcm  = decode_wav(&wav)?;                     // CPU-side decode
            entries.insert((entry.group, entry.sound), SoundPayload::Pcm(pcm));
        }
        Ok(SndArchiveData { entries })
    }
}
```

The fight helper then walks the archive once on the game thread to build the bank:

```rust
// Pre-fight load step:
self.snd_archive = ctx.assets.load::<SndArchiveData>("char/kfm/kfm.snd");
self.bank        = None;

// Each frame in the loading screen:
if let Some(err) = self.snd_archive.error() { /* surface to UI, abort */ }
if !self.snd_archive.is_ready() { return Ok(()); }

// Materialize once: build (group, sound) -> Sound from the archive's payloads.
if self.bank.is_none() {
    let archive = self.snd_archive.get()                  // borrow &SndArchiveData
        .expect("is_ready() returned true above");
    let mut bank = HashMap::new();
    for ((group, sound), payload) in archive.entries.iter() {
        bank.insert((*group, *sound), ctx.audio.create_sound(payload.clone())?);
    }
    self.bank = Some(bank);
}

// Final gate: every Sound must report Ready.
// On synchronous-install backends (CpuMixerBackend) this is true on the
// same frame; on async-install (WebAudioBackend Encoded) it may take a
// few more `prepare` ticks.
if !self.bank.as_ref().unwrap().values().all(|s| s.is_ready()) {
    return Ok(());                                          // stay on loading screen
}

// Fight start: every Sound in the bank is Ready.
```

This pattern keeps `Loader` as a pure parser, avoids adding `Audio` access (or child-asset creation APIs) to `LoadDeps`, and makes the readiness rule explicit at exactly one point in helper code.

#### Fallback: parse from `BinaryAsset`

The composite-asset pattern above is the right path for production. For one-off helper code (test fixtures, dump tools) where registering a full `Loader` is overkill, you can skip the loader registry and parse from a `BinaryAsset` directly. Note that `BinaryAsset::take()` is one-shot, so this path is unsuitable for archives shared across multiple consumers:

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

**Decode failures surface uniformly.** Whether the decode happens in the helper (returning `Err` from `decode_wav`), in a registered loader (`Loader::load` returns `Err`), or in the active audio backend at install time (rejecting an unsupported `SoundPayload` variant inside `Audio::prepare`), the failure is reported as `LoadFailed` on the handle's state cell: `play()` on a failed sound is a logged no-op and `Sound::error()` exposes the cause.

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

## Appendix B: Custom Host Runners

> **You don't need this section if you're shipping to native, wasm, or libretro.** The reference host runners (`engine::native`, `engine::wasm`, `engine::libretro`) handle every seam below behind `engine::run!(MyGame)`. This appendix is for someone porting the framework to a new platform (a console SDK, an embedded device, an experimental window system).

A custom host runner reads `Game::config()` and `Game::loaders()`, builds the runtime, and drives the internal `HostAdapter` trait once per platform tick. The startup ceremony is one-time:

```rust
pub fn run<G: Game>() -> anyhow::Result<()> {
    let cfg     = G::config();
    let loaders = G::loaders();

    // Build subsystems.
    let mut renderer = Renderer::new(/* platform window + cfg.internal_resolution */)?;
    let mut audio    = Audio::new(Box::new(MyPlatformBackend::new(cfg.audio)))?;
    let mut assets   = Assets::new(/* internal wiring */);

    for l in loaders { assets.register_boxed(l); }

    // Take the load channels and spawn the worker.
    let LoadChannels { requests, completions } = assets.load_channels().unwrap();
    let decoders = assets.decoder_registry();
    spawn_loader_worker(requests, completions, decoders);

    // First-frame ctx, build the game.
    let mut game = G::new(&mut first_frame_ctx(&mut assets, &mut renderer, &mut audio))?;

    loop {
        let input = sample_inputs();
        let dt    = pacing.tick();

        // Between-frame: install completed loads, then run game logic.
        renderer.prepare()?;
        audio.prepare()?;

        let mut host_effects = Vec::new();
        let mut ctx = FrameContext {
            frame, dt,
            input: &input,
            assets:       &mut assets,
            renderer:     &mut renderer,
            audio:        &mut audio,
            host_effects: &mut host_effects,
        };
        game.frame(&mut ctx)?;
        drop(ctx);

        renderer.render()?;
        apply_host_effects(host_effects);

        frame += 1;
    }
}
```

The worker pulls from `requests`, fetches bytes through the platform's I/O, runs `decoders.run(&path, asset_type, stream)` to invoke the matching `Loader::load` off the game thread, and pushes typed completions back through `completions`. On platforms with threads it's a worker pool; on single-threaded targets it's a synchronous loop drained between ticks.

Custom host runners that want to ship with the framework itself implement the platform glue as a separate crate (mirroring `engine::native`) and are surfaced through their own entry macro.

---

**This is a draft.** Feedback from the team on naming, ownership, and missing pieces is welcome before finalizing the module structure.
