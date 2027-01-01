# 2D Runtime & Render Framework — Practical Usage Guide (Draft for Team Review)

**This is a generic, reusable 2D game engine.**
The framework's core is game-agnostic. Game-specific concerns (asset formats, coordinate systems, parallax DSLs, HUD layout) belong in a helper layer on top.

> **Motivation.** This framework was originally designed to host M.U.G.E.N-style fighting games. Detailed M.U.G.E.N-specific mappings (SFF assets, P1/P2 palette variants, parallax DSL, fighting-game HUDs) live in **Appendix A**, built on the generic primitives in Sections 1–6 and the Section 4 end-to-end example.

**Purpose:** A **portable game framework** so you can write your game logic **once** and compile to multiple platforms: **Libretro (RetroArch), Web (WebAssembly), Native / standalone desktop, and Android and iOS apps**.

**The `Game` trait is the primary way to use this library.**

If your goal is to support **Libretro + Web + Native desktop + Android + iOS** (the
main targets of this project), you implement `Game` and call
`engine::run!(MyGame)`. Native desktop, Android, iOS, wasm and libretro have reference host implementations
([ADR 0027](../adr/0027-ios-app-host.md)). Plan 0036 adds
the libretro runtime and shared execution crates; its implementation is under
review and runtime evidence is recorded separately.

The `Game` trait (`config()`, `loaders()`, `new(ctx)`, `frame(ctx)`, optional `on_graphics_reset(ctx)`) is what enables:
- Graphics context reset handling (critical for web and libretro; Android and iOS keep their context across pauses)
- Host-owned input, audio, and file loading
- The **same game code** running everywhere without platform-specific branches

What the framework deliberately does **not** do:
- It does not own a fixed-tick loop or impose simulation determinism. Simulation pacing is the game's responsibility (use `ctx.dt`, or run your own accumulator). Libretro netplay and replays — if you want them — require deterministic gameplay logic on your side.
- It does not provide save-state support. If your game needs save-states, you serialize whatever gameplay state matters to you over an API of your own.

If you don't want the `Game` trait, this library is not for you. There are many other lightweight renderers for single-platform games. This framework exists specifically to solve the **write once, run on Libretro + Web + Native desktop** problem.

**Vocabulary used throughout this doc:**
- **framework** — this library.
- **game** (or *`Game` impl*) — the user's game-side runtime that implements the `Game` trait.
- **native** (or *standalone desktop*) — the desktop reference host runner surfaced as `engine::native`.
- **host runner** — the reference platform shim (`engine::native`, `engine::wasm`, `engine::libretro`) that owns the outer loop, the GL context, the audio device, and the filesystem.
- **HostAdapter** — internal trait the host runner drives once per platform tick. Game authors don't implement it directly; it's the seam between `Game` and the host runner.

**Key Decisions** (the rationale for each is recorded in [`../principles.md`](../principles.md) and [`../adr/`](../adr/README.md)):
- `anyhow::Error` for all fallible APIs; `thiserror` for concrete error types (downcastable from `anyhow::Error`)
- **`Game` trait is the user-facing contract.** A game implements `Game::config()`, `Game::loaders()`, `Game::new(ctx)`, and `Game::frame(ctx)` (plus an optional `on_graphics_reset`). The single entry macro `engine::run!(MyGame)` selects the platform branch — the same game module/source compiles for native, web (wasm), and libretro, with thin target entry files as needed. The internal frame-driving trait is still called `HostAdapter`; complete host runners wrap a `Game` impl behind it so game authors never touch host-runner plumbing. Native, wasm and libretro implement that runtime.
- **`Game::frame(ctx)`** is the single per-frame callback; **`on_graphics_reset(ctx)`** for context-loss recovery. No fixed-tick / sync split — frame-call cadence is host-runner owned, save-state support is not a framework concern
- Retained-mode renderer for items — cache-friendly, safe across graphics reset, cheap per-frame updates
- **Asset resources are store-backed handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, `Atlas`, `Font`, `BinaryAsset`). Built-in handles are slim `Copy` keys into a per-runtime resource owner shared by `Assets`, `Renderer`, and `Audio`; owner subsystems provide explicit unload/destroy calls for built-in resources.
- **Items (`Sprite`, `Mesh`, `Text`) and `Layer` and `AudioGroup` remain ID-based** with explicit `destroy_*` and cascading + idempotent semantics — they're per-frame retained graphics / runtime state, not reusable assets. Built-in handles and renderer/audio runtime IDs carry private owner identity, so equal local IDs from independent runtimes never alias.
- **Host runners compose framework facades through one `engine_core::host::RuntimeBuilder`.** The builder allocates one process-unique owner and lets the host take `Assets`, `Renderer`, and `Audio` exactly once. Ordinary game code receives these facades through `FrameContext` and never constructs them.
- Indexed images draw with a GPU palette lookup: 8-bit index textures plus renderer-owned palette rows, with no RGBA copy on any host ([ADR 0030](../adr/0030-gpu-palettes-atlases-and-large-images.md))
- **Single-threaded game thread** (`Renderer` and `Audio` are not `Send`/`Sync`; `Game::frame` sees only synchronous calls). The implemented native loader uses worker-capable loading and wasm uses an async browser task. Libretro uses a synchronous pump. Heavy parsing stays outside `Game::frame`, subject to the wasm main-task caveat documented below. Game-owned background logic runs in message-passing workers (`ctx.workers`, see *Background Workers*).
- **`frame(ctx)` never blocks on I/O or parsing.** All loading is asynchronous from the game thread's perspective. The framework only enqueues `LoadRequest`s; the host runner runs the matching loader on its worker/load pump; `Assets::prepare` binds completed payloads to their handles and routes image/font/sound payloads to subsystem install queues before handles become `Ready`
- No hard dependency on macroquad/miniquad
- **Loading is its own subsystem (`Assets`), separate from `Renderer` and `Audio`.** The game calls `assets.load_audio(path) -> Sound`, `assets.load_image(path) -> Image`, `assets.load_ttf(path) -> Font`, `assets.load_binary(path) -> BinaryAsset`, or `assets.load::<T>(path) -> Handle<T>` for any registered loader. `Renderer` keeps only the synchronous in-memory constructors (`create_image`, `create_indexed_image`, `create_ttf_font`, …); `Audio` keeps only `create_sound`, `play`, `stop`, `set_params`, etc. **Submit-and-forget:** every `load_*` returns a store-backed handle synchronously; bytes / parse / install complete asynchronously. Playback / sprite creation works on a still-loading handle — the voice queues until ready, the sprite renders nothing until the image arrives.
- **Channels, not method pairs, between framework and host runner.** The first `Assets::load_channels()` call returns `Some(LoadChannels { requests, completions })`, and later calls return `None`; a complete host runner wires that pair once at startup to its worker/load pump. Native, wasm and libretro implement this. The frame loop carries no per-frame `drain` / `deliver` ceremony. **Completions arrive in whatever order the worker produces them** — parent loaders can store child handles returned by `LoadDeps::load`; game code gates pure data dependencies through owner-side status/borrow APIs, while renderer-backed image dependencies are normally built into pending renderer resources instead of being waited on first.
- **`Loader` has one parsing method plus extension metadata.** `fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<Self::Output>` parses bytes into the asset and may enqueue dependent loads through `LoadDeps`; `fn extensions(&self) -> &'static [&'static str]` declares which file extensions it handles. Loaders do **not** receive `&mut Renderer` / `&mut Audio` — installing parsed data into engine resources is handled after completion (see next bullet)
- **`Assets` owns completion settling; subsystems own backend install via `prepare`.** `Assets::prepare()` drains completed loads. Pure data loader outputs (including custom asset value types wrapped by `Handle<T>` and raw bytes wrapped as `BinaryAssetData`) flip directly to `Ready`; image/font payloads are routed through `Assets::prepare_renderer(&mut Renderer)` for renderer-owned CPU/resource install; sound payloads are routed through `Assets::prepare_audio(&mut Audio)` and `Audio::prepare()` for backend install. `Image` readiness means the decoded payload has been accepted by renderer-owned CPU/resource state and is safe for sprites/atlases/regions to resolve; backend texture upload may still be lazy. Reference host runners call these hidden `prepare` steps between frames; game code never calls them directly
- **Loaders are extensible.** `Assets::register_loader<L: Loader>(loader)` adds a parser for new file extensions; `Assets::load::<T>(path) -> Handle<T>` is the generic dispatch. **Default loader coverage** ships with the framework: WAV (`hound`) to resident PCM, OGG Vorbis to encoded payloads accepted by native desktop and wasm backends, and MP3 (routed by its frames; resident frames or streamed bytes, decoded by `symphonia` in `engine-audio` or by the browser) to `SoundData` (returned to game code as `Sound`); PNG and JPEG (`image`) → `ImageData` (`Image`); TTF (`fontdue` or `rusttype`) → `TtfFontData` (`Font`); raw bytes → `BinaryAssetData` (`BinaryAsset`). Libretro uses the shared software backend for OGG/MP3. FLAC / WebP / KTX2 / bitmap font formats / etc. are **not** framework defaults — game-side helpers register them via `Game::loaders()` if needed. Game authors register additional loaders by returning them from `Game::loaders()`; third-party crates publish `Loader` impls for game-specific formats (SFF, SND, custom indexed archives) without engine changes
- Content loading uses **seekable streams** (`Box<dyn ReadSeek + Send + 'static>`) for the host-runner → framework hop. The load pipeline carries unconditional `Send + 'static` bounds, with `Sync` added where the type is shared (`Loader`, `AssetHandle`, `LoadedAsset`, `Asset` — exact bounds in §6). The pipeline only carries pure Rust data; backend-native JS/native handles stay inside `AudioBackend` / GPU resources and never appear in `LoadedAsset` or asset state cells. No `multi_thread_loaders` feature gate
- **Audio backend is a host-runner seam, not a game concern.** `Audio` defines the game-facing API surface (`create_sound`, `play`, `pause`, `resume`, `stop`, `set_params`, groups, `PlaybackHandle`); a pluggable `AudioBackend` trait owns mixing / playback / decode. The reference host runner picks the backend at startup based on the platform — game code never imports a backend type. The implemented audible backends today are native/libretro's `SoftwareAudioBackend` from `engine-audio` (Rust software mixer, resident WAV/OGG decode and streamed MP3/OGG decode workers; native separately owns the `cpal` stream and output ring) and wasm's `WebAudioBackend` (resident `SoundPayload::Pcm` / `SoundPayload::Encoded` plus streamed browser-media payloads, browser-owned audio graph, `fill` is a no-op). Libretro uses `engine-audio` for PCM, resident OGG and streamed MP3/OGG and pushes `Audio::fill` output to the frontend. `Audio::create_sound` accepts a `SoundPayload` enum, and audio loaders produce `SoundData` from fixed `SoundPayload` choices — raw PCM, resident encoded bytes, or streamed encoded sources. For loaded sounds, active-backend rejection during install makes the handle fail with a load error; for direct `Audio::create_sound(...)`, unsupported payloads return `Err` synchronously. Backend-native handles (e.g. a Web Audio `AudioBuffer` ref or native output stream) live entirely inside the backend implementation and never cross into framework-owned types
- Unified sprite item API: `SpriteSource` accepts an `Image`, `SpriteRegion`, or `PaletteVariant` handle; indexed/palette behavior stays at the resource level, not as a separate item kind
- Typed per-item mutations (`update_sprite`, `update_mesh`, `update_text`) — no generic `update_item`
- Per-item `z: i32` for stable draw order **within a layer** (ties break by insertion order). Full sort key is `(layer.priority, item.z, insertion_order)`
- **Cascading + idempotent destroy** for ID-based items / layers / groups and explicit built-in asset unload/destroy; non-idempotent operations on stale IDs or stale asset handles return `Err(StaleHandle)` (never panic).
- Direct-call audio playback API (`audio.play(sound, params)?`, `audio.pause(handle)?`, `audio.resume(handle)?`, `audio.stop(handle)`, `audio.set_params`, …) — no game-facing event queue
- On software-mixer backends, the host runner drives `Audio::fill` according to the platform's audio model. Hosts that own their output mix on a thread of their own ([ADR 0108](../adr/0108-sound-is-mixed-on-its-own-thread.md)): on native desktop it keeps a bounded output ring filled, and the `cpal` callback drains that ring on the OS audio thread (`Audio` itself stays !Send). The libretro runner uses push: call `Audio::fill` inside `retro_run` and submit the result via `audio_batch_cb`, including silence when nothing is playing (required to advance the frontend's audio clock). On graph-based backends (`WebAudioBackend`) the platform handles output directly and `fill` is unused. `AudioConfig { sample_rate, channels }` is consumed by software-mixer backends at construction; graph backends ignore it
- **Singleton output `Viewport`** owned by `Renderer`; it can be changed through the logical-viewport API but is not a runtime resource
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
    /// PNG/JPEG/WAV/OGG/MP3/TTF/binary). Called once after `config()`.
    fn loaders() -> Vec<BoxedLoader> {
        Vec::new()
    }

    /// Where saved data lives. `None` uses the host default (see
    /// *Persistent Storage*).
    fn storage() -> Option<Box<dyn StorageBackend>> {
        None
    }

    /// Workers and jobs the game can start through `ctx.workers` (see
    /// *Background Workers*). Every host, including each Web Worker's own
    /// copy of the game, builds workers from this list.
    fn workers(_registry: &mut WorkerRegistry) {}

    /// Called once after loaders are registered and saved data is loaded,
    /// before the first `frame`.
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
    pub internal_resolution: UVec2,
    pub projection:          Projection,
    pub audio:               AudioConfig,
    pub input:               InputConfig,
    pub storage_id:          StorageId,  // unset by default: storage disabled
}
```

A complete entry point per platform reduces to one macro line:

```rust
engine::run!(MyGame);
```

`run!` expands to `fn main()` on native desktop, `android_main` in the game's
`cdylib` on Android, and `#[wasm_bindgen(start)]` on wasm. On iOS the same
`fn main()` is the app executable. The `libretro`
feature selects a frontend-driven runtime and exports a core from a `cdylib`.
The same `MyGame` source compiles through all five hosts.

Inside `frame`, the game:

- reads input via `ctx.input`
- requests assets via `ctx.assets.load_audio(path)` / `ctx.assets.load_image(path)` / `ctx.assets.load_ttf(path)` / `ctx.assets.load_binary(path)` (or `ctx.assets.load::<T>(path)` for any registered loader), which return store-backed handles immediately
- creates / updates / destroys retained renderer and audio runtime objects (sprites, meshes, text, layers, groups) via `ctx.renderer` / `ctx.audio`
- starts/stops audio via `ctx.audio.play(sound, ...)?` / `stop(handle)` / `set_params(handle, ...)`
- appends host effects to `ctx.host_effects`
- sends work to background workers and reads their replies via `ctx.workers` handles

`frame(ctx)` never blocks on I/O or parsing. Loading is enqueued, fulfilled by the host runner's worker/load pump, and settled between frames — handles produced from `load_*` stay pending until they flip to `Ready` asynchronously without the game thread waiting.

`on_graphics_reset` runs after the renderer has rebuilt GPU objects from CPU mirrors following a context reset. It gives the game a chance to reassert any presentation state it owns outside the renderer's mirrors — most games leave it empty.

#### `HostAdapter` (internal)

Implemented native and wasm host runners wrap a `Game` impl in an internal
`GameAdapter<G>: HostAdapter` that drives `frame(ctx)` and forwards
graphics-reset hooks.
Permanent graphics destruction is a host-runner/renderer responsibility, not a
game callback. Completion drain and subsystem `prepare` calls are host-runner
responsibilities around that adapter. Game authors never implement `HostAdapter`
directly — it is the seam between the public `Game` trait and a complete
platform host runner. Custom host runners (porting to a new platform) also
construct `GameAdapter<G>` after reading `Game::config()` / `Game::loaders()`;
see *Appendix B*.

**Cross-platform what-you-get:**

- **Graphics reset safety**: Web and libretro may lose the graphics context. The renderer rebuilds GPU objects from its CPU mirrors automatically; `Game::on_graphics_reset(ctx)` exists for any extra reassertion the game wants.
- **Host-owned services**: input sampling, audio output, and file loading are provided by the host runner. Your game code never calls platform APIs directly — no `#ifdef` for desktop vs web vs libretro.
- **Same game code everywhere**: `Game::frame` sees only `ctx`. Libretro/standalone/web are reference-host-runner concerns.

### FrameContext

```rust
pub struct FrameContext<'a> {
    pub frame:        u64,                   // monotonic frame counter
    pub dt:           std::time::Duration,   // elapsed time since previous frame
    pub time:         FrameTime,             // elapsed, unix_time, pacing
    pub focused:      bool,                  // window/page focused and visible
    pub available_heap_bytes: Option<u64>,   // to plan with; None where the heap has no fixed size
    pub input:        &'a SampledInputs,
    pub input_bindings: &'a mut InputBindings, // keyboard bindings, pad assignment
    pub rumble:       &'a mut Rumble,        // controller rumble, applied after the frame
    pub render_stats: RenderStats,           // previous host render diagnostics
    pub assets:       &'a mut Assets,
    pub renderer:     &'a mut Renderer,
    pub audio:        &'a mut Audio,
    pub storage:      &'a mut Storage,       // saved data, loaded before Game::new
    pub workers:      &'a mut Workers,       // background workers from Game::workers
    pub host_effects: &'a mut Vec<HostEffect>,
}

pub struct SampledInputs { /* private snapshots + resolved action states */ }
impl SampledInputs {
    pub fn system(&self) -> &SystemInputSnapshot;
    pub fn players(&self) -> &PlayerInputSet;
    pub fn pointer(&self) -> &PointerInputSnapshot;
    pub fn action(&self, name: &str) -> ButtonState;
    pub fn keyboard(&self) -> &KeyboardSnapshot;       // every key, bound or not
    pub fn controllers(&self) -> &ControllerSet;       // every pad slot, raw
    pub fn control_events(&self) -> &[ControlEvent];   // player/system buttons, ordered
    pub fn control_events_overflowed(&self) -> bool;
    pub fn device_events(&self) -> &[DeviceEvent];     // keys and pads, ordered
    pub fn device_events_overflowed(&self) -> bool;
    pub fn sample_time(&self) -> std::time::Duration; // clock of event times
    pub fn capabilities(&self) -> InputCapabilities;   // keyboard? host remaps?
}

/// Down now, plus any press or release observed since the previous frame: a
/// tap the host saw whole reads pressed + released while not down.
pub struct ButtonState { /* down + pressed/released edges */ }
impl ButtonState {
    pub fn is_down(self) -> bool;
    pub fn pressed(self) -> bool;
    pub fn released(self) -> bool;
}

pub struct SystemInputSnapshot { /* back/menu buttons */ }
impl SystemInputSnapshot {
    pub fn button(&self, button: SystemButton) -> ButtonState;
    pub fn back(&self) -> ButtonState;
    pub fn menu(&self) -> ButtonState;
}
pub enum SystemButton { Back, Menu }

pub const MAX_PLAYERS: usize = 16;
pub struct PlayerId(/* zero-based player index */);
impl PlayerId {
    pub const P1: Self;
    pub const P2: Self;
    pub const P3: Self;
    pub const P4: Self;
    pub const fn from_index(index: usize) -> Self;
    pub const fn index(self) -> usize;
}

pub struct PlayerInputSet { /* configured player slots */ }
impl PlayerInputSet {
    pub fn player(&self, player: PlayerId) -> Option<&PlayerInputSnapshot>;
    pub fn p1(&self) -> &PlayerInputSnapshot;
    pub fn p2(&self) -> Option<&PlayerInputSnapshot>;
    pub fn p3(&self) -> Option<&PlayerInputSnapshot>;
    pub fn p4(&self) -> Option<&PlayerInputSnapshot>;
    pub fn len(&self) -> usize;
    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &PlayerInputSnapshot)>;
}
pub struct PlayerInputSnapshot { /* d-pad + six fighter buttons + start/select */ }
impl PlayerInputSnapshot {
    pub fn button(&self, button: PlayerButton) -> ButtonState;
    pub fn up(&self) -> ButtonState;
    pub fn down(&self) -> ButtonState;
    pub fn left(&self) -> ButtonState;
    pub fn right(&self) -> ButtonState;
    pub fn a(&self) -> ButtonState;
    pub fn b(&self) -> ButtonState;
    pub fn c(&self) -> ButtonState;
    pub fn x(&self) -> ButtonState;
    pub fn y(&self) -> ButtonState;
    pub fn z(&self) -> ButtonState;
    pub fn start(&self) -> ButtonState;
    pub fn select(&self) -> ButtonState;
}
pub enum PlayerButton { Up, Down, Left, Right, A, B, C, X, Y, Z, Start, Select }

pub struct PointerInputSnapshot { /* inside-only logical position + primary button */ }
impl PointerInputSnapshot {
    pub fn is_inside(&self) -> bool;
    pub fn position(&self) -> Option<Vec2>;
    pub fn delta(&self) -> Vec2;
    pub fn primary(&self) -> ButtonState;
}
pub enum PointerButton { Primary }

pub const MAX_ACTIONS: usize = 64;
pub const MAX_KEYBOARD_BINDINGS: usize = 256;
pub const MAX_ACTION_BINDINGS: usize = 256;

pub struct InputConfig { /* keyboard/action bindings + player count */ }
impl InputConfig {
    pub const fn with_player_count(self, count: usize) -> Self;
    pub const fn player_count(self) -> usize;
    pub const fn with_keyboard(self, bindings: &'static [KeyboardBinding]) -> Self;
    pub const fn keyboard_bindings(self) -> &'static [KeyboardBinding];
    pub const fn with_actions(self, bindings: &'static [ActionBinding]) -> Self;
    pub const fn action_bindings(self) -> &'static [ActionBinding];
    pub fn validate(self) -> anyhow::Result<ValidatedInputConfig>;
}
impl Default for InputConfig { /* one player, no implicit keyboard/actions */ }

// The W3C `KeyboardEvent.code` physical set (107 keys): letters, digits,
// punctuation, Tab/CapsLock/Backspace, Shift/Control/Alt/Meta left and right,
// editing and navigation keys, arrows, numpad, F1..F12, PrintScreen,
// ScrollLock, Pause. Indices are stable; new keys are appended.
pub enum KeyboardKey { ArrowUp, /* ... */ KeyA, /* ... */ Digit0, /* ... */ Enter, Escape, Space, ShiftLeft, ShiftRight, Backquote, /* ... */ Pause }
impl KeyboardKey {
    pub const ALL: &'static [Self];
    pub const COUNT: usize;
    pub const fn index(self) -> usize;
    pub const fn code(self) -> &'static str;          // W3C name, e.g. "KeyA"
    pub fn from_code(code: &str) -> Option<Self>;
}
pub struct KeyboardBinding { pub key: KeyboardKey, pub control: PortableControl }
impl KeyboardBinding {
    pub const fn new(key: KeyboardKey, control: PortableControl) -> Self;
    pub const fn system(key: KeyboardKey, button: SystemButton) -> Self;
    pub const fn player(key: KeyboardKey, player: PlayerId, button: PlayerButton) -> Self;
}

pub struct ActionBinding { pub action: &'static str, pub control: PortableControl }
impl ActionBinding {
    pub const fn new(action: &'static str, control: PortableControl) -> Self;
    pub const fn system(action: &'static str, button: SystemButton) -> Self;
    pub const fn player(action: &'static str, player: PlayerId, button: PlayerButton) -> Self;
    pub const fn pointer(action: &'static str, button: PointerButton) -> Self;
}
pub enum PortableControl { System(SystemButton), Player { player: PlayerId, button: PlayerButton }, Pointer(PointerButton) }

pub enum HostEffect {
    RequestQuit,
    RequestOutputSize { width: u32, height: u32 }, // presentation/window units, not logical viewport or physical pixels
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
    SetFullscreen(bool),
    SetCursorVisible(bool),
    ImportUserContent(UserContentImport), // Files or Folder; browsers only
    SampleFrameStages(FrameStageSampling), // Start or Stop; native hosts built with `frame-stages`
}
```

Host effects are one-shot requests emitted during `frame(ctx)` and applied by the host runner in insertion order after the host renderer draw step, unless a platform requires an immediate resize/reset. `RequestQuit` asks the host to terminate the outer loop after the current frame. `RequestOutputSize` is a host presentation/window sizing request with the renderer-graph preservation described in §3.5; it never mutates the logical viewport. Use `Renderer::set_logical_viewport` for logical coordinate-space changes. `SetWindowTitle` is best-effort and may be ignored by targets without a title surface. `ReportError` forwards a diagnostic to the host log/diagnostic surface and is not fatal unless paired with `RequestQuit`; the wasm reference runtime writes it to the browser developer console with bounded flood limiting. `RequestGraphicsReset` follows the diagnostic reset path in *Graphics Reset Rules*. `SetFullscreen` switches desktop windows to borderless fullscreen on the current monitor; a browser page enters fullscreen on the player's next key press, mouse press or tap, because browsers require a user gesture (a finger counts when it lifts), and the player can leave with Escape without the game being told; under `GameConfig::fullscreen = FullscreenPolicy::WHEN_ASKED.on_touchscreens()` it also enters at every tap while windowed, and with `.on_televisions()` at every key press, click or tap in a TV's browser; other hosts ignore that policy ([ADR 0080](../adr/0080-games-can-be-fullscreen-on-touchscreens.md), [ADR 0081](../adr/0081-games-can-be-fullscreen-on-televisions.md)). Android and iOS are always fullscreen and libretro leaves it to the frontend, so they ignore it. `SetCursorVisible` hides or shows the mouse cursor over the game on desktop and in browsers. `SetKeepScreenOn` holds the screen on with no player input until the game turns it off; it is off by default, and repeats do nothing ([ADR 0050](../adr/0050-keep-the-screen-on.md)). A browser holds it only while the page is visible, on secure pages of browsers with the Screen Wake Lock API, and libretro leaves it to the frontend. `ImportUserContent(UserContentImport::Files | Folder)` opens a browser file or folder picker on the next user gesture and copies the choice into `user://`; other hosts ignore it. `SampleFrameStages(FrameStageSampling::Start | Stop)` starts recording the host's frame stages with the next frame, or stops after this one and writes the record as CSV (the app's external files directory on Android, the temporary directory elsewhere), logging where; only a native host built with the engine's `frame-stages` feature records, and it reads no clock and stores nothing without that feature ([ADR 0066](../adr/0066-frame-stages-recorded-only-when-compiled-in.md)).

For diagnostics that the player should not see, log through `engine::log` (the re-exported `log` 0.4 facade, [ADR 0038](../adr/0038-log-facade-and-window-effects.md)) instead of `ReportError`: `engine::log::warn!("missing sound {name}")`. Each host installs a sink before `Game::new` at `Info` level: stderr on desktop and iOS, logcat with the matching priority on Android, the browser console (pages and engine Web Workers), and the libretro frontend's log, never its on-screen messages. Change the level with `engine::log::set_max_level`; a logger the game installs first is kept.

`RequestOutputSize` is interpreted per host:

| Host | Interpretation |
|---|---|
| wasm | Updates the engine-owned desired presentation size when the canvas is engine-created or unconstrained; authored page/container layout may override it. The host may allocate a higher-resolution physical backing store internally for crispness, clamped by host limits. Game code still uses logical coordinates and should not multiply sizes, pointer positions, or font sizes for host pixel scale. |
| native | Future host maps the request to a best-effort window client-size request; it never mutates the logical viewport. |
| libretro | Ignored; the frontend owns presentation size. The host submits a frame of the logical shape, at the size the core option "Output size" chooses (by default no larger than the screen, [ADR 0100](../adr/0100-libretro-frames-no-larger-than-the-screen.md)), with OpenGL drawing the scene of a frame smaller than the game larger and scaling it down linearly as "Output quality" chooses (by default 1.5 times, never above the logical size, [ADR 0101](../adr/0101-libretro-frames-smaller-than-the-game-are-supersampled.md)), and reports the logical aspect rather than baking host letterbox bars into video. |

The host runner owns the outer loop, input sampling, filesystem, audio output, and graphics context. The game owns progression and emits effects/requests through `ctx`.

Resources can be created and used in the same `frame(ctx)` call. `ctx.assets.load_image(path)` returns an `Image` handle you may immediately pass to `ctx.renderer.create_sprite(...)` — the sprite renders nothing until the image's bytes arrive (typically a frame or two later); after that it draws normally. `ctx.assets.load_audio(path)` returns a `Sound` handle you may immediately pass to `ctx.audio.play(sound, params)?` — the voice is queued and starts producing audio as soon as the active audio backend has installed the loader's payload. There is no deferred-creation rule and no framework-enforced readiness gate. (Strict-mode games — fighting / rhythm — may impose their own gate before allowing in-game `play()` calls; see *Audio Contract → Strict-mode note*.)

On wasm, browser diagnostics are console-first. Startup failures, frame errors, `HostEffect::ReportError`, asset fetch/decode failures, WebAudio unlock transitions, and shell import failures are written to the browser developer console with bounded flood limiting. The engine does not add a DOM error overlay or public diagnostics callback; game logs through `engine::log` go to the console unthrottled at their own level, and games that need in-game error presentation own that UI and can also emit portable `HostEffect::ReportError` messages.

The split is deliberate: **`Assets` owns I/O** (path → handle), **`Renderer` owns the runtime graph** (handle + init → drawable item), **`Audio` owns the playback API and voice state** (handle + params → playing voice), while the selected `AudioBackend` owns mixing / decode. Adding a new asset kind only touches `Assets`; changing how sprites batch only touches `Renderer`.

### Loading: Submit-and-Forget

All asset loading goes through `ctx.assets`. Each call returns a store-backed handle synchronously. **Loads are deduplicated by `(path, asset type)`**: calling `ctx.assets.load_image("bg.png")` ten frames in a row returns the same copied handle — only one `LoadRequest` is enqueued, only one fetch happens. This makes "load every frame" safe and lets a `Loader`'s dependent loads (via `LoadDeps`) share state across callers without bookkeeping.

```rust
let punch: Sound       = ctx.assets.load_audio("punch.wav");
let bg:    Image       = ctx.assets.load_image("bg.png");
let hud:   Font        = ctx.assets.load_ttf("hud.ttf");

// Generic dispatch: looks up the registered loader by file extension and asset type.
// SffArchive / SndArchive are `Handle<...Data>` typedefs the helper publishes.
let sff: SffArchive    = ctx.assets.load::<SffArchiveData>("chars/kfm/kfm.sff");
let snd: SndArchive    = ctx.assets.load::<SndArchiveData>("chars/kfm/kfm.snd");

// One-off raw archive access (tooling/tests only): raw seekable bytes.
let raw_sff: BinaryAsset = ctx.assets.load_binary("chars/kfm/kfm.sff");
```

The `load_audio`, `load_image`, and `load_ttf` shortcuts use the framework's default registered media loaders for common formats. `load_audio` covers WAV, OGG Vorbis, and MP3; WAV installs as resident PCM; OGG stays resident (decoded natively, or by the browser on wasm) unless it is longer than the resident cap, in which case it streams (the browser judges by the last page near the end of the file; the native and libretro hosts walk every page and stream any OGG whose whole length they can't establish, and a resident decode that outgrows the cap becomes a stream); native and libretro play OGG Vorbis in mono and stereo and refuse more channels at install; MP3 routes to resident or streamed native playback and streamed browser media according to host policy and size. Native MP3 decoding plays through the damage common players tolerate (bytes that are not frames before, between or after frames, a final frame cut short, frames whose bit reservoir is missing, packets that fail to decode) and logs a warning; a file without frames or whose format changes between frames fails to load. Libretro shares native software decoding. Paths name a source (ADR 0039): no prefix reads the game's content, `user://` content the player supplied, `app://` files shipped beside the program (ADR 0074; none under libretro, where such a load fails with `AssetSourceUnavailable`), and `name://` a source the game mounted with `Assets::mount(name, impl AssetSource)`. The engine reads no archive format; a game wraps its own zip or pack reader in an `AssetSource`, and relative dependencies stay in their parent's source. `..` may move up within a source. `GameConfig::asset_path_case = AssetPathCase::Insensitive` matches each component regardless of case (content authored on Windows), with an error when several names differ only in case. `probe` and `list` answer metadata queries as handles; `load_binary_range` reads part of a file (HTTP `Range` on the web, seeks elsewhere); `load_binary_mapped` loads a whole file as a read-only memory mapping where the host can map it, so a large file kept for a scene is not heap (ADR 0098): desktop, iOS, libretro, the GPU-less stick host, Android `user://` and APK assets stored uncompressed (`cargo rge apk --no-compress EXT`) map; a compressed APK asset, a mounted source without its own `read_mapped`, and the browser hand over a heap buffer instead, which `FileBytes::is_mapped()` reports, so a game reads large files in ranges there. Map only files that stay as they are: another program truncating a mapped file crashes the reader on Unix, and Windows can't delete or replace it while it is mapped; files the game rewrites load with `load_binary`. The web origin and the Android APK answer listings and case-insensitive lookups from `asset-index.txt`, written by `cargo rge asset-index <dir>` (and by `cargo rge web`). `user://` is where players put their own content: desktop `--user-content <dir>` or `RGE_USER_CONTENT` (else `user-content/` in the working directory), the app's `Documents` on iOS (shared through Finder and Files), the app's external files directory on Android (`Android/data/<package>/files`), `<system dir>/<storage id>/` under libretro, and the browser's origin private file system, filled by `HostEffect::ImportUserContent` and by files dropped on the canvas (`Assets::user_content_revision()` changes after each import). The game's own content can move too: desktop `--content <dir>` or `RGE_CONTENT_DIR` (else the working directory; a missing file's message says which one chose the root), and on the web `<meta name="rge-asset-base" content="/game/">`. Native and libretro load on two shared worker threads (`engine_core::host::load_workers`), so a large read never stalls a libretro frame. `load_binary` uses the built-in raw-byte `BinaryAssetData` fallback for any extension. `load_ttf` loads the font file (outlines/metrics) — text size is specified per-text-item at creation/mutation time, not at load time. `load::<T>` is the open-ended path: a game returns `SffLoader` from `Game::loaders()` once at startup and from then on every `assets.load::<SffArchiveData>("…sff")` runs that loader on the fetched bytes and yields a `Handle<SffArchiveData>` (typically aliased as `SffArchive`) — no engine changes needed. `load_indexed_image` does not exist as a shortcut because indexed pixel data has no universal file format (unlike audio, where WAV/OGG/MP3 are standard). Game-specific archive parsers register a `Loader`; use `load_binary` only for one-off preload/tooling code that parses raw bytes explicitly.

The wasm host runner includes request id, path, route/asset kind, URL/status where available, and an action hint in asset fetch/decode diagnostics. The common `404` hint is to serve the workspace root, not only `examples/wasm/`, so root-relative example asset paths resolve. These diagnostics do not change submit-and-forget loading: failed handles still settle through existing status/error APIs and `Game::frame` does not block on I/O or parsing.

Each built-in handle is a cheap `Copy` key into its runtime owner's store holding the loaded value:

```rust
enum AssetState<T> {
    Loading,                   // load request, parsing, or backend async install pending
    Installing(LoadedAsset),     // parsed payload queued for subsystem handoff
    Ready(T),                  // value available; ready to use
    Failed(std::sync::Arc<anyhow::Error>), // load / parse / install failed
}
```

Handles are typed: built-in `Sound`, `Image`, and `Font` are thin newtypes over store-backed keys. `BinaryAsset` and custom `Handle<T>` follow the same store-backed direction. Custom asset types are defined as plain data structs marked with `impl Asset for MyData {}`; the framework then provides `Handle<MyData>` as the loadable handle type. (See §6 for the trait shapes.)

The game typically does not check the state — it just uses the handle:

- `ctx.audio.play(punch, params)?` on a pending (`Loading` / `Installing`) sound queues a voice that starts the moment the audio backend installs the payload, assuming the active backend's start gate is open. On wasm before WebAudio unlock, a looping voice stays queued and starts on unlock, while a one-shot is dropped; `ctx.audio.is_unlocked()` reports the state. On a `Failed` sound it is a silent no-op.
- `ctx.renderer.create_sprite(SpriteSource::Image(bg), …)` on a pending image creates the sprite immediately; the renderer skips drawing it until the image is ready, then draws normally.

For cases where readiness needs to be observed explicitly (binary archives that must be parsed, screen-flow gates, progress bars), owner subsystems expose status/query methods such as `renderer.image_status(image)`, `renderer.font_status(font)`, and `audio.sound_status(sound)`. Custom handles should usually branch on `ctx.assets.readiness(handle)?`; `ctx.assets.status(handle)?`, `ctx.assets.get(handle)?`, and `ctx.assets.error(handle)?` remain lower-level direct queries, and `ctx.assets.unload(handle)?` releases the handle. Binary handles use `ctx.assets.binary_status(binary)?`, `ctx.assets.binary_error(binary)?`, one-shot `ctx.assets.take_binary(binary)?` (the loaded `Vec<u8>` itself, no copy), `ctx.assets.take_binary_range(binary)?` (a `BinaryRange` with everything a ranged read fetched, ADR 0048) or `ctx.assets.take_binary_mapped(binary)?` (a shared `FileBytes`, mapped after `load_binary_mapped` where the host could map; the first two refuse a mapped load with `BinaryAssetMapped` on every host rather than copy it to the heap, ADR 0098), and idempotent `ctx.assets.unload_binary(binary)?`. Unload also releases pending, failed, or taken binary entries and lets a later load request the same path again. Missing custom-loader failures remain deduplicated until explicit unload, even if a matching loader is registered later.

#### Non-blocking guarantee

`Game::frame(ctx)` never blocks on I/O or parsing. The framework only enqueues `LoadRequest`s on a queue the host runner drains; the worker fetches bytes and runs `Loader::load` off the game thread on worker-capable platforms, or through the host runner's between-frame load pump on single-threaded platforms. `Assets::prepare()` drains completed loads, flips pure data assets directly to `Ready`, and routes image/font/sound payloads into renderer/audio install queues. `Assets::prepare_renderer(&mut Renderer)` installs completed image/font payloads into renderer-owned CPU/resource state, then `Renderer::prepare()` validates retained renderer graph state; `Assets::prepare_audio(&mut Audio)` and `Audio::prepare()` finish audio backend installs. From the game's perspective, the only observable effect is that handles remain pending until they flip to `Ready` (or `Failed`) some number of frames after the `load_*` call.

**Completion ordering is not guaranteed.** Once decoding is parallel on a worker pool, completions come back in whatever order the worker produces them. `LoadDeps::load` does not block the parent load or force the parent handle to wait for child handles; it returns child handles that the parent output can store. For pure custom/data dependencies, game code gates on the parent/custom handles it needs to read. For renderer-backed image dependencies returned by `LoadDeps`, create sprites/atlases/regions from the pending `Image` handle once the metadata is ready instead of waiting for image readiness first.

#### Host runner ↔ framework: load channels

The first `load_*` (or `load::<T>`) call for a new `(path, asset type)` pair enqueues a `LoadRequest` on a channel the host runner wires once at startup; repeat calls return copies of the existing handle. Completed loads come back on a paired channel. The host's job is uniform regardless of asset kind: pull a request, fetch bytes for `request.path`, build `LoadDeps` from `Assets::dependency_requester()`, call `decode_load_request_with_deps(&request, bytes, deps)` on its worker/load pump, and push the resulting `CompletedLoad` back through `completions`.

```rust
pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

pub type LoadRequestId = u64;

pub struct LoadRequest {
    pub id:              LoadRequestId,
    pub path:            String,
    pub kind:            AssetKind,
    pub asset_type:      std::any::TypeId,
    pub asset_type_name: &'static str,
    pub route:           LoaderRoute,
    pub loader:          Option<BoxedLoader>,
}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: Result<LoadedAsset, std::sync::Arc<anyhow::Error>>,
}

pub enum LoadedAsset {
    Image(ImageData),
    Sound(SoundData),
    Font(TtfFontData),
    Binary(BinaryAssetData),
    Custom { type_id: std::any::TypeId, value: Box<dyn std::any::Any + Send + Sync> },
}
```

Host-runner-facing seam on `Assets`:

```rust
impl Assets {
    /// Take ownership of the load channels. Called once at startup by the
    /// reference host runner. Subsequent calls return `None`. The returned
    /// `requests` receiver and `completions` sender are wired to whatever
    /// worker/load pump the host owns — thread pool, async task, or
    /// synchronous loop.
    pub fn load_channels(&mut self) -> Option<LoadChannels>;

    /// `Send + Sync` dependency requester for the worker/load pump. It lets
    /// custom loaders request virtual-path dependencies without direct
    /// filesystem, renderer, or audio access.
    pub fn dependency_requester(&self) -> std::sync::Arc<dyn LoadDependencyRequester>;
}

pub struct LoadChannels {
    pub requests:    LoadRequestRx,    // host pulls requests
    pub completions: CompletedLoadTx,  // host pushes completions
}
```

Complete host runners ship a worker/load pump that consumes `requests`, fetches bytes through platform I/O, runs `decode_load_request_with_deps`, and pushes a typed `CompletedLoad` through `completions`. Native, wasm and libretro implement this; libretro currently uses std filesystem I/O. Frontend VFS transports remain future work. `Assets::prepare()` drains completions between frames. Loader errors and missing `(extension, asset type)` registrations resolve as failed asset state. Pure data payloads bind directly to the originating handle as `Ready(...)`; image/font/sound payloads briefly enter `Installing(...)` while being handed to the matching subsystem's prepare queue. `Assets::prepare_renderer(&mut Renderer)` flips image/font handles to `Ready(...)` or `Failed(...)` for renderer-owned install; image readiness means the renderer-owned CPU/resource data is ready for dependent resource creation, not proof that backend texture upload has already happened. `Assets::prepare_audio(&mut Audio)` and `Audio::prepare()` flip synchronously installed sound handles to `Ready(...)` or `Failed(...)` for active-backend rejection; async backend installs leave the sound handle `Loading` until `poll_installs` reports completion. Any voices / sprites already attached pick up immediately. **No `drain_load_requests` / `deliver_load` API on `Assets` — channels replace the per-frame method pair.**

For game authors on implemented hosts, this mechanism is invisible:
`engine::run!(MyGame)` and the native/wasm host crates handle channel wiring,
worker/task spawning, and completion drain.

**Where parsing lives.** `Loader::load` runs on the host runner's load worker/pump, not inside `Game::frame`. Native uses worker-capable loading. Wasm fetches asynchronously, then decodes built-in PNG/JPEG images in two engine-owned Web Workers (`ImageDecodeJob`, outside the game's worker limit; main thread when Web Workers are unavailable) and runs every other decode on the browser main thread from a time-budgeted queue (about 8 ms per browser task, at least one decode) so a burst of assets spreads over several frames; a single large asset still delays the frame it decodes in, and decodes slower than 50 ms are reported in the console. Libretro drains a bounded synchronous request pump between frames; an individual decode can still delay frame delivery. Prepare steps bind completed pure data and install already-parsed data into engine resources. Installing an image is cheap (pixels are shared, not copied); the GPU upload happens when the texture is first drawn, in that frame: what a frame draws always uploads, over the per-frame upload budget if it must, so it is never missing, and the frame takes longer instead (ADR 0069; `ctx.render_stats.texture_bytes_over_upload_budget` counts the excess). Prewarm requests are what the budget paces (ADR 0020). The game sets that budget and the resident budget (ADR 0042): `GameConfig::texture_budget: TextureBudget { upload_bytes_per_frame, resident_bytes }` (defaults 8 MiB and 64 MiB) at startup, and `renderer.set_texture_budget(..)` from the next frame on, for example a larger upload budget behind a loading screen. Content that must appear on the exact frame it is first used can be uploaded ahead: call `renderer.prewarm(&source)` for each source every frame of a loading screen until `renderer.has_pending_work()` is false (ADR 0033); it also stays true while an image a retained item or a request uses is still loading. Prewarm uploads only use budget the frame's real draws leave, and `ctx.render_stats.resident_texture_bytes` and `renderer.max_texture_size()` help size the working set.

**WebAssembly memory.** In a browser the program's memory only grows, and `std`'s allocator grows it by what each allocation needs, so loading tens of megabytes in pieces grows it many times; a browser that can't grow it in place (32-bit devices) copies the whole memory each time, which stalls frames for hundreds of milliseconds once it is large. A game that knows what it needs sets `GameConfig::web_heap = WebHeap::reserve_mebibytes(n)`: the web host grows the memory to that size once, first thing at startup on the page's thread (never in its Web Workers, which have memories of their own), and the allocator uses that space before growing again. Untouched reserved pages cost address space, not RAM; other hosts ignore the setting ([ADR 0083](../adr/0083-games-reserve-their-webassembly-memory-at-startup.md)).

**Icons.** `GameConfig::icon = Some(WindowIcon::png(include_bytes!(...)))` gives the desktop window its icon on Windows and X11, from one square PNG decoded when the window opens. An APK's launcher icon comes from the `icon`, `icon-foreground` and `icon-background` settings of `cargo rge apk` ([ADR 0104](../adr/0104-a-games-icon.md)).

**Streamed payloads** carry a `Read + Seek` stream so indexed archives (SFF, packed atlases) can extract individual entries without buffering the whole file in helper memory. A host runner that has only a buffer can wrap one in `std::io::Cursor<Vec<u8>>`. Hosts whose backing store is naturally non-seekable (e.g. a forward HTTP body) buffer the bytes first.

**Web fallback for streaming.** A web host runner is free to satisfy the seekable contract by buffering the whole fetched file into a `Cursor<Vec<u8>>`. That works correctly for any archive size that fits in memory but is not memory-optimal for very large SFFs. A range-backed `ReadSeek` (HTTP `Range` requests, IndexedDB-cached chunks, etc.) can be added later without changing the contract — only the host runner's byte-fetch implementation changes.

**Send bounds.** Public types across the load pipeline are unconditionally `Send + 'static` so they can flow worker→main through channels; types that are also *shared* require `Sync` on top. The exact split (declared in §6):

- `Send + 'static` (one-shot transfer): `StreamPayload`.
- `Send + Sync + 'static` (shared state — loader registry, asset cells, payload boxes): `Loader`, `AssetHandle`, `LoadedAsset`, `Asset` (marker on loader output value types).
- `'static` only (host-runner-owned, never crosses threads from the framework's perspective): `AudioBackend`. Concrete impls may hold non-`Send` resources (e.g. `WebAudioBackend`'s `AudioContext` / `AudioBuffer` JS handles); the host runner is responsible for any cross-thread plumbing it needs around them (see *Audio Contract* below).

These bounds are honest because **the load pipeline only carries pure Rust data.** Loader payloads are decoded PCM, encoded byte buffers, parsed structs — nothing JS-side. Backend-native handles (a Web Audio `AudioBuffer`, a native FMOD handle, a GPU texture descriptor) live entirely inside the backend implementation, indexed by opaque `BackendSoundId` / GPU resource ids stored in subsystem-owned sidecars. Those JS/native handles never enter asset state cells. We therefore do **not** rely on wasm-bindgen's auto-impls for `Send + Sync` (`JsValue` is `!Send + !Sync` in modern wasm-bindgen).

These are *capability* bounds — they enable native worker pools without forcing any work to actually cross threads. The game thread is still single-threaded; implemented hosts choose a real native worker pool or wasm `spawn_local` task, while libretro uses a synchronous loop. (If a future target opts into wasm shared-memory threads, the same bounds become real cross-thread requirements without an API change.)

#### Low-level escape hatches

For embedded assets, custom decoders, or in-memory generation, the consumer subsystems (`Renderer`, `Audio`) expose synchronous `create_*` constructors that take an already-prepared payload:

```rust
let img:  Image         = ctx.renderer.create_image(ImageData::Rgba8 { … })?;     // Ready
let idx:  IndexedImage  = ctx.renderer.create_indexed_image(IndexedImageData::new(w, h, indices)?)?; // Ready
let snd:  Sound         = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;         // Ready (Pcm path)
let font: Font          = ctx.renderer.create_ttf_font(ttf_data)?;                     // Ready
```

These cover three of the four `Assets::load_*` shortcuts (`load_audio` ↔ `create_sound`, `load_image` ↔ `create_image`, `load_ttf` ↔ `create_ttf_font`). `load_binary` has no `create_*` counterpart by design — its purpose is to ferry raw bytes in from outside the framework; if the bytes are already in memory, wrap them in a `Cursor<Vec<u8>>` and use them directly. These constructors are the right primitives for tests, baked-in default assets, or helper/game-thread code that has already parsed payloads. `Loader` implementations still return pure data and let `Assets::prepare` plus subsystem `prepare` handle installation. Font size is not part of font loading or creation — it's specified per-text-item at `create_text` / `update_text` time.

**Renderer `create_*` returns renderer-resource `Ready`** for decoded CPU payloads; backend texture upload may still be lazy and is not part of game-facing image readiness. **`Audio::create_sound` returns `Ready` synchronously for `SoundPayload::Pcm` on every backend.** For other payloads see the readiness rule in *Audio Contract* below — the only authoritative readiness check is `Audio::sound_status(sound)`.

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

On the implemented native desktop, Android, wasm and libretro hosts, the `engine::run!(MyGame)` macro emits
the platform shim that calls `Game::config()` → `Game::loaders()` → builds the
runtime → constructs `GameAdapter<MyGame>` → runs the frame loop. Game authors writing a
custom complete host runner read these methods directly and drive the internal
`GameAdapter<G>: HostAdapter` (see *Appendix B*).

### Graphics Reset Rules

After the host runner receives a context reset:

1. Renderer rebuilds GPU objects from CPU mirrors internally.
2. `adapter.on_graphics_reset(&mut ctx)?` forwards to `Game::on_graphics_reset(ctx)` — gives the game a chance to reassert presentation if it kept any state that depends on the GL context outside the renderer's mirrors. Most games leave this empty.
3. Normal `frame(ctx)` resumes.

Game state is not affected by graphics reset — the framework does not touch `Game` state. CPU-side resource mirrors and their private runtime-owner identity survive renderer backend reset, so retained asset handles (`Image`, `SpriteSheet`, `Font`, …) and ID-based items (`ItemId`, `LayerId`, …) stay valid across the reset.

Between a context loss and its restore, hosts keep calling `frame(ctx)` so gameplay, input, and audio continue; drawing is skipped and `ctx.render_stats` reports zeros. The wasm host handles real browser `webglcontextlost` / `webglcontextrestored` events this way: it makes no WebGL calls while lost, recreates its program and buffers on restore, and runs the sequence above, with the textures it draws re-uploaded on its first frame and prewarmed ones paced by the upload budget (ADR 0069).

`HostEffect::RequestGraphicsReset` is a diagnostic/simulated context-loss request. If a host runner supports it, it follows the same reset sequence above; if the platform cannot simulate reset, the host may report an error or ignore the request.

If the platform permanently destroys the graphics context (app killed, EGL surface torn down), the host runner drops renderer-owned GPU state directly. The game is not running after this point — no game notification is needed.

### Frame Pacing

The framework does **not** own pacing; it reports it ([ADR 0037](../adr/0037-frame-time-pacing-and-focus.md)).

- `ctx.time.pacing()` is `FramePacing::Fixed { hz: 60 }` on libretro (one `frame(ctx)` per `retro_run()`, constant `dt`) and `FramePacing::Variable` on desktop, mobile, and browsers (frames follow vsync or `requestAnimationFrame`).
- `ctx.dt` is the frame step, capped at `engine_core::host::MAX_FRAME_DT` (250 ms). Libretro supplies 1/60 second from the first frame. Desktop and phone hosts start at zero. A browser can advance its clock while startup waits for storage. Variable-rate hosts reset after a hidden or suspended gap. Losing focus alone need not reset the clock.
- `ctx.time.elapsed()` is monotonic time since startup (not capped), and `ctx.time.unix_time()` is wall-clock time; both work on `wasm32`, where `Instant` and `SystemTime` panic.
- `ctx.focused` is false while the window or page is unfocused or hidden, or an Android app is paused; libretro is always focused. The engine does not pause the game.
- Native desktop relies on vsync; when the swap interval cannot be set it waits until the next display interval (the monitor's refresh rate, else 60 Hz) instead of spinning.

Game logic that wants a fixed-rate simulation runs one tick per frame under `Fixed` pacing and its own accumulator under `Variable` — that's a game concern, not a framework one.

### Threading

Decided in [ADR 0022](../adr/0022-threading-and-workers.md). The game thread is single-threaded: `Renderer` and `Audio` are not `Send`/`Sync`-safe across threads, and `Game::frame` is invoked sequentially. Native loaders use worker-capable loading and wasm uses a `spawn_local` browser task. Libretro uses a synchronous load pump. Software-mixer audio output is host-runner-shaped: on native desktop a sound thread mixes into an output ring that the `cpal` callback drains ([ADR 0108](../adr/0108-sound-is-mixed-on-its-own-thread.md)). The libretro host is push-style: it calls `Audio::fill` inline in `retro_run` and submits the result via `audio_batch_cb`. These arrangements are host-runner-internal; `Audio` itself stays single-threaded.

Host runner services communicate with the game only through `ctx` fields and the asset handles `Assets` returns. They never call into `Renderer`, `Audio`, or game state from another thread.

### Background Workers

Decided in [ADR 0022](../adr/0022-threading-and-workers.md). A `Worker` is an
actor: private state, one message at a time, and no shared memory with the
game. Messages are `WorkerMessage` values (`serde` `Serialize +
DeserializeOwned + Send + 'static`).

```rust
pub trait Worker: Sized + 'static {
    const NAME: &'static str;            // [A-Za-z0-9._-], `engine.` reserved
    type Start: WorkerMessage;
    type In: WorkerMessage;
    type Out: WorkerMessage;
    fn start(start: Self::Start, out: &mut Outbox<Self::Out>) -> anyhow::Result<Self>;
    fn receive(&mut self, message: Self::In, out: &mut Outbox<Self::Out>) -> anyhow::Result<()>;
}

pub trait Job: 'static {                 // stateless one-in, one-out work
    const NAME: &'static str;
    type Input: WorkerMessage;
    type Output: WorkerMessage;
    fn run(input: Self::Input) -> anyhow::Result<Self::Output>;
}

fn workers(registry: &mut WorkerRegistry) {      // in impl Game
    registry.add::<PhysicsServer>();
    registry.add_job::<MeasureLevel>();
}
let mut physics = ctx.workers.spawn::<PhysicsServer>(bodies)?;   // WorkerHandle<_>
physics.send(Step { dt })?;            // Err(MailboxFull | Failed | Encode); can_send()
let newest = physics.latest();         // also next_message(), messages(), pending()
let mut pool = ctx.workers.pool::<MeasureLevel>(2)?;             // JobPool<_>
let id: JobId = pool.submit(file_bytes)?;
for (id, result) in pool.finished() { /* Result<Output, String> */ }
```

- Replies are collected by `Workers::pump`, which hosts call once before each
  frame, so readable messages are fixed for the whole `Game::frame` and a
  reply arrives in a later frame than its message. Ordering is FIFO per
  worker in each direction; arrival frames are not deterministic.
- `MAX_WORKERS` (8) live workers per game, counting pool members; each has a
  `WORKER_MAILBOX_CAPACITY` (64) of unhandled messages. Dropping a handle or
  pool stops its workers after their current message.
- An error or panic in `start`/`receive` stops the worker with
  `WorkerStatus::Failed(reason)`; queued messages are dropped. A job's error is
  its result; jobs queued on a panicked pool worker finish with an error.
- Workers cannot reach `Renderer`, `Audio`, `Assets`, `Storage`, or the
  filesystem. Spawning an unregistered type fails with `NotRegistered` on every
  host.
- Hosts: native desktop, Android, iOS, and libretro run one OS thread per worker and move values
  without encoding (`ThreadExecutor`); exit waits for current messages
  (libretro up to 30 s, because the frontend may unload the core). Wasm runs
  each worker in a module Web Worker that instantiates the page's compiled
  `WebAssembly.Module` and starts the worker by name from `Game::workers`;
  messages are postcard bytes in transferred `ArrayBuffer`s. When Web Workers
  cannot start (for example a CSP that blocks them) wasm falls back to the
  inline executor on the main thread with a console warning.
  `Workers::inline(registry)` uses that executor for tests and always encodes.
  `ctx.workers.run_in_background()` is `false` wherever workers run on the
  game thread, for a game that would rather stop than do their work in its
  frames.
- Worker-to-worker channels and shared memory (`SharedArrayBuffer`) are out of
  scope; messages go through the game thread.

### Host Runner Services (Seams)

Complete host runners wire all of the seams below internally. Native and wasm do
so today; libretro also drives the adapter. Game authors only see `ctx` on
implemented hosts. The seams are documented for future hosts and for anyone
porting to a new platform (see *Appendix B*).

```rust
// Input sampling: the host runner feeds raw key, pad, and system-key changes
// to `engine_core::host::input::HostInput` (see §6), which writes
// `ctx.input: &SampledInputs` through the game's `ctx.input_bindings`.

// Runtime composition: one RuntimeBuilder gives all three facades the same
// private resource owner. Each part can be taken exactly once.
//   let mut runtime = engine_core::host::RuntimeBuilder::new()?;
//   let mut assets = runtime.take_assets()?;
//   let renderer = runtime.take_renderer(renderer_config)?;
//
// Audio backend: the host runner picks the platform-appropriate AudioBackend
// and takes the audio part with it, e.g.
//   let audio = runtime.take_audio_with_backend(
//       config,
//       Box::new(SoftwareAudioBackend::new(config)?),
//   )?;
// After the third successful take the builder releases its own owner reference;
// facade lifetimes alone then determine store teardown. The game sees only
// `ctx.audio` with the same API regardless.

// Audio output (software mixers only): the host runner drives `Audio::fill`
// according to the platform model.
//   - cpal on desktop: pull. `SoftwareAudioBackend::split` gives the mixer
//     to a sound thread, which keeps a PCM ring filled; the callback drains
//     it. `Audio` itself stays !Send, and its `fill` is not called.
//   - libretro: push. Each `retro_run`, the host runner calls
//     `Audio::fill(&mut buf)` itself and submits the result via
//     `audio_batch_cb(&buf, frames)`. Silence must still be submitted
//     when nothing is queued — required to advance the frontend's
//     audio clock.
// WebAudioBackend's fill is a no-op; output is driven by the browser's
// audio graph.

// Loaders: registered at startup from `Game::loaders()`. The framework ships
// defaults for PNG/JPEG/WAV/OGG/MP3/TTF/binary; the game adds more by returning them
// from `Game::loaders()`. Third-party crates publish loader impls for
// custom formats (SFF, SND, …).

// Load channels: the host runner reads `LoadChannels { requests, completions }`
// from `Assets::load_channels()` once at startup. Its worker drains
// `requests`, fetches bytes via the platform's I/O, runs `Loader::load`
// on the host runner's worker/load pump, and pushes typed `CompletedLoad`s back through
// `completions`. `Assets::prepare` drains the completions channel between frames.

// Workers: the host runner builds `Workers::new(WorkerRegistry::for_game::<G>()?,
// executor)` (`engine_core::host::thread_workers::<G>()` on threaded hosts),
// passes `ctx.workers`, calls `workers.pump()` before each `HostAdapter::frame`,
// and `workers.shutdown(timeout)` before exit.

// Storage: the host runner builds `engine_core::host::StorageDriver::start(
// config.storage_id, G::storage().unwrap_or(host_default))`, waits for
// `poll_load` before `GameAdapter::new`, passes `ctx.storage`, calls
// `driver.pump(&mut storage, dt)` after each `HostAdapter::frame`, and calls
// `finish_storage_blocking` on exit where the platform allows blocking.

// Subsystem prepare: between frames the host runner calls `Assets::prepare`
// to settle completed pure-data loads and route image/font/sound payloads,
// then `Assets::prepare_renderer`, `Assets::prepare_audio`,
// `Renderer::prepare`, and `Audio::prepare` to install routed payloads into
// engine resources. Image readiness is renderer CPU/resource readiness;
// backend texture upload may remain lazy.
```

A host runner implements input sampling, picks an `AudioBackend`, plumbs the platform's audio output to `Audio::fill` (directly inside `retro_run` on libretro; through a `Send`-able shim shared with the platform audio callback thread on standalone), wires `LoadChannels` to its worker/load pump, and runs the per-frame sequence: `HostInput::sample_into` with the game's `InputBindings` into the retained frame input → `InputResolver::resolve` named actions in place → load request drain → `Assets::prepare` → graphics-reset handling if pending → `Assets::prepare_renderer` → `Assets::prepare_audio` → `Renderer::prepare` → `Audio::prepare` → `Workers::pump` → `HostAdapter::frame` → saved-data `StorageDriver::pump` → software-mixer audio-output pump if the backend needs one → check that a platform drawable/current framebuffer is available → compute the frame `ProjectionFit` and drawable-only `engine_gl::GlFrameTarget` → `engine_core::host::begin_render_frame` into the run list the host keeps from frame to frame, which is rewritten only where layers changed and names those runs (ADR 0087) → `engine_gl::LayerRunCache::build_frame`, which looks only at those runs while it holds what the previous fill listed, and calls `engine_core::host::extract_run_into` only for runs whose key, stamp, or texture residency changed and `extract_prewarm_into` for prewarm requests (a simpler host may instead call `extract_render_primitives_into` and `BatchPlanner::build_frame_with_prewarm_into` with the scratch's `drawn()` and `prewarm()` every frame; `build_frame_into` takes every primitive as drawn, so a repeat of its frame draws nothing and uploads nothing ahead) → `engine_gl::SubmissionPlanner::plan_frame_into` with the current renderer clear color (or `None` for a `ClearMode::Never` frame drawn into the kept offscreen image, and `plan_repeat_frame_into` for a repeated one, ADR 0060), buffer capacity mirrors, and retained submission scratch → plan texture residency for the submission's drawable batches → apply semantic buffer actions, framebuffer/clear/state commands, texture actions, and named-unit draw commands → commit only successfully applied buffer and texture side effects → report whether every buffer action was applied (`LayerRunCache::commit_uploaded` or `forget_gpu`), release the cache's texture snapshots and clear submission and texture scratch contents before propagating draw errors → apply host effects. Surface-unavailable frames use the explicit skip paths, clear scratch, emit no GL commands, do not age texture residency, and do not mutate buffer capacity mirrors. The wasm host follows this retained shared submission-planning sequence while keeping WebGL handles and browser context details host-local; custom host runners should follow the same scratch sequence. Runtime game code communicates with the host runner only through `ctx` fields and the asset handles returned by `ctx.assets.load_*` / `ctx.assets.load::<T>` calls — it never touches `LoadRequest`, `CompletedLoad`, the decoder registry, any `AudioBackend` type, or `engine_gl` planning types directly. Normal game authors register loaders at startup through `Game::loaders()`; custom host runners forward those loaders into `Assets` during runtime construction. There is no separate `Filesystem` trait in the public framework API.

### Resource Lifetime

The framework **does not** model screen scopes, asset bundles, or "rooms." Lifetime management is split by resource kind:

- **Asset handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, `Atlas`, `Font`, `BinaryAsset`) are store-backed. Built-in handles are slim `Copy` keys into one per-runtime store shared by the facades created from a `RuntimeBuilder`. Owner subsystems provide explicit unload/destroy calls such as `Renderer::unload_image`, `Renderer::unload_font`, `Renderer::destroy_sprite_sheet`, `Renderer::destroy_sprite_region`, `Renderer::destroy_atlas`, and `Audio::unload_sound`.
- **Items, layers, and groups** (`ItemId`, `LayerId`, `AudioGroupId`) are owner-tagged IDs with explicit `destroy_*` and cascading + idempotent semantics. They model retained per-frame state (a sprite slot in a layer, a voice grouping for batch-stop) rather than reusable assets.
- **`PlaybackHandle`** is an owner-tagged event-scope handle for one voice, not a resource. `pause`, `resume`, `stop`, and `set_params` on a finished, stopped, failed, suppressed, unknown, or foreign playback handle are accepted no-ops. `audio.playback_status(handle)` reports `Queued`, `Playing`, `Paused`, or `Stopped` as of the last `Audio::prepare`; every backend turns a non-looping voice that played to its end into `Stopped`, so games can sequence music or keep a priority sound from being interrupted without guessing durations.

**Rules:**

1. **Asset handles are store-backed keys.** Cloning or copying an `Image`/`Sound`/etc. handle does not own the underlying resource. Owner subsystems keep resources live until explicit unload/destroy calls remove them; stale generation checks prevent old copied handles from resolving to reused entries. `BinaryAsset` is the one-shot exception to repeatable access: `take()` consumes the handle and drains the byte buffer; later calls on sibling copies return `Err(BinaryAssetTaken)`.
2. **Items / layers / groups have explicit `create_*` + `destroy_*`** with cascading + idempotent destruction:
    - `renderer.destroy_layer(layer)` destroys all items in that layer. Referenced resources remain live until their explicit unload/destroy operations.
    - `audio.destroy_group(group)` stops all active voices in the group and invalidates the group ID; referenced `Sound` resources remain live.
    - `renderer.destroy_item(item)` removes a single retained item without implicitly unloading its source resource.
3. **Idempotent destroy.** Destroying an already-destroyed or unknown ID returns `Ok(())`. The M.U.G.E.N helper can tear down a screen by destroying its parent layer without first checking whether each child is still alive. Playback-handle operations such as `audio.pause(handle)?`, `audio.resume(handle)?`, `audio.stop(handle)`, and `audio.set_params(handle, params)?` on a finished/unknown `PlaybackHandle` are also no-ops.
4. **Stale IDs never panic.** Any non-idempotent operation on a destroyed/unknown ID returns `Err(StaleHandle)`:
    ```rust
    renderer.destroy_layer(menu_layer)?;          // wipes children
    renderer.destroy_layer(menu_layer)?;          // Ok — idempotent
    renderer.update_sprite(stale_sprite_id, m)?;  // Err(StaleHandle)
    ```
5. **Asset handles can go stale after explicit unload/destroy.** A live `Sound` handle remains usable across `Loading`, `Installing`, `Ready`, and `Failed` states (with the queued / playing / no-op semantics described in *Audio Contract*). After `Audio::unload_sound(sound)`, non-idempotent operations on that copied handle return `Err(StaleHandle)`. Generation checks prevent stale handles from resolving to reused entries.
6. **Sharing assets across screens is free.** Two layers can hold sprites whose `SpriteSource` copies the same `Image`. Tearing down either layer leaves the explicitly managed image resource live; calling `Renderer::unload_image` removes every dependent drawable across layers.
7. **Runtime owners never mix.** Non-idempotent use of a foreign built-in handle or renderer/audio ID returns a context-wrapped `StaleHandle` before side effects. Foreign unload/destroy and playback transport remain no-ops. Custom hosts avoid foreign handles by taking every facade from one `RuntimeBuilder`.

This keeps the framework minimal while letting the M.U.G.E.N layer build whatever screen / scope policy it wants on top — without manual reference-counting bookkeeping for shared assets.

### Screen Lifecycle (Game Layer Only — Not in Core)

The core framework does **not** include a `Screen` trait.

**Reason:** Most games manage their own screen/state stack inside their `Game` impl. Adding a formal `Screen` abstraction makes the framework more complex without adding enough value for everyone.

**Simpler model (recommended):**
- Your `Game` impl owns a state machine (current screen/state).
- Inside `frame(ctx)`, you delegate to the current state — both for advancing simulation and for updating the renderer.

If a game wants a reusable screen stack, it can implement one **on top** of the core `Game` trait (as a separate crate or module). The cascading-destroy rule above makes per-screen layers a clean teardown unit.

### Audio Contract

Audio uses a retained, direct-call model with store-backed `Sound` handles. The game loads sounds via `ctx.assets.load_audio(path)` (or builds them from an in-memory `SoundPayload` via `ctx.audio.create_sound(payload)`), plays them, and optionally stops them — all by calling methods on `ctx.audio` inside `frame`. Game code sees a single uniform API regardless of platform; the actual mixing / playback / decode is owned by an `AudioBackend` chosen by the host runner at startup.

**Audio backend is host-runner-side.** `Audio` is constructed off-frame with the backend chosen by the active host runner. Game code supplies `AudioConfig` through `Game::config()`, but it never imports a concrete backend and never branches on the platform. The current implemented audible backends are native desktop and wasm:

- **`SoftwareAudioBackend`** — shared native/libretro software mixer in `engine-audio`; the native host separately owns the `cpal` output bridge. Accepts resident `SoundPayload::Pcm`, decodes resident encoded OGG through a worker, routes WAV fixtures to resident PCM, and streams long MP3 and OGG payloads through a decoder worker per voice (which also applies loop regions) without making game code platform-specific. Resident decode submission uses a nonblocking, job-and-encoded-byte-bounded removable queue. Canceling queued work drops its payload promptly; canceling active work signals an atomic token checked between OGG packets; completion storage is bounded by the same accepted-job cap. Native streamed playback allows at most 16 active-or-retiring decoder workers. A direct `Audio::play` for a ready stream returns a contextual error at capacity with guidance to stop or wait for an existing stream before retrying. A playback already accepted while its sound was loading remains queued if host preparation encounters that capacity and retries through bounded preparation work; it starts after a worker join is acknowledged and frees a slot instead of failing host preparation. Stream cancellation is cooperative at codec-operation and bounded transport-wait boundaries; teardown joins accepted workers but does not promise a hard wall-clock shutdown deadline while a codec operation is in flight. Pause is a per-voice state bit plus preserved sample cursor: `fill` skips paused voices without advancing their cursor, and resume continues from the saved cursor. The native host runner calls `Audio::fill` between frames with sample counts derived from elapsed frame time to advance a bounded PCM ring without tying playback speed to redraw frequency; the OS audio callback drains that ring and records callback, drain, underrun, drop, non-zero sample, and stream-error diagnostics for smoke verification. Real-device audio smoke requires non-zero callback output with no dropped output samples or runtime stream errors. Startup failures for missing devices, permissions, unsupported formats, stream build, or stream start are actionable errors and do not fall back to silent playback.
- **Libretro software mixer** — `engine-audio` shares PCM, resident OGG and streamed MP3/OGG behavior with native; frontend output is stereo signed 16-bit PCM.
- **`WebAudioBackend`** — bridge to browser audio. Accepts resident `SoundPayload::Pcm` (uploaded to an `AudioBuffer` synchronously), resident `SoundPayload::Encoded` (decoded via `AudioContext.decodeAudioData` — asynchronous; the resulting `AudioBuffer` is stored backend-internally), and streamed compressed music payloads (played through browser media elements, with Blob URLs for buffer-backed sources). Resident pause/resume recreates one-shot `AudioBufferSourceNode`s from preserved logical offsets; streamed pause/resume uses `HTMLMediaElement.pause()` / `play()` and resolves asynchronous resume promises through backend playback events. Browser audio starts locked on many browsers; the wasm backend suppresses playback requested before unlock, logs an actionable console diagnostic, and does not queue those old requests for a later burst. Authors should trigger the sound action again after the page/canvas receives a user gesture and WebAudio unlock succeeds. `Audio::fill` is a no-op — the browser owns output. Default for wasm.

`WebAudioBackend` uses backend-internal caps for pending `decodeAudioData` jobs, pending encoded bytes, accepted decoded resident bytes, pending media installs, streamed sounds, Blob-backed stream size, and per-frame install completions. `decodeAudioData` cannot be aborted: cancellation is immediate logically, but a started decode retains its job and encoded-byte charge until the promise settles. The task checks cancellation before starting browser decode; cancellation after start drops the resulting `AudioBuffer` in the task and records only a small bounded cancellation completion. Media-element and Blob resources that can be physically released are canceled immediately. These rules protect browser memory and frame time without claiming that an unabortable browser operation freed physical capacity early or adding game-facing configuration knobs.

**Known limits of the software backend's decoders** (native and libretro; `symphonia` 0.6, ADR 0090), each with what a game does about it: OGG Vorbis with more than two channels is refused with "OGG Vorbis with N channels: the engine plays mono and stereo", at install when the file begins with its identification page, as ordinary files do, and otherwise where the demuxer opens it (a resident sound ends `Failed`, a streamed one fails when played); the previous decoder loaded a short one and played its first two channels, front left and centre, and refused a streamed one: re-encode to stereo. A stereo Vorbis mapping with two coupling steps decodes wrongly, without an error (the decoder undoes the steps in order where the Vorbis specification undoes them in reverse); no encoder tested writes it: re-encode with libvorbis if a stereo OGG sounds wrong only here. A streamed MP3 trusts its Xing or Info frame count, so one written short ends early: rewrite the header or re-encode. An OGG loop decodes from the start on every wrap when it starts in a later chained link, or anywhere when the first link has a damaged page or the file has bytes before its first page; a loop that starts in an intact first link seeks: re-encode to one clean stream. A streamed sound with a loop region of a few frames is mostly silence (each pass reaches the mixer as its own chunk of a few frames, and a fill drains only a few): keep such a sound short enough to be resident, or push PCM. The engine does not bound the memory the Vorbis setup allocates (the resident PCM budget does not cover it): a crafted header can ask for tens of MiB and a failed allocation aborts, whether the file is bundled or downloaded, so OGG files should come from a trusted encoder or be re-encoded before shipping, and files from players or the network be validated first.

A third party can write an `AudioBackend` for a target the framework hasn't seen yet (FMOD, Wwise, AAudio direct, …) and game code doesn't change.

**`AudioConfig` is game-supplied and host-runner-consumed:**

```rust
#[derive(Default)]
pub struct AudioConfig {
    pub sample_rate: u32,   // PCM output rate, e.g. 48_000
    pub channels:    u16,   // 2 = stereo
}
```

`AudioConfig` describes the software-mixer output format. On native desktop and iOS it is a request: the host opens the default output device in this format when the device takes it, else in one the device prefers, and builds the mixer and the bounded output ring for the format that opened (ADR 0105). Libretro consumes mono/stereo config and the sample rate through its frontend push model. Graph-based backends like `WebAudioBackend` ignore it (the browser controls output rate). The framework does not assume a tick rate; a software-mixer host decides how often `Audio::fill` is called and how many samples are produced per call. Native refills its platform audio shim once per game-thread frame; the libretro runner fills once per `retro_run`.

**`SoundPayload` and the loader/backend axis.** `Audio::create_sound` takes a `SoundPayload`:

```rust
#[derive(Clone)]
pub enum SoundPayload {
    /// Pre-decoded interleaved PCM. Accepted by every audible backend; installs synchronously.
    Pcm(DecodedPcm),
    /// A game-fed stream (`Audio::create_pcm_stream`); the backend keeps a
    /// buffer of this format that `AudioBackend::push_pcm` fills.
    PcmStream(PcmStreamConfig),
    /// Encoded bytes; the active backend decodes on install.
    /// `mime` is a hint (e.g. "audio/wav", "audio/ogg") — backends may sniff bytes.
    /// Some future backends may decode synchronously; software mixers may reject Encoded
    /// entirely; some decode asynchronously (WebAudioBackend uses
    /// `decodeAudioData`). See the readiness invariant below.
    Encoded { bytes: Vec<u8>, mime: &'static str },
    /// Streamed encoded audio. Produced by built-in long compressed music loads;
    /// raw source mechanics are backend-facing and not normal game code.
    Streamed { source: StreamedAudioSource, mime: &'static str },
}

pub enum StreamedAudioSource {
    Url(String),
    Bytes(std::sync::Arc<[u8]>),
}
```

`SoundPayload::Pcm` is the universal resident variant future backends must accept. Direct `Audio::create_sound(SoundPayload::Pcm(...))` returns a `Ready` `Sound` when the active backend supports synchronous PCM install; loaded PCM payloads become `Ready` on the `Audio::prepare` tick that installs them. `SoundPayload::Encoded` exists so a registered loader can skip a redundant decode when the active backend can do better natively (e.g. on wasm, hand OGG bytes straight to `decodeAudioData` instead of decoding to PCM in Rust). `SoundPayload::Streamed` is for compressed music that should avoid full PCM residency; byte-backed streams use one immutable `Arc<[u8]>`, so framework state and host backends clone only shared ownership rather than the compressed file. Byte-backed MP3 streaming is implemented today through native desktop decoder workers and wasm browser media playback. Game code normally does not construct streamed payloads directly; it calls `ctx.assets.load_audio("level-theme.mp3")` and the loader/backend choose resident vs streamed storage. If the active backend rejects the variant, `create_sound` returns `Err` synchronously; if the variant is accepted but install is async, the `Sound` starts in `Loading` and flips to `Ready` once `Audio::prepare` drains the backend's `poll_installs`.

Built-in audio routing is predictable:

| Asset | Installed form |
|---|---|
| WAV under the resident cap | Resident PCM `Sound` |
| OGG on native desktop | Resident PCM `Sound` decoded by the native worker; longer than the resident cap (by its last page's granule position), a streamed `Sound` through a bounded decoder worker |
| OGG on wasm | Resident encoded `Sound` decoded by browser `decodeAudioData`; long OGG streams through browser media playback |
| Path-backed MP3 on wasm | Streamed `Sound` through browser media playback |
| Short MP3 under the resident cap on native desktop | Resident PCM `Sound` decoded by the native worker from the frames the loader found (ADR 0090) |
| Long MP3 on native desktop | Streamed `Sound` through a bounded decoder worker |
| OGG/MP3 on libretro | Shared software backend: short OGG/MP3 resident, long OGG/MP3 streamed |
| Long uncompressed WAV over the resident cap | Failed load; use short WAV for SFX or compressed MP3/OGG for music |

**No `SoundPayload::Backend` variant.** Backend-native handles (e.g. a Web Audio `AudioBuffer` ref) live entirely inside the backend's private state, indexed by `BackendSoundId`. They are never embedded in `SoundPayload`, never carried across `LoadedAsset`, and never appear in framework-owned asset cells. This keeps the load pipeline pure Rust end-to-end.

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopRegion { /* private fields */ }
impl LoopRegion {
    // `start..end`, `start..` (loops through the end of the sound), or `..end`.
    pub fn seconds(range: impl std::ops::RangeBounds<f32>) -> anyhow::Result<Self>;
    // Sample frames at the sound's own rate; `start..=last` also works.
    pub fn frames(range: impl std::ops::RangeBounds<u64>) -> anyhow::Result<Self>;
    pub fn start_frame(self, sample_rate: u32) -> u64;
    pub fn end_frame(self, sample_rate: u32) -> Option<u64>;       // None = end of sound
    pub fn start_seconds(self, sample_rate: u32) -> f64;
    pub fn end_seconds(self, sample_rate: u32) -> Option<f64>;
    // Resolves an open end and checks the range against the sound (backends use this).
    pub fn frame_range(self, sample_rate: u32, total_frames: u64) -> anyhow::Result<std::ops::Range<u64>>;
}

pub struct PlayParams {
    pub volume:  f32,                  // 0.0..=1.0
    pub pan:     f32,                  // -1.0..=1.0
    pub pitch:   f32,                  // 1.0 = normal; affects speed
    pub looping: bool,
    pub loop_region: Option<LoopRegion>, // intro->loop region, resident or streamed
    pub group:   Option<AudioGroupId>, // for batch stop
}

impl Default for PlayParams { /* volume = 1.0, pan = 0.0, pitch = 1.0, looping = false, loop_region = None, group = None */ }
impl PlayParams {
    pub fn volume(self, volume: f32) -> Self;
    pub fn pan(self, pan: f32) -> Self;
    pub fn pitch(self, pitch: f32) -> Self;
    pub fn group(self, group: AudioGroupId) -> Self;
    pub fn looped(self) -> Self;                 // whole-clip loop; clears loop_region
    pub fn loop_region(self, region: LoopRegion) -> Self; // implies looping
    pub fn one_shot(self) -> Self;               // clears loop_region
}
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
let handle: PlaybackHandle = ctx.audio.play(
    punch,
    PlayParams::default().volume(1.0).group(p1_voice),
)?;

// Adjust / pause / resume / stop a single voice.
ctx.audio.set_params(handle, new_params)?;
ctx.audio.pause(handle)?;
ctx.audio.resume(handle)?;
ctx.audio.stop(handle);

// Batch-stop every active voice in a group.
ctx.audio.stop_group(p1_voice)?;

// Group destroy: stops members and invalidates the group ID.
ctx.audio.destroy_group(p1_voice)?;   // idempotent
```

Use `Audio::unload_sound(sound)` to explicitly remove a built-in sound resource. Unload is idempotent, tears down backend sidecars, and stops or finishes queued/active playbacks using that sound.

#### Play-on-loading semantics

`audio.play(sound, params)?` returns a `PlaybackHandle`. It does not fail because of the sound's load state; the voice's behavior depends on that state at the moment of the call and on whether the active backend's start gate accepts playback:

| State at `play()`        | Voice behavior                                                                  |
|--------------------------|---------------------------------------------------------------------------------|
| `Ready`                  | Voice starts producing audio on the next mix block (or the next browser graph tick on `WebAudioBackend`). |
| `Loading` / `Installing` | Voice is queued. The voice starts once `is_ready()` flips. For sounds loaded through `Assets`, that means fetch + parse/decode + backend install have all finished. For direct `create_sound` async payloads, that means the backend install has completed. The handle is valid throughout. |
| `Failed(err)`            | Voice is a no-op (silent, finishes immediately). Diagnostic available via `Audio::sound_error(sound)`. |

The table above assumes the backend start gate is open. On wasm before WebAudio unlock ([ADR 0034](../adr/0034-loop-regions-in-frames-on-every-sound.md)), `play()` keeps a looping voice (`looping` or a loop region) `Queued` and starts it in the first `prepare` after the unlock, so title music needs no game code. A one-shot is suppressed: its handle reports `Stopped` and never starts, because a sound effect that plays late would be wrong. The console reports suppressed one-shots. `Audio::is_unlocked()` is false until the unlock, and always true on other hosts.

`pause`, `resume`, `stop`, and `set_params` are accepted at any state. A `pause()` on a queued voice gates backend start until `resume(handle)?` clears the pause; if the sound is already ready, resume starts the queued voice through the normal backend path. A `stop()` on a queued voice cancels it before it ever produces audio.

Loop regions are captured at `Audio::play` time. `Audio::set_params` can update live-adjustable fields such as volume, pan, pitch, group, and whole-clip looping for voices that started without a loop region, but it cannot add, replace, or clear a captured loop region for queued or active playback. Choose `PlayParams::default().loop_region(region)` in the original `play` call; calling `set_params(handle, PlayParams::default().loop_region(region))` later is treated as a live-parameter update with no loop-region change, not as a request to start intro->loop playback.

`PlaybackHandle`s are allocated by `Audio` on every successful `play()`. If `PlayParams::group` names a destroyed or unknown `AudioGroupId`, `play()` returns `Err(StaleHandle)` and does not allocate a handle. Once a voice has finished (naturally when a backend reports it, via `stop`, browser pre-unlock suppression, or because the sound failed to load), `pause`, `resume`, `stop`, and `set_params` on its handle are no-ops that return `Ok(())` where applicable. `stop` remains destructive: `resume` after `stop` does not resurrect the voice; call `play` again to start from the beginning.

Pause and resume a playback handle:

```rust
struct MyGame {
    bgm: Sound,
    bgm_handle: Option<PlaybackHandle>,
    bgm_paused: bool,
}

impl MyGame {
    fn toggle_bgm(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let handle = match self.bgm_handle {
            Some(handle) => handle,
            None => {
                let handle = ctx
                    .audio
                    .play(self.bgm, PlayParams::default().volume(0.7).looped())?;
                self.bgm_handle = Some(handle);
                return Ok(());
            }
        };

        if self.bgm_paused {
            ctx.audio.resume(handle)?;
        } else {
            ctx.audio.pause(handle)?;
        }
        self.bgm_paused = !self.bgm_paused;
        Ok(())
    }
}
```

`pause` is a runtime transport control, not an initial-paused constructor. `play(); pause();` can gate a still-loading queued voice, but a ready sound may become audible briefly before the pause call. Use a future initial-paused API if a game needs guaranteed silent pre-roll.

#### Readiness invariant

`Audio::sound_status(sound)` returns `ResourceStatus::Ready` **iff the active backend has an installed sound ready for playback.** For sounds loaded through `Assets`, readiness requires fetch + parse/decode + install through `Loader::load` → `Assets::prepare` → `Audio::prepare`. For direct `create_sound(Pcm)`, readiness is immediate; for direct accepted async payloads, readiness flips when `Audio::prepare` observes backend completion. `play()` itself never decodes and never installs. A `play()` on a not-yet-ready sound queues a voice only when the backend start gate is open; wasm pre-unlock playback is suppressed and must be triggered again after unlock. **The owner-side `Audio::sound_status(sound)` call is the only authoritative readiness check.**

Install behavior depends on the payload and the active backend:

- **`Pcm` installs synchronously on every backend.** `Audio::sound_status(sound)` is `Ready` immediately after `create_sound(Pcm)` returns, and within one `Audio::prepare` tick after a loaded sound's payload reaches the backend.
- **Other payloads install according to the active backend:**
  - Unsupported payloads fail immediately (`create_sound` returns `Err`; loaded sounds resolve to `Failed`).
  - Synchronously supported direct payloads return `Ready` immediately from `create_sound`; synchronously supported loaded payloads become `Ready` on the `Audio::prepare` tick that installs them.
  - Async-supported direct payloads return `Loading`; async-supported loaded payloads stay pending until routed and accepted. Both become `Ready` through `Audio::prepare`, possibly across multiple ticks until the backend's `poll_installs` reports completion.

This rule is future-proof: it does not tie readiness semantics to specific backend names. From the game's perspective the multi-tick async install is invisible — the loading screen runs a few extra frames.

#### Strict-mode note (compatibility-critical games)

The play-on-loading convenience above is appropriate for casual SFX, ambient audio, and background music — anywhere a missed first frame is not a correctness bug. **It is not appropriate for games whose timing fidelity matters** (fighting games, rhythm games, anything driving simulation off audio events). Strict/compat games must:

1. Submit all audio loads up front, before gameplay can emit playback calls.
2. Gate gameplay on `Audio::sound_status(sound)? == ResourceStatus::Ready` for every required `Sound` before any in-game `play()` call is allowed.

See *Appendix A.7* for the M.U.G.E.N enforcement of this rule.

#### Mixing flow

```text
Game        (inside frame)    → ctx.assets.load_audio / ctx.audio.create_sound / play / stop / set_params / …
Host worker/load pump         → fetch bytes; load(&self, stream: StreamPayload, deps: &LoadDeps) -> SoundData (wrapping SoundPayload) (off-thread where available)
Host runner (between frames)  → assets.prepare() routes sound payloads; audio.prepare() advances pending installs (queued voices unblock as installs complete)
Host runner (audio output)    → audio.fill(&mut [i16])          (software-mixer backends only; hosts that own their output mix on a sound thread instead and call this only without a device, libretro calls inside retro_run + pushes via audio_batch_cb; no-op on WebAudioBackend)
```

`Audio::fill` delegates to the active backend. Software-mixer backends produce interleaved PCM into the buffer; graph-based backends (`WebAudioBackend`) leave the buffer untouched because the browser handles output through its own audio graph. Mixing is decoupled from render pacing as long as the host runner keeps the software-mixer shim filled; long game-thread stalls can still underrun.

**Resident vs streamed audio.** `Sound` is the single game-facing handle for both short resident SFX and long streamed music. Resident compressed files are not memory-sized by their `.mp3`/`.ogg` byte count because they can expand to much larger PCM buffers, so built-in resident sounds are capped. Streamed compressed music avoids full PCM residency but still owns backend buffers, decoder/media state, and cleanup obligations. Streamed sounds support whole-file loops, loop regions, volume, pan, pause, resume, stop, unload, and groups; pitch applies to streams on the software mixer but not to browser media.

**Game-fed PCM streams** ([ADR 0035](../adr/0035-audio-formats-streaming-and-pcm-streams.md)). For audio the game makes itself, create a stream and top it up each frame; it plays through the normal `play`/groups/pause API:

```rust
let stream = ctx.audio.create_pcm_stream(PcmStreamConfig::new(32_000, 2).buffer_seconds(0.1))?;
ctx.audio.play(stream, PlayParams::default().group(music))?;
// every frame:
let free = ctx.audio.pcm_stream_free_frames(stream)?;
let samples = self.tracker.render(free); // free * 2 interleaved i16 values
ctx.audio.push_pcm(stream, &samples)?;
```

The software mixer drains a fixed ring per stream; the web backend schedules short `AudioBuffer`s about 0.15 s ahead of the audio clock each frame, so latency is the stream buffer plus that lookahead. The `pcm-stream` example plays a retunable tone.

Intro->loop works on resident and streamed sounds ([ADR 0034](../adr/0034-loop-regions-in-frames-on-every-sound.md)):

```rust
use engine::prelude::*;

let theme: Sound = ctx.assets.load_audio("audio/stage-theme.ogg");
let region = LoopRegion::seconds(4.2..38.6)?; // or LoopRegion::frames(185_220..1_702_260)?
ctx.audio.play(
    theme,
    PlayParams::default().volume(0.7).loop_region(region),
)?;
```

Frame bounds use the sound's original sample rate when known. For a URL-backed MP3 the browser uses the audio context's rate instead, so give loop points in seconds. The software mixer uses sample positions for streamed loops. The browser checks streamed loop regions once per frame and requests a seek, which can take longer than a frame. Use resident audio when a browser seam must be exact.

### Persistent Storage

Decided in [ADR 0021](../adr/0021-persistent-game-storage.md). `ctx.storage` is
a key-value store of byte values that survives between sessions. Storage is
disabled until `GameConfig::storage_id` is set to a stable id such as
`StorageId::new("com.example.space-dodge")`.

```rust
let high_score = ctx.storage.get("high_score")
    .and_then(|bytes| bytes.try_into().ok())
    .map(u32::from_le_bytes)
    .unwrap_or(0);
ctx.storage.set("high_score", new_score.to_le_bytes())?; // Result<(), StorageError>
let request = ctx.storage.flush();                       // optional: ask for a write now; flush_status tells when it is done
match ctx.storage.status() {
    StorageStatus::Saved | StorageStatus::Saving => {}
    StorageStatus::Failed(_) => self.show_save_warning = true,
}
```

- The host loads everything saved for the id before `Game::new`. `get`,
  `set`, and `remove` work on memory and never block a frame.
- After each frame the host writes pending changes in the background, with at
  most one write in flight; repeated `set`s on one key coalesce, and setting
  identical bytes schedules nothing. Native and libretro try to finish
  pending writes before normal exit or soft reset. Writes can fail or
  time out. The web host cannot wait for writes when the page closes.
- A failed load or write never stops the game: data stays in memory, the
  write is retried after a short delay or on `flush`, and `status()` reports
  `Failed(reason)` until a write succeeds.
- `flush` returns a `StorageFlush` request, and `flush_status(request)`
  follows that save alone: `Saving` until a write holding everything set
  before it succeeds (`Saved`) or fails (`Failed`, until a retry succeeds). A
  failure from before the request doesn't count against it. Disabled storage,
  or a startup load that was abandoned, fails every request.
- Keys and ids use `[A-Za-z0-9._-]`, start with a letter or digit, and are not
  Windows device names. Limits are `MAX_STORAGE_KEY_LEN` (64 bytes),
  `MAX_STORAGE_VALUE_BYTES` (1 MiB), and `MAX_STORAGE_TOTAL_BYTES` (16 MiB).
- Defaults: `FileStorage` (`<root>/<id>/<key>.bin`, atomic replace) in the OS
  user-data directory on native desktop, the app's internal data directory on
  Android, and the frontend save directory on libretro; IndexedDB database `retro-game-engine/<id>` on wasm. Return a
  backend from `Game::storage()` to replace it, such as `MemoryStorage` or a
  custom `StorageBackend`.

This is user data such as settings and progress, not framework save states:
games still serialize their own gameplay state into the bytes they store.

### Error Handling

`anyhow::Result` for fallible APIs, with `anyhow::Error` for rich error context and easy `?` propagation. The framework defines a few well-known concrete errors (using `thiserror`) that callers can downcast and pattern-match on without parsing strings:

- `StaleHandle { kind: HandleKind, id: u64 }` — using a destroyed/unknown ID, an explicitly unloaded asset handle, or a handle from another runtime owner in a non-idempotent operation. Store-backed handles and renderer/audio runtime IDs carry private owner identity in addition to local generation/ID checks. Foreign-use errors retain a downcastable `StaleHandle` source and add context directing custom hosts to construct all facades from one `RuntimeBuilder`. Idempotent unload/destroy calls are safe and never mutate a foreign owner.
- Load failures — the host runner could not fulfill a load, no loader was registered for the requested `(extension, asset type)` pair, the loader errored, or the active audio backend rejected the produced `SoundPayload`. Built-in asset failures are queried through their exact owner, such as `ctx.renderer.image_error(image)?`, `ctx.renderer.font_error(font)?`, `ctx.audio.sound_error(sound)?`, and `ctx.assets.binary_error(binary)?`. Custom asset handles expose failures through owner-side `Assets::error(handle)`. The built-in raw-byte `BinaryAssetData` loader is the terminal fallback for `BinaryAsset` loads.
- `AssetNotFound { path }` — the file does not exist (ADR 0047). A failed load of a missing file holds it in place of `AssetLoadFailed`, with the path as the game wrote it, so a search across folders tests `error.is::<AssetNotFound>()` and moves on. A required load (`load`, `load_binary`, `load_binary_range`) logs every failure as a warning; a search loads each place with `load_optional`, `load_optional_binary` or `load_optional_binary_range`, which log a missing file at debug level only and leave the search to report its outcome (ADR 0061), while other failures still warn and a later required load of the same handle reports the miss once; permission, network, other HTTP statuses (404 and 410 are missing) and decode errors stay failures, and a loader's missing dependency fails its asset with `AssetLoadFailed`. `AssetSource::read`, `read_range` and `list` return it for paths a source does not have. Picture, sound and font errors are strings and cannot carry it yet.
- `AssetRangePastEnd { path, range, file_length }` — a `load_binary_range` started past the end of its file (ADR 0048). A failed handle holds it in place of `AssetLoadFailed`, on every host. A range running past the end is shortened and one starting exactly at the end is empty. `file_length` is `None` when a cross-origin web server hides the size.
- `BinaryAssetTaken` — `Assets::take_binary(binary)` was called after the underlying byte buffer had already been drained by this copy or a sibling copy.
- `BinaryAssetMapped` — `take_binary` or `take_binary_range` of an asset loaded with `load_binary_mapped`, on every host whether or not it could map (ADR 0098). The asset is left as it was; take it with `take_binary_mapped`.

All other errors propagate as `anyhow::Error`.

### Libretro Integration (Hidden from Game Code)

The public API is the same `engine::run!(MyGame)` macro used on other platforms.
Build a `cdylib` with a local `libretro` feature forwarding to `engine/libretro`.
The host uses `libretro-core-rs` for C ABI exports; game code imports no frontend types.

The reference host runner (plan 0036, implementation under review):
- Constructs facades from one `engine_core::host::RuntimeBuilder`, registers loaders, and wraps the game in the internal adapter.
- Uses a `.rge` marker's parent as asset root, or `system_directory/retro-game-engine` without content. Marker contents are ignored. The current transport uses std filesystem access on two load threads joined on unload; VFS-only frontends remain deferred.
- Pumps bounded load requests between frames, calls prepare/install stages, then drives one game frame per `retro_run` at the advertised 60 Hz cadence. A single synchronous decode can still delay a frame.
- Maps RetroPad ports/buttons/sticks and available pointer input into portable snapshots, and drives rumble through the frontend's rumble interface, ending each rumble on the frame clock. Raw keyboard callbacks remain deferred.
- Draws with the CPU renderer (`engine-soft`) when the frontend refuses every GL context request or the core option "Renderer" says so (ADR 0095): the session then starts in `retro_load_game`, hands the frontend an XRGB8888 frame, sends a duplicate when the picture and its presentation did not change, and ignores the hardware-context callbacks.
- Uses `engine-glow` for desktop GL 2.1 compatibility and GLES2/GLES3 baseline execution, reasserts frontend-shared state, and queries the current framebuffer each frame (including valid default framebuffer zero). Desktop core GL and non-GL APIs remain unsupported.
- Reports logical geometry, with a 2048-pixel maximum per axis subject to hardware capability validation. Final presentation scaling belongs to the frontend.
- Uses `engine-audio` for resident PCM/OGG and streamed MP3/OGG. Mono/stereo configuration is converted to stereo frontend samples; fractional per-frame sample counts and silence preserve audio pacing.
- Preserves game and CPU renderer state on graphics reset, reconstructs game state on soft reset, and never deletes GL objects after context loss.
- Keeps runtime in owner-thread TLS behind a Send proxy. Wrong-thread calls fail with diagnostics rather than moving engine objects. Std filesystem access and OS threads are required; std-less/threadless frontends remain future work.

**Result:** Your game works with `FrameContext`, asset handles, retained renderer primitives, and direct-call audio — nothing else.

### CPU Rendering (Hidden from Game Code)

Desktop and libretro can draw a game with `engine-soft`, a CPU renderer, in place of OpenGL (ADR 0095). Game code is the same and is not told which renderer runs.

- Chosen once at start by the person running the game: `--renderer <auto|opengl|software>` or `RGE_RENDERER` on desktop, the core option "Renderer" on libretro (where "Output size" can also cap the frame, which `Auto` does not do on the CPU, and "Output quality" does not apply on the CPU). `opengl` and `software` are strict. `auto` is OpenGL, and the CPU renderer when OpenGL is not there to use; a fallback is announced (window title and standard error, or a frontend message).
- The picture is the same scene in the same order. `TextureFilter::Linear` and `PresentFilter::Linear` are drawn as nearest; images and viewports are limited to 4096 pixels a side.
- `RenderResolution`, `ClearMode`, `FrameImage`, `repeat_frame` and the present color behave as on the GL hosts: the picture is drawn at the same size, and only a kept image holds the frame before.
- `RenderStats::draw_calls` is what was drawn again this frame (zero for a still frame), and off-screen quads are counted in `culled_items`.
- The desktop shows the picture with `softbuffer` in a plain window; no OpenGL is loaded on that path.
- Its pixel loops are NEON assembly on 32-bit ARM and compiler-vectorised elsewhere, with AVX2 chosen at run time on x86-64 (ADRs 0093, 0097).
- `engine-sunxi`, a host for GPU-less Allwinner sticks, always draws with the same renderer. It is a device host beside the five: a game ships for it with a launcher that calls `engine_sunxi::run` (ADR 0092).
- `engine-vita`, an experimental host for the PlayStation Vita, draws with GXM through a renderer of its own. It is a device host too, with launchers that call `engine_vita::run`, or `run_from` when the files are in a folder on the memory card (ADRs 0106, 0114).

### Android Integration (Hidden from Game Code)

Android is the native desktop runtime running inside a `NativeActivity`
([ADR 0024](../adr/0024-android-app-host.md)). Build the game's `cdylib` with
the same local `native` feature used on desktop; `engine::run!` exports
`android_main`. `cargo rge apk -p my-game` packages a development-signed APK
(API 22+, no Java code) and copies each asset directory of the game's
`[package.metadata.rge]` into the APK's `assets/` at its content-root-relative
path, so asset paths resolve as on desktop ([ADR 0103](../adr/0103-rge-cli-builds-and-packages-games.md)).

The reference host runner:
- Requests a GLES 3.0 context and falls back to GLES 2.0; the renderer runs the same GLES2-baseline paths as libretro.
- Runs in sticky immersive mode (status and navigation bars hidden, set through JNI on the UI thread) and re-applies it on resume and focus gain; the logical viewport fits the whole screen.
- Drops the window surface when the activity pauses and makes the same GL context current on the new surface when it resumes, so GPU resources survive. The audio stream (OpenSL ES, [ADR 0031](../adr/0031-android-api-22-and-opensl-es.md)) pauses meanwhile.
- Reads assets through `AAssetManager`, stores `FileStorage` data in the app's internal data directory, and forwards stdout/stderr (host reports, panics) to logcat with tag `engine`.
- Maps the first finger to the portable pointer, gamepad buttons and D-pad keys to controller slot 0, and the Back and Menu keys to `SystemButton::Back` and `SystemButton::Menu`. Games decide what Back does, for example `HostEffect::RequestQuit` on a title screen.
- Exits the process when the game stops, because winit allows one event loop per process.

### iOS Integration (Hidden from Game Code)

iOS is the same native runtime running as a UIKit app
([ADR 0027](../adr/0027-ios-app-host.md)). The desktop `fn main()` that
`engine::run!` generates is the app executable. `cargo rge ios -p my-game`
([ADR 0103](../adr/0103-rge-cli-builds-and-packages-games.md)) builds a `.app`
bundle for iOS 15+ (no Xcode project), copies each asset directory into it at
its content-root-relative path so asset paths resolve unchanged, signs it, and with `--run` installs and launches it in the
Simulator.

The reference host runner:
- Owns an EAGL OpenGL ES context (ES 3.0, falling back to ES 2.0) and a `CAEAGLLayer` on winit's view, renders into an engine-owned framebuffer, and presents it with `presentRenderbuffer:`. glutin has no iOS backend; the renderer is the same GLES2-baseline one.
- Runs full screen with the status bar and home indicator hidden.
- Stops frames, pauses audio (cpal on Core Audio), and finishes GL work when the app leaves the foreground, then re-attaches the layer's storage on return, so GPU resources survive.
- Reads assets from the app bundle and stores `FileStorage` data under `Library/Application Support` in the app's sandbox. stdout and stderr go to the Simulator or Xcode console.
- Maps the first finger to the portable pointer. Controllers are not read yet.
- Drops the runtime (so workers and saves finish) and ends the process when the game stops, because UIKit's main loop never returns to `main`.

---

## 2. Framework Priorities

In order:

1. **Retained mode** — so existing games port with minimal changes.
2. **Explicit asset handles** — `Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, `Atlas`, `Font`, and `BinaryAsset` give full control, no hidden magic, easy debugging.
3. **GPU palette lookup** — one 8-bit texture per indexed image, palettes as shared rows, no RGBA copies; measured on old tiled GPUs, including Mali-450 (Utgard).
4. **Singleton output `Viewport`** — owned by `Renderer` and mutable only through the logical-viewport API. Per-`Layer` `Transform2D` handles all in-game compositing. Game-specific coordinate systems live in a helper layer.
5. **Deterministic ordering** — `(layer.priority, item.z, insertion_order)` triples define draw order. No implicit reordering.
6. **Single-threaded + libretro friendly** — no thread surprises; background work runs in message-passing workers that share no state with the game.
7. **Readable game-facing APIs** — examples and public constructors prefer named math/domain types (`Vec2`, `UVec2`, `Color`, `SpriteRegionRect`), direct intent methods, clear defaults, and builder-style initialization over anonymous tuples, repeated mutable field assignment, or generic transform calls for common concepts.
8. **Clean extension points** — Game-specific features (parallax DSLs, tiled backgrounds, mesh skew, dynamic palettes, .snd archives) are easy to add on top without polluting the core. New file formats are game/helper-facing startup extensions via `Game::loaders()` (or `Assets::register_loader<L>` for custom host runners). New audio targets are host-runner-facing extensions via custom `AudioBackend` impls, leaving game code untouched.

---

## 3. Practical Examples

> The renderer does **not** handle input, mouse, keyboard, or gamepad. That belongs in your game code via `ctx.input` / `SampledInputs` or in game-side input state. All examples below assume you have your own input system.
>
> **Asset operations return store-backed handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, `Atlas`, `Font`, `BinaryAsset`); items / layers / groups return / accept IDs (`ItemId`, `LayerId`, `AudioGroupId`). Either way the framework owns all state internally — handles and IDs are opaque.

### 3.1 Loading and Creating Images

#### High-level load (preferred)

```rust
let bg: Image = ctx.assets.load_image("bg.png");
```

Returns a store-backed handle immediately. The host runner fulfills the underlying load asynchronously; sprites built from the handle render nothing until the bytes arrive, then draw normally. Use the owner subsystem's explicit unload/destroy APIs to release built-in resources.

Indexed images (palette-indexed pixel data) have no universal file format, so they go through the low-level `renderer.create_indexed_image` path below. In this slice, custom/archive loaders parse bytes into pure Rust data such as `IndexedImageData` or a game/helper-owned archive type; loaders do not receive `Renderer`. Game code or helper code called from `Game::new`/`frame` creates renderer resources from that parsed data. `ctx.assets.load_binary` is reserved for one-off preload/tooling paths where `Assets::take_binary(binary)`'s one-shot byte drain is acceptable.

#### Low-level create (in-memory bytes)

```rust
let pixels: Vec<u8> = your_helper.decode_rgba("hero.png", &existing_bytes);
let image: Image = ctx.renderer.create_image(ImageData::rgba8(64, 64, pixels)?)?;
```

`ImageData` is an enum so each format carries its size and bytes together — width/height can't drift from the buffer.

```rust
pub enum ImageData {
    Rgba8 { width: u32, height: u32, pixels: Arc<[u8]>, alpha: AlphaMode, filter: TextureFilter, source: Option<PixelSource> },
    A8    { width: u32, height: u32, pixels: Arc<[u8]> },
    // future: more variants
}
```

`ImageData::rgba8(width, height, pixels: Vec<u8>)?` is the usual constructor; the stored pixel backing is shared with render snapshots so readiness install does not clone full image buffers.

The engine keeps an image's pixels after the upload, because the GPU's copy can go. `ImageData::rgba8(…)?.made_again_by(make)` lets it drop them instead: it holds the first pixels until it first uses them, as a rule to upload them, and calls `make` when it needs them after that, as when the texture budget or a lost context took the GPU's copy ([ADR 0110](../adr/0110-images-whose-pixels-can-be-made-again.md)). It applies to images with a texture of their own on hosts whose `RendererBackendCaps::uploads_textures` is set. The PlayStation Vita host also calls it to draw the image desaturated or with a tint alpha above 1, and keeps the pixels until a second after.

An image with a texture of its own whose pixels are all opaque and grey (equal red, green and blue) is held, uploaded and counted at one byte per texel instead of four, on hosts whose `RendererBackendCaps::grey_textures` is set: GLES, WebGL and compatibility OpenGL ([ADR 0112](../adr/0112-opaque-grey-pictures-at-one-byte-per-texel.md)). The renderer finds out itself as the image is created, and what is drawn is the same. Images packed in an `Atlas`, of fewer than 128 x 128 texels, or larger than the GPU's largest texture stay RGBA8, as do the bordered copies that smoothly filtered meshes repeat from.

Pixels carry how they are drawn ([ADR 0062](../adr/0062-premultiplied-alpha-textures-and-image-filters.md)). `ImageData::premultiplied_rgba8` takes colors already multiplied by their alpha (`AlphaMode::Premultiplied`); `rgba8` takes straight ones. The renderer blends premultiplied color either way (ADR 0032), so blend modes, tints and color transforms give the same result for both; what differs is linear sampling, where premultiplied pixels keep a transparent pixel's color out of its neighbours. The engine never converts between the two: the game multiplies once, rounding as its pictures expect. `.with_filter(TextureFilter::Linear)` makes every sprite and mesh of the image sample it linearly (the default is `Nearest`); images of both modes and filters share atlas pages. `BitmapFontPageData::premultiplied_rgba` is the same for a bitmap font page.

`create_image` returns a `Ready` handle directly (the data is already decoded and accepted by the renderer resource store). `Image` readiness does not guarantee that a backend texture has already been uploaded this frame; host renderers may still upload lazily on first draw and report backend diagnostics through render/host logs. Same shape applies to `create_indexed_image(IndexedImageData::new(width, height, indices)?) -> IndexedImage`, used by helper crates that parse game-specific formats (SFF, sprite sheets) themselves. Both give the image a texture of its own; `create_image_in(atlas, data)`, `create_indexed_image_in(atlas, data)` and `Assets::load_image_in(atlas, path)` pack it into a game-created `Atlas` instead (§3.3). A helper that makes many indexed images in a row decodes each into one buffer it keeps and lends it as `IndexedImageView::new(width, height, &indices)?` to `create_indexed_image_from_view`, `create_indexed_image_in_from_view` or `try_create_indexed_image_in_from_view` (which hands the view back on `Full`); the indices are copied before the call returns. Either form takes `with_largest_index(largest)` from a decoder that knows the largest index it wrote, so the renderer does not read every pixel for it: palettes are checked against that value, one too low lets the pixels past a short palette draw as transparent black, in every build ([ADR 0091](../adr/0091-indexed-images-from-a-lent-buffer-with-a-known-largest-index.md)).

Images and indexed images may be larger than the GPU's maximum texture size (often 2048 or 4096 on older devices). A sprite drawing one is split into a quad per tile, each tile its own texture no larger than the limit; the renderer copies the tiles the first time the image is drawn and keeps them until it is unloaded or a graphics reset changes the limit. A mesh draws nothing from such an image, because its UVs may cross tile edges ([ADR 0030](../adr/0030-gpu-palettes-atlases-and-large-images.md)), and the renderer logs one warning per mesh (cleared when its source changes) naming the image size and the limit. The engine never shrinks images on its own ([ADR 0041](../adr/0041-explicit-image-shrinking.md)): a game that needs a large picture on a mesh ships it smaller, splits it across meshes, or calls `ImageData::shrunk_to_fit(max_side, ShrinkFilter::Average | Nearest)` (or `IndexedImageData::shrunk_to_fit(max_side)`, always nearest) with `renderer.max_texture_size()` before `create_image`. An image that already fits is returned without copying; mesh UVs need no change because they are relative to the picture.

#### Indexed images and palette variants

Indexed pixel data is **not drawable on its own** — it's just indices into a palette that doesn't exist yet. To draw it, you pair it with a palette → `PaletteVariant`. (Assume `hero: IndexedImage` was produced by a helper from `create_indexed_image`.)

```rust
let team_red: PaletteVariant = ctx.renderer.palette_variant(
    hero,
    Palette::from_colors(red_colors)?,
    MaskPolicy::Index0Transparent,
)?;

let team_blue: PaletteVariant = ctx.renderer.palette_variant(
    hero,
    Palette::from_colors(blue_colors)?,
    MaskPolicy::Index0Transparent,
)?;
```

`palette_variant` is **deduped by `(source, palette, mask_policy)`** — calling it twice with the same inputs returns the same store-backed handle. `Palette` contains 1..=256 `Color` entries; cloning one shares its colors, so build a palette once and clone it for each call. Palettes are equal when their colors have the same bits, however they were built. Variant creation rejects any unmasked source index outside the palette. Creating a variant copies no pixels: the source's indices upload once as an 8-bit texture, and every variant with the same palette and mask policy shares one row of a renderer-owned palette page. An indexed image has a texture of its own unless it is created in an `Atlas` (§3.3, ADR 0043); indexed images of one atlas share its index pages, so sprites from many images, with any palettes, draw in a few batches. A mesh whose UVs repeat or leave the 0..1 range samples a standalone copy of a packed image instead of the page.

To re-tint a shared variant later, mutate that handle in place:

```rust
ctx.renderer.update_palette_variant(team_red, Palette::from_colors(new_red_colors)?)?;
```

Copied palette-variant handles alias the same store entry. Updating one alias updates all aliases that refer to that entry, then removes the entry from future cache sharing. If you want independent team colors, call `palette_variant` for each palette and swap sprite sources instead of mutating an existing shared handle.

**Why this shape?** The shader looks each index up in the variant's palette row, so a palette costs one 1 KiB row instead of an RGBA copy of every sprite, re-tinting writes at most one row, and draws of one image with different palettes still batch together. Measured on Mali-450 (Utgard), Mali-T720, and Adreno 308, the lookup is exact; it adds a texture fetch per pixel, but removes the conversion stalls and the RGBA memory per variant ([ADR 0030](../adr/0030-gpu-palettes-atlases-and-large-images.md)). Caching per `(source, palette, mask_policy)` still lets you re-tint one team without touching the other.

### 3.2 Updating Items — Typed Mutations

Each item kind has its own typed mutation struct and `update_*` method. Sprites are one item kind regardless of whether their source is an image, a sprite region, or a palette variant; the source kind is carried by `SpriteSource`. Batching/optimization happens **internally** in the renderer and host runner.

The renderer extracts an ordered stream of textured primitives for simple 2D work. Each primitive carries transformed positions, UV/source data, color, item id, texture identity/filter, and resolved draw state (`BlendMode` plus optional conservative scissor clip). OpenGL-family hosts may coalesce adjacent compatible primitives into one draw submission, but they do not reorder non-contiguous primitives by texture or state. Retained item draw order remains `(layer.priority, item.z, insertion_order)`; text extraction emits glyph quads in internal glyph order within a text item's retained slot. Batching is a submission optimization over that order. Item-local transforms are baked into vertices, so adjacent items on one layer can still batch when only their transforms differ. Layer transforms are applied in the vertex shader (`u_layer_x`, `u_layer_y`), and hosts keep each run of the draw order on one layer, with its batches and uploaded geometry, until its stamp changes, so unchanged layers cost no extraction or upload and moving a layer changes one uniform (ADR 0044). Runs with a layer-space clip, an item-local clip, or pixel-snapped text (`TextSnap::WhenMinified` only while the scene is minified) bake the layer transform and are rebuilt when it moves. Batches never span layer runs.

Read-only render statistics are observational diagnostics. They can report aggregate counts such as drawn primitive counts by quads/meshes/total, batches, draw calls, texture uploads, buffer uploads, uploaded vertex bytes, and layer runs reused or rebuilt for the most recently completed host render. They are not batching controls, are not stable performance guarantees, and games should not use them to steer backend policy. A skipped unavailable or zero-size drawable reports default zero stats for that render attempt rather than proving a completed draw.

```rust
pub struct RenderPrimitiveStats {
    pub quads: u32,
    pub meshes: u32,
    pub total: u32,
}

pub struct RenderStats {
    pub primitive_counts: RenderPrimitiveStats,
    pub batches: u32,
    pub draw_calls: u32,
    pub texture_uploads: u32,
    pub uploaded_texture_bytes: u64, // only changed rectangles for in-place changes (ADR 0045)
    pub deferred_texture_uploads: u32,
    pub resident_texture_bytes: u64,
    pub buffer_uploads: u32,
    pub uploaded_vertex_bytes: u32,
    pub layers_reused: u32,
    pub layers_rebuilt: u32,
    pub culled_items: u32, // off screen or clipped away (ADR 0046)
}

let mesh_primitives = ctx.render_stats.primitive_counts.meshes;
```

```rust
// Sprite
renderer.update_sprite(
    item_id,
    SpriteMutation::new()
        .position(vec2(100.0, 200.0))
        .scale_uniform(1.5)
        .scale(vec2(1.5, 1.0))
        .rotation(0.25)
        .origin(vec2(16.0, 16.0))
        .local_transform(Transform2D::skew(vec2(0.25, 0.0))) // after origin, before scale
        .flip_h(true)
        .blend(BlendMode::Add)
        .clip(ItemClip::local_xywh(0.0, 0.0, 120.0, 16.0)?)
        .color_mod(Color::rgba(1.0, 0.8, 0.8, 1.0))
        .color_transform(ColorTransform::flash(Color::rgb(0.3, 0.15, 0.0)))
        .z(10),                              // within-layer ordering
)?;

renderer.update_sprite(
    item_id,
    SpriteMutation::new().clear_clip().clear_color_transform(),
)?;

// Sprite source swap (e.g. switch to a different palette variant)
renderer.update_sprite(
    item_id,
    SpriteMutation::new().source(SpriteSource::PaletteVariant(team_blue)),
)?;

// Mesh
renderer.update_mesh(
    item_id,
    MeshMutation::new()
        .geometry(new_geometry)
        .blend(BlendMode::Multiply)
        .color_transform(ColorTransform::grayscale(0.5))
        .clip(ItemClip::screen_xywh(32.0, 32.0, 256.0, 128.0)?),
)?;
// Mesh vertices edited in place: same count and triangles, no allocation once warm
renderer.update_mesh_vertices(item_id, |vertices| vertices[0].position.y += 1.0)?;

// Hide and show without destroying; the item keeps its draw-order slot
renderer.update_sprite(item_id, SpriteMutation::new().visible(false))?;
renderer.set_layer_visible(layer_id, false)?;

// Text
renderer.update_text(
    item_id,
    TextMutation::new()
        .text("New text")
        .font_size_px(28)
        .color(Color::WHITE)
        .color_transform(ColorTransform::inverted())
        .blend(BlendMode::alpha_src_dst_u8(128, 128))
        .clear_clip(),
)?;

// Layer transform (camera, parallax, etc.)
renderer.set_layer_transform(layer_id, transform)?;
// Layer color (screen fades, tints); a uniform, so it never rebuilds the layer
renderer.set_layer_color(layer_id, LayerColor::fade_to(Color::WHITE, 0.5))?;
renderer.set_layer_clip(layer_id, LayerClip::screen_xywh(40.0, 24.0, 560.0, 312.0)?)?;
renderer.clear_layer_clip(layer_id)?;
```

**Key points:**
- Each item type has its own `update_*` method + mutation struct.
- Items that cannot show are culled at extraction (ADR 0046): what an item emits is dropped when its bounds miss the area that can show (sprite corners, each tile, each glyph, a mesh's vertex bounds under its transform; the box of transformed corners, so rotation and skew never drop visible items). Baked runs cull against the item's clip or the viewport; runs extracted in layer space cull against the layer's view grown by half a viewport per side, and `begin_render_frame` re-extracts a layer that culled something once its view leaves that area. `RenderStats::culled_items` counts culled items (not hidden or loading ones). Culled items upload nothing; loading ones still keep `has_pending_work` true.
- `set_layer_color` applies `(item color × multiply) + add` to each item as it is drawn, after the item's own `color_mod` and `ColorTransform` and before the clamp and blend (ADR 0051). `LayerColor` has `identity`, `tint`, `opacity`, `fade_to`, `.multiply`, and `.add`. Hosts send it as uniforms and fold it into the vertex colors, so it changes no stamp, uploads no geometry, and adds no per-pixel work beyond the tint a tinted draw already does; a color that adds selects the existing color effects program for that layer's batches, and any color but the identity takes them off the untinted programs for as long as it lasts (ADR 0086).
- `visible(false)` on an init or mutation hides an item; `set_layer_visible` hides a layer. An item draws only while it and its layer are visible. Hidden items keep their `(priority, z, insertion_order)` slot, so hiding or showing never re-sorts the draw order (like Godot's `CanvasItem.visible`, `servers/rendering/renderer_canvas_cull.cpp` at 95c0fa5). Extraction skips them before any work: no primitives, no glyph rasterization, no warnings, not counted by `has_pending_work`, and their textures are not kept resident (prewarm what must show at once). Hiding changes the layer's run stamp (ADR 0044); resending the current value does not.
- `update_mesh_vertices(item, |vertices| ...)` edits a mesh's vertices in place, keeping their count and the triangles. The edit is written into a second vertex buffer the mesh keeps, checked like new geometry (finite values; region sources keep UVs in 0..=1), and swapped in only when valid, so an invalid edit leaves the mesh unchanged. Hosts drop extracted geometry after each render, so steady edits allocate nothing (LÖVE's `Mesh:setVertices` and Godot's `ArrayMesh::surface_update_vertex_region` are the precedent for editing vertices in place).
- Palette-backed sprites share the same transform/blend/clip logic as RGBA sprites.
- Palette operations stay on `PaletteVariant` handles; sprite items just point at a drawable source.
- The renderer can batch/optimize internally if desired.
- Public render stats observe batching after the fact; game code does not control batch keys, chunk sizes, upload policy, or capability paths.
- Game code stays simple and readable.

### 3.3 Sprite Sheets And Atlases

A **sprite sheet** names rectangles of one image that an artist or tool already packed. An **atlas** is a group of separate images the engine packs into shared pages for the game. Both exist so that many sprites share a texture and batch; neither is required, and every image has a texture of its own by default.

```rust
// Assume sheet_image is an Image handle loaded or created earlier,
// and world_layer is a LayerId created for world-space content.
let sheet: SpriteSheet = renderer.create_sprite_sheet(sheet_image.clone())?;

let walk_a: SpriteRegion = renderer.sprite_region(
    &sheet,
    SpriteRegionRect::new(129, 774, 128, 128)?,
)?;

let bg_sprite = renderer.create_sprite(
    SpriteSource::SpriteRegion(walk_a),
    SpriteInit::new(world_layer),
)?;
```

Both `SpriteSheet` and `SpriteRegion` are store-backed handles. A `SpriteSheet` is a view over one `Image`; a `SpriteRegion` records its parent sheet plus a source rectangle in the runtime resource store queried by its `Renderer`. Destroying a sheet or region is explicit and generation-checked.

`SpriteRegionRect { x, y, width, height }` uses source-image pixels. `SpriteRegionRect::new(x, y, width, height)` rejects zero-sized rectangles. `Renderer::sprite_region(&sheet, rect)` validates bounds immediately when the source image is already ready. If the image is still loading, the region is pending; `Assets::prepare_renderer(&mut Renderer)` validates dependent regions once the source image becomes ready or failed. Pending or failed regions draw nothing. A late invalid rectangle becomes a stable failed region instead of a repeated host-runner error; games inspect it through its exact owner with `renderer.sprite_region_status(region)?`, `renderer.sprite_region_error(region)?`, and `renderer.sprite_region_rect(region)?`.

For sprite-sheet metadata that already yields several rectangles, `Renderer::sprite_regions(&sheet, rects)?` creates a `Vec<SpriteRegion>` as a loading/setup convenience. It keeps the same pending-image and late-validation behavior as `sprite_region`; games should store the returned handles in animation state rather than recreating regions or looking up region names every frame.

An `Atlas` (ADR 0043) packs separate images into pages it owns, one set for full-color and one for indexed images, sized from the GPU limit (at most 2048 pixels a side, growing in height as images arrive). The game groups images by lifetime, such as one atlas per level, screen or character:

```rust
let level: Atlas = renderer.create_atlas()?;
let coin: Image = assets.load_image_in(level, "items/coin.png"); // packed when it loads
let enemy: IndexedImage = renderer.create_indexed_image_in(level, enemy_indices)?;
// ...
renderer.destroy_atlas(level)?; // unloads every image in it and what shows them
```

Images in an atlas are ordinary `Image` / `IndexedImage` handles; sprites, sprite sheets, meshes and palette variants use them as usual, and sprite regions over a packed image offset into its page. An image too large for a page gets a texture of its own that belongs to the atlas. `unload_image` removes one image early, and the next image takes its cell (ADR 0068); a page whose images are all gone is freed. A game that keeps a cache of images under a budget reads `Renderer::atlas_memory` (pages whole, cells in use, standalone images) and frees with `unload_image_if_unused` / `unload_indexed_image_if_unused`, which free only what no sprite or mesh draws, hidden ones included, and say whether they did. Such a cache adds with `try_create_image_in` / `try_create_indexed_image_in`, which add an image only while the atlas then takes at most a given number of bytes and otherwise hand the data back with nothing changed, and empties a page to give its memory back by freeing the images `atlas_pages` and `image_atlas_page` / `indexed_image_atlas_page` place on it (ADR 0070); `palette_memory` counts the renderer's shared palette pages. New texels go only into pages the GPU isn't reading (ADR 0071): tile-based GPUs draw a frame well after its calls, and writing into a page a frame still samples makes their drivers copy the whole page. Images, palette rows and glyphs so take an idle page, or a new one while few busy pages have room, and `AtlasMemory::idle_free_bytes` is the room an image can take now; `Renderer::busy_texture_writes` counts the writes that still had to go into a busy page. An atlas whose images come and go during play can ask for smaller pages with `create_atlas_with(AtlasConfig { page_size })`, so freeing a page gives back less at a time and a write into a busy page copies less. `destroy_atlas` removes the images (including ones still loading into it), their variants, sheets and dependent items in one pass, and releases its textures to hosts, which delete them in the next frame. Images of different atlases never share a page, so their sprites batch only within one atlas. Adding an image to a page already on the GPU uploads only its cell, and writing a palette row or rasterizing a glyph uploads only that row or glyph: snapshots of textures that change in place carry an `engine_core::TextureChanges` log, and hosts apply `TextureAction::UploadRegions` with `texSubImage2D` (ADR 0045). The first upload of a page, a texture behind by more than the log keeps, and uploads after context loss send the whole texture; `RenderStats::uploaded_texture_bytes` reports the bytes sent.

### 3.4 Creating Sprites

`create_sprite` takes a `SpriteSource` plus a `SpriteInit` for per-item state. `SpriteMutation` can update the source and the same per-item state, so creation and update use one vocabulary.

**Decision:** `Sprite` and `IndexedSprite` are intentionally unified. Indexed data becomes drawable only after it is paired with a palette as a `PaletteVariant`; from that point onward it has the same item behavior as any other sprite source. Keeping one sprite item avoids duplicate transform, blend, clip, z-order, and lifecycle APIs while still letting the renderer branch internally by source kind for batching or texture binding.

```rust
pub enum SpriteSource {
    Image(Image),
    SpriteRegion(SpriteRegion),
    PaletteVariant(PaletteVariant),
}

pub enum MeshSource {
    Image(Image),
    SpriteRegion(SpriteRegion),
    PaletteVariant(PaletteVariant),
}

pub enum TextureWrap {
    ClampToEdge,
    Repeat,
}

pub struct MeshVertex {
    pub position: Vec2,
    pub uv: Vec2,
    pub color: Color,
    pub w: f32,     // homogeneous weight, > 0; 1 draws flat (ADR 0058)
}

impl MeshVertex {
    pub fn new(position: Vec2, uv: Vec2, color: Color) -> MeshVertex; // w = 1
    pub fn w(self, w: f32) -> MeshVertex;
}

impl MeshGeometry {
    pub fn indexed_triangles(
        vertices: Vec<MeshVertex>,
        indices: Vec<u32>,
    ) -> anyhow::Result<MeshGeometry>;
    // For hosts: a number that stands for the vertices and indices held.
    // A new geometry gets a new one, an edit that changes the vertices
    // another, a clone keeps it. Games have no use for it.
    pub fn revision(&self) -> u64;
}

pub struct SpriteInit {
    pub layer:     LayerId,
    pub z:         i32,                 // within-layer order; default 0
    pub position:  Vec2,
    pub scale:     Vec2,
    pub rotation:  f32,
    pub origin:    Vec2,                // source-pixel pivot/origin
    pub flip_h:    bool,
    pub flip_v:    bool,
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub blend:     BlendMode,
    pub clip:      Option<ItemClip>,
    // ... mirrors SpriteMutation
}

let item = renderer.create_sprite(
    SpriteSource::PaletteVariant(team_red),
    SpriteInit::new(world_layer)
        .position(vec2(200.0, 300.0))
        .origin(vec2(16.0, 16.0))
        .flip_h(true),
)?;
```

`SpriteSource` owns a clone of the asset handle. The sprite keeps the source alive as long as the sprite exists; destroying the sprite (or its layer) drops the clone, which may free the asset if nothing else references it. Drawing a sprite whose image source is still `Loading`, or whose sprite region is pending or failed, produces nothing for that frame. Once the bytes arrive and any sprite region validates, the sprite draws normally with no further action by the game.

Sprite-local transforms use source-pixel coordinates: subtract `origin`, apply non-uniform `scale` plus explicit `flip_h` / `flip_v` state around the origin, apply positive screen-space `rotation` radians in y-down coordinates, translate by `position`, then apply the layer transform. Negative scale remains valid transform math, but examples use `flip_h` / `flip_v` for facing because that spelling carries intent. `SpriteMutation` exposes the same vocabulary as `SpriteInit` through builder-style methods such as `position`, `scale`, `scale_uniform`, `rotation`, `origin`, `flip_h`, `flip_v`, `color_mod`, `color_transform`, `clear_color_transform`, `blend`, `clip`, `clear_clip`, `z`, and `source`.

### 3.5 Viewport & Coordinate Handling

**The renderer owns one singleton output `Viewport` logical coordinate space. Coordinate math beyond output projection is NOT part of the renderer.**

| Component              | Responsibility |
|------------------------|----------------|
| **Renderer**           | One singleton `Viewport` + `Layer`s + `Transform2D` + items (sprites, meshes, text) |
| **Game Helper Layer**  | All coordinate conversion (authored spaces, camera, parallax, width-based scaling, etc.) |

This is the same model Godot's `RenderingServer` follows. It keeps the renderer fully generic.

`GameConfig::internal_resolution` sets the startup logical size and `GameConfig::projection` selects how hosts fit that logical scene into a physical output: `Projection::Letterbox` (default), `Projection::IntegerScale`, or `Projection::Stretch`. `IntegerScale` uses the largest whole-number scale when at least 1x fits and falls back to fractional letterbox fit below 1x so the full logical scene stays visible. Game code can read the current logical viewport with `Renderer::viewport()` and can change the singleton logical viewport with `Renderer::set_logical_viewport(ViewportConfig)`. The setter validates non-zero logical size and the host-declared maximum from `Renderer::max_logical_viewport_size()`, returns an exported `InvalidLogicalViewport` error through `anyhow::Error`, and leaves the previous viewport unchanged on failure. To request a different output size, emit `HostEffect::RequestOutputSize`; the host runner resizes presentation/window state around the existing renderer graph and never changes the logical viewport. On wasm, the host may allocate a higher-resolution physical drawing buffer internally for crispness, then the renderer projects the current logical viewport into that buffer. Native desktop derives the same `ProjectionFit` from the current window drawable size. Host pixel scale is private policy: games should not multiply renderer sizes, pointer coordinates, or font sizes for it. Hosts that pass a physical render `ProjectionFit` through the hidden host seam let TTF glyphs use the actual projected content scale internally; wasm and native desktop do this now, while libretro renders at its output size (the logical size, a longest-side cap, or by default no more than the screen shows, [ADR 0100](../adr/0100-libretro-frames-no-larger-than-the-screen.md)) and delegates final scaling to the frontend. `RenderResolution::Logical` (`GameConfig::render_resolution` or `Renderer::set_render_resolution`, [ADR 0040](../adr/0040-logical-render-resolution.md)) makes native and wasm do the same: they rasterize at logical resolution and scale the result to the output. Nearest filtering is the default. Individual pixels can differ between renderers, and the CPU renderer always uses nearest sampling. Pair it with `Projection::IntegerScale` for evenly sized pixels when the output is large enough. On wasm, under `Logical` and `LogicalCapped` with `Letterbox` or `Stretch`, the canvas's backing store is capped at the logical size and the browser's compositor does the scaling, with `image-rendering` set from the present filter (`pixelated` for `Nearest`, `auto` for `Linear`); a frame the image would only copy 1:1 is drawn straight onto the canvas ([ADR 0084](../adr/0084-the-web-host-lets-the-compositor-scale-a-logical-frame.md)). `Renderer::set_clear_mode(ClearMode::Never)` ([ADR 0060](../adr/0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md)) stops clearing: frames draw over the one before, kept in that offscreen image, which `Output` and libretro then use too (one copy per frame); `Renderer::set_frame_image(FrameImage::Kept)` puts cleared frames there as well, and `Renderer::repeat_frame` shows the last frame again without drawing over it, so accumulation follows the game's steps rather than the display's refreshes; no host relies on the screen keeping pixels. `Renderer::set_present_color(PresentColor)` multiplies and adds the whole picture in that copy as it is shown, never changing the image, and keeps an image on `Output` and libretro while it isn't the identity. Logical text layout and game-facing font sizes remain unchanged. Retained `LayerId` / `ItemId` values, asset sidecars, and CPU mirrors stay valid across logical viewport changes; if a platform must recreate GPU objects, it follows the graphics-reset path before the next `frame(ctx)`.

```rust
// Host-side construction (the host runner does this; game code never sees it):
//
//     let mut runtime = engine_core::host::RuntimeBuilder::new()?;
//     let renderer = runtime.take_renderer(RendererConfig {
//         viewport: ViewportConfig {
//             size:       uvec2(320, 240),
//             projection: Projection::Letterbox,
//         },
//         // ... backend-specific fields ...
//     })?;

// Game side: layers + transforms for camera/helper movement.
let world_to_screen = game_helper.compute_world_transform(camera);
let hud_to_screen   = Transform2D::identity();

renderer.set_layer_transform(world_layer, world_to_screen)?;
renderer.set_layer_transform(hud_layer,   hud_to_screen)?;

// Runtime logical viewport changes are explicit and separate from output sizing.
let next = ViewportConfig::integer_scale(uvec2(426, 240));
if let Err(error) = renderer.set_logical_viewport(next) {
    // The previous viewport is still active; show fallback/status in game UI.
    let status = format!("Viewport change rejected: {error}");
    if let Some(_invalid) = error.downcast_ref::<InvalidLogicalViewport>() {
        // Optional: branch for fallback menus using renderer.max_logical_viewport_size().
    }
}
```

Viewport mutation during `Game::frame` affects the render produced after that frame. `ctx.input` is still the immutable input snapshot sampled before the frame began; the next input sample uses the new logical viewport. Host runners share pure projection helpers from `engine-core`: `ViewportConfig::fit_to_physical_output`, `project_presentation_pointer`, and `project_logical_clip_to_physical_scissor`. They use platform-neutral presentation and physical-output units so wasm DOM/CSS wrappers, native windows and libretro do not duplicate fit, pointer, or scissor math. Presentation size can differ from physical backing-store size; pointer input still returns logical coordinates and treats letterbox bars as outside logical space: `PointerInputSnapshot::is_inside() == false`, `position() == None`, `delta() == Vec2::ZERO`, and a bar-started primary press does not fire a logical pointer action. The libretro runtime reports its output geometry and the logical aspect for logical viewport changes, with `SET_GEOMETRY` within the maximum it announced and one `SET_SYSTEM_AV_INFO` beyond it, and leaves final bars/stretch to the frontend; it does not bake host letterbox bars into submitted video.

### 3.6 Blending Modes

The renderer provides generic blend factor primitives. Game-specific blend syntax (e.g. M.U.G.E.N's `AS128D128`) is mapped in the helper layer (see Appendix A).

```rust
// Standard modes
BlendMode::None
BlendMode::Alpha          // standard alpha blend
BlendMode::Add            // additive
BlendMode::Subtract       // subtractive
BlendMode::Multiply       // multiply

// Custom source/destination weights, from 0.0 to 1.0 (ADR 0059)
BlendMode::alpha_src_dst(0.5, 0.5)?
// ... or in 0..=255 units (255 is 1.0)
BlendMode::alpha_src_dst_u8(255, 128)
```

Usage:

```rust
renderer.update_sprite(item_id, SpriteMutation::new().blend(BlendMode::Add))?;
renderer.update_mesh(item_id, MeshMutation::new().blend(BlendMode::Multiply))?;
renderer.update_text(
    item_id,
    TextMutation::new().blend(BlendMode::alpha_src_dst_u8(128, 128)),
)?;
```

`ColorTransform` is a per-item color effect value for additive flashes, grayscale fades, inversion, and combinations. It is separate from `color_mod`: `color_mod` multiplies the sampled source, while `ColorTransform::flash(Color::rgb(...))` adds RGB, `ColorTransform::grayscale(amount)` desaturates sampled RGB by an amount in `0.0..=1.0`, and `ColorTransform::inverted()` inverts the sampled RGB. Chain `.add(Color)`, `.desaturate(amount)`, `.with_grayscale_weights(GrayscaleWeights)`, `.with_invert()`, and `.without_invert()` for combinations. The order is fixed (ADR 0032): desaturate toward the weighted gray, invert, multiply by `color_mod`, add, clamp. `color_mod` and the add are signed and unclamped; only the result clamps. The additive color is RGB-only; alpha in the `Color` argument is ignored. Use `.clear_color_transform()` to return an item to identity.

Palette-style effects defined as `(color + add) * mul` (flashes, fades to black or white, inverted hits, dimming) map to `color_mod(mul)` and `ColorTransform::identity().add(add * mul)`, so they cost no texture uploads however often they change.

`Color` and texture samples are straight-alpha floats. Let `S` be source color after texture sampling, desaturating sampled RGB, optionally inverting it, multiplying by `color_mod`, adding RGB from `ColorTransform`, and clamping to `0.0..=1.0`; let `D` be destination color, `Sa = S.a`, and `srcw/dstw` the `AlphaSrcDst` weights from `0.0` to `1.0`, kept at full float precision ([ADR 0059](../adr/0059-exact-blend-weights.md)). The fixed shader writes premultiplied color, so every mode weights the source by `Sa` and fully transparent texels leave `D` unchanged ([ADR 0032](../adr/0032-premultiplied-blending-and-color-transforms.md)). Results clamp to `0.0..=1.0`: `None` writes `S.rgb * Sa` and `Sa`; `Alpha` is `S.rgb * Sa + D.rgb * (1 - Sa)`; `Add` is `D.rgb + S.rgb * Sa`; `Subtract` is `D.rgb - S.rgb * Sa`; `Multiply` is `D.rgb * (S.rgb * Sa + 1 - Sa)`; `AlphaSrcDst` is `S.rgb * Sa * srcw + D.rgb * (1 - Sa * (1 - dstw))`, which is `S.rgb * srcw + D.rgb * dstw` on opaque texels. Every blended mode writes alpha `a' + D.a * (1 - a')`, where `a'` is `Sa`, or `Sa * (1 - dstw)` for `AlphaSrcDst`.

### 3.7 Clipping

Per-item clip lives on the item's mutation; per-layer clip is its own setter (one is a property of an item, the other of a layer):

```rust
let rect = ClipRect::xywh(0.0, 0.0, 120.0, 12.0)?;
renderer.update_sprite(item_id, SpriteMutation::new().clip(ItemClip::local(rect)))?;
renderer.update_mesh(item_id, MeshMutation::new().clip(ItemClip::screen_xywh(24.0, 24.0, 80.0, 80.0)?))?;
renderer.update_text(item_id, TextMutation::new().clear_clip())?;

// Per-layer
renderer.set_layer_clip(hud_layer, LayerClip::screen_xywh(50.0, 30.0, 540.0, 420.0)?)?;
renderer.clear_layer_clip(hud_layer)?;
```

`ClipRect::xywh` validates finite coordinates and strictly positive size. Item clips are either item-local (`ItemClip::local` / `local_xywh`) or screen-space (`ItemClip::screen` / `screen_xywh`); layer clips are either layer-space (`LayerClip::layer` / `layer_xywh`) or screen-space (`LayerClip::screen` / `screen_xywh`). The renderer resolves clips during extraction to conservative axis-aligned screen-space scissor rectangles, intersects item and layer clips, clamps to the viewport, and culls empty results before drawing. Edges are half-open; float bounds round outward (`floor` min, `ceil` max). Rotated clips may overdraw within the conservative AABB rather than exactly clipping rotated geometry.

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
    SpriteSource::PaletteVariant(char_variant),
    SpriteInit::new(world_layer).z(0),
)?;
let spark_item = renderer.create_sprite(
    SpriteSource::Image(spark_image.clone()),
    SpriteInit::new(world_layer).z(100),
)?;

// HUD elements (fixed on screen, drawn above world by layer priority)
let score_text = renderer.create_text(
    TextInit::new(font.clone(), hud_layer)
        .text("Score: 999")
        .font_size_px(24)
        .z(0),
)?;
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
// Assume bg_image is an Image handle and world_layer is the target LayerId.
let vertex = |x: f32, y: f32, u: f32, v: f32| MeshVertex::new(vec2(x, y), vec2(u, v), Color::WHITE);
let geometry = MeshGeometry::indexed_triangles(
    vec![
        vertex(-100.0, -50.0, 0.0, 0.0),
        vertex(100.0, -50.0, 1.0, 0.0),
        vertex(120.0, 50.0, 1.0, 1.0),
        vertex(-80.0, 50.0, 0.0, 1.0),
    ],
    vec![0, 1, 2, 2, 3, 0],
)?;

let skewed_bg = renderer.create_mesh(
    MeshInit::new(world_layer, MeshSource::Image(bg_image), geometry).z(-10), // behind characters
)?;
```

Meshes give you full control for skew, perspective, etc. Animate their
shape with `update_mesh_vertices`, which keeps the triangles; send new
geometry through `MeshMutation::geometry` when the triangles change.

A quad placed in perspective with flat vertices bends its texture along the
diagonal the two triangles share, because each triangle maps its texture
linearly. Give each corner a homogeneous weight `w` for its depth (ADR 0058):
for an eye `d` pixels in front of the screen and a corner `z` pixels towards
it, place the corner at `centre + (point - centre) * d / (d - z)` and set
`w = (d - z) / d`. The GPU then maps the texture as the turned surface shows
it, with no extra work per pixel:

```rust
// A card turned `angle` radians about its vertical axis, seen from `eye` pixels.
let corner = |x: f32, y: f32, u: f32, v: f32| {
    let depth = -x * angle.sin(); // towards the viewer is positive
    let w = (eye - depth) / eye;
    MeshVertex::new(centre + vec2(x * angle.cos(), y) / w, vec2(u, v), Color::WHITE).w(w)
};
```

### 3.10 Text (TTF + Bitmap Fonts)

#### TTF — high-level load

```rust
let hud: Font = ctx.assets.load_ttf("hud.ttf");
```

`load_ttf(path)` returns a store-backed `Font` handle immediately (font outlines/metrics, no size baked in). Text items built from it render nothing while the bytes are still in flight; they pop into view once the file lands. Font size is specified per-text-item at `create_text` / `update_text` time.

#### TTF — low-level create (parsed in-memory data)

```rust
let data = TtfFontData::from_bytes(include_bytes!("hud.ttf"))?;
let font: Font = ctx.renderer.create_ttf_font(data)?;
```

`from_bytes` and `load_ttf` also read TrueType collections (`.ttc`), taking the first face; `TtfFontData::from_collection(bytes, face_index)` picks another.

#### Measuring and stretching text

`Renderer::measure_text(font, font_size_px, text)` returns the logical box a string covers before any item exists (the widest line by the line count times the line height; lines break at `\n`, with no wrapping), or `None` while the font loads. It does not allocate. `Renderer::text_size(item)` reads back a retained item's box after `max_width` wrapping and scale. `TextInit::scale(Vec2)` / `TextMutation::scale(Vec2)` stretch the laid-out text around its position, independently per axis (negative mirrors); wrapping and alignment apply first. Glyphs are stretched rather than re-rasterized, which is exact for bitmap fonts; for large crisp TrueType text, raise `font_size_px` instead.

#### Bitmap fonts — low-level create (helper-owned parsing)

Bitmap fonts use the same store-backed `Font` handle and retained `Text` item path as TTF. The framework accepts generic `BitmapFontData`: immutable RGBA pages plus named glyph metrics/source rectangles. File-format parsing remains helper/example-owned, so M.U.G.E.N FNT, BMFont, SFF-backed fonts, XML/JSON descriptors, and similar formats parse into `BitmapFontData` outside the engine and then call `Renderer::create_bitmap_font`.

Bitmap font page dimensions are validated against the active renderer backend caps at creation and after host-triggered graphics resets. If reset caps become too small for an existing bitmap font page, the font is marked failed and retained text using it skips drawing cleanly until the font is recreated.

Most games should get `BitmapFontData` from a helper or loader; this example shows the low-level data-building contract for helper authors.

```rust
let page = BitmapFontPageData::indexed(
    BitmapFontPageId::new(0),
    uvec2(width, height),
    indices,
    Palette::from_colors(colors)?,
    BitmapFontColorMode::preserve_palette(MaskPolicy::Index0Transparent),
)?;

let metrics = BitmapFontMetrics::native_glyph_height_px(8).line_gap_px(1.0);
let font_data = BitmapFontData::builder(metrics)
    .default_advance_px(6.0)
    .space_advance_px(6.0)
    .page(page)
    .glyph(
        BitmapGlyph::new('A')
            .page(BitmapFontPageId::new(0))
            .source_rect(BitmapGlyphRect::xywh(x, y, width, height)?)
            .offset_px(vec2(0.0, 0.0))
            .advance_px(6.0),
    )
    .duplicate_glyphs(DuplicateGlyphPolicy::Reject)
    .build()?;
let native_size = font_data.native_glyph_height_px();
let font = ctx.renderer.create_bitmap_font(font_data)?;
```

With `BitmapFontColorMode::preserve_palette(mask)`, indexed bitmap font pages convert to CPU RGBA during construction. With `BitmapFontColorMode::PreservePalette`, `TextInit::color(Color::WHITE)` preserves authored palette colors; non-white text colors multiply through the normal glyph quad color path. `TextInit::font_size_px(native_size)` renders at 1:1 bitmap scale; other sizes scale deterministically from `BitmapFontMetrics::native_glyph_height_px(...)`.

With `BitmapFontColorMode::palette_lookup(mask)` they keep their indices instead and draw through the GPU palette lookup palette variants use (ADR 0030, ADR 0057): `create_bitmap_font` gives each page an index texture and a palette row for its own palette, and glyphs extract as `RenderTexture::Indexed` quads. `TextInit::palette(palette)` / `TextMutation::palette(palette)` draw one text item with another palette (`clear_palette()` goes back to the font's), so a font whose letters come in several color sets needs one copy of its pages, and its text in different palettes still batches, since each vertex carries its row. The font's mask applies to every palette, and a text palette must cover every index the font draws. A text item holds one use of its palette's row and releases it when it changes palette or font, is destroyed, or goes with its layer or font; fonts without palette-lookup pages ignore a text palette. A font's palette-lookup pages share one mask, and the font can also hold RGBA pages (straight or premultiplied), whose letters draw from their own pixels and ignore the text palette (ADR 0063). A text draws every letter from its own page in the text's order, so where letters of different pages overlap the later one is on top; batches split only where consecutive letters change texture, so a font of one page batches as before. `TextOptions::palette_lookup_offset(offset)` moves palette-lookup letters by `offset` in layer units after the text's scale, leaving RGBA letters in place, for a font whose two kinds meet the pixel grid differently.

#### Drawing text

```rust
let text_item = renderer.create_text(
    TextInit::new(font, hud_layer)
        .text("Score: 999")
        .font_size_px(24)
        .position(vec2(24.0, 24.0))
        .color(Color::WHITE)
        .options(TextOptions::default().align(TextAlign::Left)),
)?;

// Cheap update — reuses the glyph cache
renderer.update_text(text_item, TextMutation::new().text("K.O."))?;
```

Font size is a per-text-item property, not a font-level property. `font_size_px` means renderer logical pixels, not physical/backing-store pixels; game code should not multiply font sizes by DPR or output scale. The same `Font` handle can be shared across text items at different sizes. For TTF, glyphs are rasterized on demand at the requested logical size multiplied by the host-derived, quantized output scale, then cached in CPU-owned atlas pages that host renderers upload as ordinary textured quads. Raster metrics are converted back to logical units so wrapping, alignment, retained positions, and destination sizes stay stable across DPR/zoom/output-size changes. For bitmap fonts, no rasterization or output-scale duplication happens: glyph source rectangles reference immutable CPU page snapshots and scale from the font's native glyph height. Atlas padding uses transparent texels with white RGB so filtered TTF glyph edges do not sample black or neighboring glyph coverage.

`TtfFontData::smoothing(FontSmoothing::None)` draws a TrueType font with hard edges: each rasterized glyph pixel is fully drawn when the outline covers at least half of it, and not at all otherwise; `FontSmoothing::AntiAliased` is the default. Smoothing belongs to the font, as in Godot's `FontFile.antialiasing` and LÖVE's `"mono"` hinting, so the glyph cache, keyed by font, never mixes the two (ADR 0057).

`Renderer::font_metrics(font, font_size_px)` returns `FontMetrics { ascent, descent, line_height }` in logical pixels, or `None` while the font loads. A text item's position is the top of its first line and its baseline is `ascent` below it, so a game that places text by its baseline subtracts `ascent`. TrueType values come from the font's horizontal line metrics, with `descent` negative below the baseline; a bitmap font's ascent is its glyph height at that size and its descent 0.

`TextOptions` supports left/center/right alignment, simple max-width whitespace wrapping, `TextSnap`, text glyph `TextureFilter` (for TrueType atlases and RGBA bitmap pages; palette-lookup pages are always sampled nearest), and `palette_lookup_offset`. Defaults are HUD-friendly: `TextSnap::Auto` currently aliases `TextSnap::Always`, snapping final glyph origins in physical output space after text position, layer transform, and viewport projection. Set `TextSnap::Never` to preserve fractional final glyph origins for smoothly moving/world-space/tweened text, `TextSnap::WhenMinified` to snap as `Always` only while the frame's scene target (the offscreen image when there is one, else the output) has fewer pixels than the logical viewport on either axis and keep exact positions otherwise (a no-op that bakes nothing at the logical size and above), or `TextureFilter::Linear` when softer glyph sampling is preferred. Snapping affects glyph origins only; it does not mutate retained text state, glyph sizes, UVs, layout, or draw order. Simple horizontal kerning from the TTF font is applied consistently to measurement and glyph placement for the current one-codepoint-to-one-glyph layout model.

The wasm host may now use a higher-resolution physical backing store, so sprites and TTF text project into higher-resolution output when limits allow. TTF scale changes use `1/64` quantized output-scale bins with bounded current/previous atlas retention; bitmap fonts keep authored page pixels. Complex shaping, fallback fonts, framework-default bitmap-font file loaders, rich text, BiDi/RTL, hyphenation, ellipsis, outlines, shadows, LCD/subpixel phase caching, MSDF text, and UI widgets are future work.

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
let mut params = PlayParams::default().volume(1.0).pan(-0.2);
if let Some(group) = self.p1_voice {
    params = params.group(group);
}
let handle: PlaybackHandle = ctx.audio.play(self.punch, params)?;
self.active_punches.push(handle);
```

If the sound's bytes haven't arrived yet, the voice is queued and starts the moment the backend installs the payload. You don't need to gate playback on a "ready" flag for typical SFX — the queueing happens for free. (See *Audio Contract* for the full state table. **Strict-mode games** — fighting/rhythm — must instead preload and gate through `Audio::sound_status`; see *Audio Contract → Strict-mode note* and *Appendix A.7*.)

```rust
// Stop one instance
ctx.audio.stop(handle);

// Stop everything in a group (e.g. character KO'd, silence its voice channel)
if let Some(group) = self.p1_voice {
    ctx.audio.stop_group(group)?;
}
```

If you already have decoded PCM in memory (test fixtures, baked-in sound effects), use `create_sound`:

```rust
let beep: Sound = ctx.audio.create_sound(SoundPayload::Pcm(decoded_pcm))?;
```

`SoundPayload` also has backend-routed variants (`Encoded { bytes, mime }` and internal streamed sources) accepted by some backends, but those are mostly produced inside `Loader::load`. Game code that uses the in-memory escape hatch typically passes `SoundPayload::Pcm`, which future audible backends must accept synchronously; wasm also accepts resident encoded bytes and streamed browser-media sources.

Both `assets.load_audio` and `audio.create_sound` produce the same `Sound` type, so call sites downstream are identical.

### 3.12 Releasing Resources

Lifetime split:

- **Asset handles** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, `Atlas`, `Font`, `BinaryAsset`): built-in handles are `Copy` keys into stores. Use owner-side unload/destroy for built-ins; stale copied handles are generation-checked and rejected.
- **Items / layers / groups** (`ItemId`, `LayerId`, `AudioGroupId`): explicit `destroy_*` with cascading + idempotent semantics.

```rust
// Tear down a whole screen by destroying its parent layer.
// Items in the layer are destroyed; the asset clones they held drop with them.
// Images, sprite sheets and atlases stay loaded until unloaded or destroyed.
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
                                // — the image stays until unload_image or destroy_atlas
```

Sharing a sprite sheet across two screens is free: each screen's items hold their own `SpriteRegion` clones, the parent `SpriteSheet` survives until both screens have torn down.

---

## 4. End-to-End Example

A complete game can keep its game logic in one shared module, with thin target entry files (`src/main.rs` for native and `src/lib.rs` for library-style targets) both calling the same `engine::run!(MugenGame)` line. The `engine::run!` macro emits the right entry point per target — no `#[cfg(target_arch = "...")]` blocks in game logic.

```rust
// src/game.rs — shared game module used by thin src/main.rs / src/lib.rs entries

use engine::prelude::*;
use mugen_formats::{
    AirLoader, AirScript, AirScriptData, DefLoader, SffArchive, SffArchiveData,
    SffLoader, SndArchive, SndArchiveData, SndLoader,
};

// Placeholder for the fight-state type implemented by the game. It retains the
// loaded characters so their Sound banks and other handles stay alive.
struct Fight {
    p1: LoadedChar,
    p2: LoadedChar,
}
impl Fight {
    fn start(_ctx: &mut FrameContext<'_>, p1: LoadedChar, p2: LoadedChar) -> Self {
        Self { p1, p2 }
    }

    fn tick(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

pub struct MugenGame {
    state: GameState,
}

enum GameState {
    Boot,
    TitleScreen { bg: Image, theme: Sound, theme_started: bool },
    Loading { p1: PendingChar, p2: PendingChar },
    BuildingResources { p1: LoadedChar, p2: LoadedChar },
    Fight(Fight),
}

#[derive(Clone)]
struct PendingChar {
    sff: SffArchive,
    snd: SndArchive,
    air: AirScript,
}
impl PendingChar {
    fn is_ready(&self, assets: &Assets) -> anyhow::Result<bool> {
        Ok(matches!(assets.readiness(self.sff)?, AssetReadiness::Ready(_))
            && matches!(assets.readiness(self.snd)?, AssetReadiness::Ready(_))
            && matches!(assets.readiness(self.air)?, AssetReadiness::Ready(_)))
    }

    fn error(&self, assets: &Assets) -> anyhow::Result<Option<std::sync::Arc<anyhow::Error>>> {
        if let AssetReadiness::Failed(error) = assets.readiness(self.sff)? {
            return Ok(Some(error));
        }
        if let AssetReadiness::Failed(error) = assets.readiness(self.snd)? {
            return Ok(Some(error));
        }
        if let AssetReadiness::Failed(error) = assets.readiness(self.air)? {
            return Ok(Some(error));
        }
        Ok(None)
    }
}

#[derive(Clone)]
struct LoadedChar {
    sff: SffArchive,
    snd: SndArchive,
    air: AirScript,
    sound_bank: Option<SoundBank>,
    sounds_ready: bool,
}
impl LoadedChar {
    fn create_audio_bank(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Walk SndArchiveData and call ctx.audio.create_sound(...) for each entry.
        // The helper returns a Sound bank retained by game state so the sounds
        // can be polled and explicitly unloaded; see Appendix A.7 for the full pattern.
        if self.sound_bank.is_none() {
            self.sound_bank = Some(SoundBank::from_archive(ctx, &self.snd)?);
        }
        self.sounds_ready = self.sound_bank.as_ref().unwrap().is_ready(ctx.audio)?;
        Ok(())
    }
}
impl From<PendingChar> for LoadedChar {
    fn from(pending: PendingChar) -> Self {
        Self {
            sff: pending.sff,
            snd: pending.snd,
            air: pending.air,
            sound_bank: None,
            sounds_ready: false,
        }
    }
}

// Placeholder for the helper-owned collection of retained Sound handles.
#[derive(Clone)]
struct SoundBank { sounds: Vec<Sound> }
impl SoundBank {
    fn from_archive(_ctx: &mut FrameContext<'_>, _snd: &SndArchive) -> anyhow::Result<Self> {
        Ok(Self { sounds: Vec::new() })
    }

    fn is_ready(&self, audio: &Audio) -> anyhow::Result<bool> {
        for sound in &self.sounds {
            if audio.sound_status(*sound)? != ResourceStatus::Ready {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl Game for MugenGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "MUGEN-rs",
            internal_resolution: uvec2(320, 240),
            projection: Projection::Letterbox,
            audio: AudioConfig { sample_rate: 48_000, channels: 2 },
            input: InputConfig::default(),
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
        let mut next_state = None;

        match &mut self.state {
            GameState::Boot => {
                next_state = Some(GameState::TitleScreen {
                    bg:            ctx.assets.load_image("ui/title.png"),
                    theme:         ctx.assets.load_audio("ui/title.ogg"),
                    theme_started: false,
                });
            }
            GameState::TitleScreen { theme, theme_started, .. } => {
                if ctx.audio.sound_status(*theme)? == ResourceStatus::Ready && !*theme_started {
                    ctx.audio.play(theme, PlayParams::default())?;
                    *theme_started = true;
                }
                if ctx
                    .input
                    .players()
                    .player(PlayerId::P1)
                    .expect("P1 is configured")
                    .start()
                    .pressed()
                {
                    next_state = Some(GameState::Loading {
                        p1: load_char(ctx, "kfm"),
                        p2: load_char(ctx, "kfm"),
                    });
                }
            }
            GameState::Loading { p1, p2 } => {
                if let Some(err) = p1.error(&ctx.assets)? {
                    ctx.host_effects.push(HostEffect::ReportError(err.to_string()));
                    ctx.host_effects.push(HostEffect::RequestQuit);
                    return Ok(());
                }
                if let Some(err) = p2.error(&ctx.assets)? {
                    ctx.host_effects.push(HostEffect::ReportError(err.to_string()));
                    ctx.host_effects.push(HostEffect::RequestQuit);
                    return Ok(());
                }
                if p1.is_ready(&ctx.assets)? && p2.is_ready(&ctx.assets)? {
                    next_state = Some(GameState::BuildingResources {
                        p1: LoadedChar::from(p1.clone()),
                        p2: LoadedChar::from(p2.clone()),
                    });
                }
            }
            GameState::BuildingResources { p1, p2 } => {
                p1.create_audio_bank(ctx)?;
                p2.create_audio_bank(ctx)?;
                if p1.sounds_ready && p2.sounds_ready {
                    next_state = Some(GameState::Fight(Fight::start(ctx, p1.clone(), p2.clone())));
                }
            }
            GameState::Fight(fight) => fight.tick(ctx)?,
        }

        if let Some(state) = next_state {
            self.state = state;
        }

        Ok(())
    }
}

fn load_char(ctx: &mut FrameContext<'_>, slug: &str) -> PendingChar {
    let dir = format!("chars/{slug}");
    PendingChar {
        // The aliases on the right are Handle<T> typedefs from `mugen_formats`:
        //   pub type SffArchive = Handle<SffArchiveData>; etc.
        sff: ctx.assets.load::<SffArchiveData>(&format!("{dir}/{slug}.sff")),
        snd: ctx.assets.load::<SndArchiveData>(&format!("{dir}/{slug}.snd")),
        air: ctx.assets.load::<AirScriptData> (&format!("{dir}/{slug}.air")),
    }
}
```

Thin target entry files import the shared module and call the same macro:

```rust
use my_game::game::MugenGame;

engine::run!(MugenGame);
```

**What lives where:**

| Concern | Location |
|---|---|
| Game logic | `MugenGame::frame` |
| Game-specific loaders | `Game::loaders()` |
| Resolution / window title and icon / audio config | `Game::config()` |
| Window creation, GL context, swap chain | `engine::native::run` (and platform peers) |
| Audio backend selection (`SoftwareAudioBackend` / `WebAudioBackend` / libretro software mixer / …) | reference host runner |
| Thread pool, `LoadChannels` wiring, decoder registry, worker loop | reference host runner |
| Per-frame `Assets::prepare` / `Assets::prepare_renderer` / `Assets::prepare_audio` / `Renderer::prepare` / `Audio::prepare` calls | reference host runner |
| Input mapping (gamepad → `SampledInputs`) | reference host runner |
| Per-loader `load` and dependent loads | the loader crate (`mugen-formats`, third party, …) |
| `is_ready()` state implementation, sprite/voice queueing, store-backed lifecycle | framework internals |
| Readiness polling and strict-mode gates | game / helper code |

**Per-target packaging.** Cargo builds the right artifact:

- `cargo run -p my-game --features native` → native binary from a thin `src/main.rs` that imports the shared game module and calls `engine::run!(MugenGame)`.
- `wasm-pack build --target web` → wasm bundle (`engine::run!` expands to `#[wasm_bindgen(start)]`).
- `cargo build --features libretro --lib` builds a loadable core from the shared game when its library has `crate-type = ["cdylib", "rlib"]` and a local feature forwarding to `engine/libretro`.
- `cargo rge apk -p my-game` → Android APK from the same `cdylib` built with `--features native`.

The shared `MugenGame` module does not change between targets. Native desktop,
Android, wasm and libretro host runners do the platform-specific work behind the macro.
Custom host runners live outside this section — see *Appendix B*.

---

## 5. Summary — What the Team Should Review

**Current state (ready for feedback):**

- ✅ **`Game` trait + `engine::run!(MyGame)` macro** as the public contract. Game authors implement `config()`, `loaders()`, `new()`, `frame()` (+ optional `on_graphics_reset`); the macro selects the host branch. Native, wasm and libretro wrap the game behind the internal `HostAdapter`.
- ✅ Single per-frame callback: `Game::frame(ctx)` plus `on_graphics_reset(ctx)` for context-loss recovery. No fixed-tick / sync split, no save-state contract — those are game-side concerns.
- ✅ **`frame(ctx)` never performs I/O or parsing.** Native loaders use worker-capable loading and wasm uses an async browser task (whose decode can still delay browser frames). Libretro uses the synchronous pump. `Assets::prepare` settles pure data and routes image/font/sound payloads, `Assets::prepare_renderer` installs renderer-owned image/font payloads, and `Assets::prepare_audio` / `Audio::prepare` install audio payloads between frames. Completion ordering is not guaranteed — parent loaders can store child handles returned by `LoadDeps::load`; game code gates pure data dependencies through owner-side status/borrow APIs and builds renderer-backed image dependencies into pending renderer resources.
- ✅ **Three-subsystem split: `Assets` / `Renderer` / `Audio`.** Assets owns all I/O + the loader registry; Renderer owns the runtime graph + synchronous in-memory constructors (`create_image`, `create_indexed_image`, `create_ttf_font`) + GPU-upload prepare; Audio owns the playback API surface, delegates mixing/decoding to a host-runner-selected `AudioBackend`, and runs backend-install prepare. Adding a new asset kind only touches `Assets`.
- ✅ **Submit-and-forget loading:** `ctx.assets.load_audio(path) -> Sound`, `ctx.assets.load_image(path) -> Image`, `ctx.assets.load_ttf(path) -> Font`, `ctx.assets.load_binary(path) -> BinaryAsset`, `ctx.assets.load::<T>(path) -> Handle<T>` (generic dispatch via the loader registry). Returns store-backed handles synchronously; bytes / parse / install complete asynchronously. Font size is not a load parameter — it's specified per-text-item at creation/mutation time. Runtime game code never sees `LoadRequest` / `CompletedLoad` / decoder registry / `AudioBackend` directly — those are host-runner-facing seams. Normal game authors register loaders only at startup via `Game::loaders()`; custom host runners wire those loaders through `Assets::register_boxed` / `register_loader` during runtime construction.
- ✅ **Channels at construction, not method pairs.** The first `Assets::load_channels()` call returns `Some(LoadChannels { requests, completions })`, and later calls return `None`; the host runner wires that pair to its worker/load pump once at startup. The frame loop carries no per-frame `drain` / `deliver` ceremony.
- ✅ **Single parse-method `Loader` trait plus extension metadata.** `fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<Self::Output>` parses bytes; `fn extensions(&self) -> &'static [&'static str]` declares dispatch keys. Loaders parse only; `LoadDeps` lets them enqueue dependent loads and store returned handles in the parent output. `Assets::prepare` settles pure data; engine subsystems own install through `Assets::prepare_renderer`, `Assets::prepare_audio`, `Renderer::prepare`, and `Audio::prepare`. Game authors register loaders by returning them from `Game::loaders()`; built-in loaders for PNG/JPEG/WAV/OGG/MP3/TTF/binary are pre-registered.
- ✅ **Asset handles are store-backed** (`Sound`, `Image`, `IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, `Atlas`, `Font`, `BinaryAsset`); built-in handles are cheap `Copy` keys, and owner subsystems expose explicit unload/destroy.
- ✅ Items / layers / groups (`ItemId`, `LayerId`, `AudioGroupId`) remain ID-based with explicit cascading + idempotent destroy. Stale IDs return `Err(StaleHandle)`.
- ✅ Retained-mode renderer with typed mutation methods (batching is internal). Resources can be created and used in the same `frame(ctx)` — sprites built on a `Loading` image render nothing until bytes arrive, then draw normally.
- ✅ Unified sprite item API: RGBA images, sprite regions, and palette variants all draw through `SpriteSource` (which carries an asset-handle clone).
- ✅ Safe graphics reset handling (IDs / handles survive; GPU objects rebuilt from CPU mirrors on demand).
- ✅ Deterministic ordering: `(layer.priority, item.z, insertion_order)`.
- ✅ Singleton output logical viewport owned by `Renderer`; initialized at construction, mutable only through `Renderer::set_logical_viewport`, and not a runtime resource. Layers/z handle compositing.
- ✅ Direct-call audio API: `audio.play(sound, params)?` / `audio.pause(handle)?` / `audio.resume(handle)?` / `audio.stop(handle)` / `audio.set_params`; same surface on every platform. **Play-on-loading semantics:** `play()` on a not-yet-installed live `Sound` queues a voice that starts the moment `Audio::prepare` installs the payload into the active backend unless the queued voice was paused. `play()` fails for stale copied handles such as an unloaded `Sound` or destroyed `AudioGroupId`.
- ✅ **Pluggable audio backend seam (host-runner-side).** `AudioBackend` trait + shared native/libretro `SoftwareAudioBackend` (Rust mixer, resident WAV/OGG and streamed MP3/OGG routes; native-owned `cpal` output) and wasm `WebAudioBackend` (accepts `Pcm` synchronously, `Encoded` asynchronously via `decodeAudioData`, and streamed browser-media payloads). Libretro uses the shared software mixer and frontend push output. Game code never imports a backend type. `Audio::create_sound(SoundPayload)` accepts `Pcm` (the required resident payload for audible software-mixer backends), `Encoded { bytes, mime }` (per-backend support; may install asynchronously and start in `Loading`), and internal streamed payloads produced by loaders. Backend-native handles never appear in framework types — they live inside the backend, indexed by `BackendSoundId`. The framework still has no `AudioFormat` enum; loadable audio formats come from default loaders plus `Game::loaders()`, while payload install support comes from the selected `AudioBackend`.
- ✅ Seekable streaming via `StreamPayload` (`Box<dyn ReadSeek + Send + 'static>`) for the host → framework hop. Send/Sync bounds across the load pipeline are unconditional across all targets (Send for one-shot transfer types; Send+Sync for shared types — see §6 for the split). They enable native multi-threading; on wasm they're trivially satisfied because the pipeline only carries pure Rust data — JS-side state lives inside backend implementations, never inside framework-owned types. Web hosts may buffer the whole file initially; range-backed readers are a later optimization that does not change the contract.
- ✅ Streamed compressed music shares the same `Sound` / `load_audio` API as resident SFX; payload kind depends on the loader's output and active backend.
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

All fallible APIs use `anyhow::Result`; infallible submit/query/no-op APIs return plain values. Concrete error types like `StaleHandle`, `AssetLoadFailed`, and `BinaryAssetTaken` derive `thiserror::Error` and can be downcast from `anyhow::Error`; load/decode failures carry request path, output type, route, optional loader name, and source error context on the failed asset handle.

### Core `Game` trait

```rust
pub trait Game: Sized + 'static {
    fn config()  -> GameConfig                         { GameConfig::default() }
    fn loaders() -> Vec<BoxedLoader>                   { Vec::new() }
    fn storage() -> Option<Box<dyn StorageBackend>>    { None }
    fn workers(_registry: &mut WorkerRegistry)         {}
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self>;
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct GameConfig {
    pub title:               &'static str,
    pub internal_resolution: UVec2,
    pub projection:          Projection,
    pub audio:               AudioConfig,
    pub input:               InputConfig,
    pub storage_id:          StorageId,  // unset by default: storage disabled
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
| native (`native` feature) | `fn main() -> anyhow::Result<()> { engine::native::run::<MyGame>() }` |
| Android (`native` feature) | `#[no_mangle] fn android_main(app: AndroidApp) { engine::native::run_android::<MyGame>(app) }` |
| wasm32           | `#[wasm_bindgen(start)] pub fn __engine_start() { engine::wasm::run::<MyGame>().unwrap() }` |
| `feature = "libretro"` | Libretro C ABI exports and frontend-driven runtime |

#### Internal `HostAdapter` trait (custom host runners)

```rust
/// Implemented by the framework's internal `GameAdapter<G>`, not by game
/// authors. A custom host runner reads `Game::config()` and
/// `Game::loaders()`, builds the runtime, constructs `GameAdapter<G>`, and
/// drives this trait once per platform tick.
pub trait HostAdapter {
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()>;
}

pub struct GameAdapter<G: Game> { /* owns G */ }
impl<G: Game> GameAdapter<G> {
    pub fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self>;
}
impl<G: Game> HostAdapter for GameAdapter<G> { /* forwards into G */ }
```

### FrameContext

```rust
pub struct FrameContext<'a> {
    pub frame:        u64,
    pub dt:           std::time::Duration,
    pub time:         FrameTime,
    pub focused:      bool,
    pub input:        &'a SampledInputs,
    pub input_bindings: &'a mut InputBindings, // keyboard bindings, pad assignment
    pub rumble:       &'a mut Rumble,          // controller rumble, applied after the frame
    pub render_stats: RenderStats,
    pub assets:       &'a mut Assets,
    pub renderer:     &'a mut Renderer,
    pub audio:        &'a mut Audio,
    pub storage:      &'a mut Storage,       // saved data, loaded before Game::new
    pub host_effects: &'a mut Vec<HostEffect>,
}

pub struct SampledInputs { /* private snapshots + resolved action states */ }
impl SampledInputs {
    pub fn system(&self) -> &SystemInputSnapshot;
    pub fn players(&self) -> &PlayerInputSet;
    pub fn pointer(&self) -> &PointerInputSnapshot;
    pub fn action(&self, name: &str) -> ButtonState;
    pub fn keyboard(&self) -> &KeyboardSnapshot;       // every key, bound or not
    pub fn controllers(&self) -> &ControllerSet;       // every pad slot, raw
    pub fn control_events(&self) -> &[ControlEvent];   // player/system buttons, ordered
    pub fn control_events_overflowed(&self) -> bool;
    pub fn device_events(&self) -> &[DeviceEvent];     // keys and pads, ordered
    pub fn device_events_overflowed(&self) -> bool;
    pub fn sample_time(&self) -> std::time::Duration; // clock of event times
    pub fn capabilities(&self) -> InputCapabilities;   // keyboard? host remaps?
}

/// Down now, plus any press or release observed since the previous frame: a
/// tap the host saw whole reads pressed + released while not down.
pub struct ButtonState { /* down + pressed/released edges */ }
impl ButtonState {
    pub fn is_down(self) -> bool;
    pub fn pressed(self) -> bool;
    pub fn released(self) -> bool;
}

pub struct SystemInputSnapshot { /* back/menu buttons */ }
impl SystemInputSnapshot {
    pub fn button(&self, button: SystemButton) -> ButtonState;
    pub fn back(&self) -> ButtonState;
    pub fn menu(&self) -> ButtonState;
}
pub enum SystemButton { Back, Menu }

pub const MAX_PLAYERS: usize = 16;
pub struct PlayerId(/* zero-based player index */);
impl PlayerId {
    pub const P1: Self;
    pub const P2: Self;
    pub const P3: Self;
    pub const P4: Self;
    pub const fn from_index(index: usize) -> Self;
    pub const fn index(self) -> usize;
}

pub struct PlayerInputSet { /* configured player slots */ }
impl PlayerInputSet {
    pub fn player(&self, player: PlayerId) -> Option<&PlayerInputSnapshot>;
    pub fn p1(&self) -> &PlayerInputSnapshot;
    pub fn p2(&self) -> Option<&PlayerInputSnapshot>;
    pub fn p3(&self) -> Option<&PlayerInputSnapshot>;
    pub fn p4(&self) -> Option<&PlayerInputSnapshot>;
    pub fn len(&self) -> usize;
    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &PlayerInputSnapshot)>;
}
pub struct PlayerInputSnapshot { /* d-pad + six fighter buttons + start/select */ }
impl PlayerInputSnapshot {
    pub fn button(&self, button: PlayerButton) -> ButtonState;
    pub fn up(&self) -> ButtonState;
    pub fn down(&self) -> ButtonState;
    pub fn left(&self) -> ButtonState;
    pub fn right(&self) -> ButtonState;
    pub fn a(&self) -> ButtonState;
    pub fn b(&self) -> ButtonState;
    pub fn c(&self) -> ButtonState;
    pub fn x(&self) -> ButtonState;
    pub fn y(&self) -> ButtonState;
    pub fn z(&self) -> ButtonState;
    pub fn start(&self) -> ButtonState;
    pub fn select(&self) -> ButtonState;
}
pub enum PlayerButton { Up, Down, Left, Right, A, B, C, X, Y, Z, Start, Select }

pub struct PointerInputSnapshot { /* inside-only logical position + primary button */ }
impl PointerInputSnapshot {
    pub fn is_inside(&self) -> bool;
    pub fn position(&self) -> Option<Vec2>;
    pub fn delta(&self) -> Vec2;
    pub fn primary(&self) -> ButtonState;
}
pub enum PointerButton { Primary }

pub const MAX_ACTIONS: usize = 64;
pub const MAX_KEYBOARD_BINDINGS: usize = 256;
pub const MAX_ACTION_BINDINGS: usize = 256;

pub struct InputConfig { /* keyboard/action bindings + player count */ }
impl InputConfig {
    pub const fn with_player_count(self, count: usize) -> Self;
    pub const fn player_count(self) -> usize;
    pub const fn with_keyboard(self, bindings: &'static [KeyboardBinding]) -> Self;
    pub const fn keyboard_bindings(self) -> &'static [KeyboardBinding];
    pub const fn with_actions(self, bindings: &'static [ActionBinding]) -> Self;
    pub const fn action_bindings(self) -> &'static [ActionBinding];
    pub fn validate(self) -> anyhow::Result<ValidatedInputConfig>;
}
impl Default for InputConfig { /* one player, no implicit keyboard/actions */ }

// The W3C `KeyboardEvent.code` physical set (107 keys): letters, digits,
// punctuation, Tab/CapsLock/Backspace, Shift/Control/Alt/Meta left and right,
// editing and navigation keys, arrows, numpad, F1..F12, PrintScreen,
// ScrollLock, Pause. Indices are stable; new keys are appended.
pub enum KeyboardKey { ArrowUp, /* ... */ KeyA, /* ... */ Digit0, /* ... */ Enter, Escape, Space, ShiftLeft, ShiftRight, Backquote, /* ... */ Pause }
impl KeyboardKey {
    pub const ALL: &'static [Self];
    pub const COUNT: usize;
    pub const fn index(self) -> usize;
    pub const fn code(self) -> &'static str;          // W3C name, e.g. "KeyA"
    pub fn from_code(code: &str) -> Option<Self>;
}
pub struct KeyboardBinding { pub key: KeyboardKey, pub control: PortableControl }
impl KeyboardBinding {
    pub const fn new(key: KeyboardKey, control: PortableControl) -> Self;
    pub const fn system(key: KeyboardKey, button: SystemButton) -> Self;
    pub const fn player(key: KeyboardKey, player: PlayerId, button: PlayerButton) -> Self;
}

pub struct ActionBinding { pub action: &'static str, pub control: PortableControl }
impl ActionBinding {
    pub const fn new(action: &'static str, control: PortableControl) -> Self;
    pub const fn system(action: &'static str, button: SystemButton) -> Self;
    pub const fn player(action: &'static str, player: PlayerId, button: PlayerButton) -> Self;
    pub const fn pointer(action: &'static str, button: PointerButton) -> Self;
}
pub enum PortableControl { System(SystemButton), Player { player: PlayerId, button: PlayerButton }, Pointer(PointerButton) }

pub enum HostEffect {
    RequestQuit,
    RequestOutputSize { width: u32, height: u32 }, // presentation/window units, not logical viewport or physical pixels
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
    SetFullscreen(bool),
    SetCursorVisible(bool),
    ImportUserContent(UserContentImport), // Files or Folder; browsers only
    SampleFrameStages(FrameStageSampling), // Start or Stop; native hosts built with `frame-stages`
}
```

### Asset handles (store-backed)

The framework splits the asset model into two pieces: a **value type** (the parsed data a loader produces) and a **handle** (the cheap copied store key game code holds).

```rust
/// Marker trait for value types produced by a `Loader` and wrapped in
/// `Handle<T>`. No methods — just a bound. Custom asset authors define a
/// data struct and add `impl Asset for MyData {}`.
pub trait Asset: Send + Sync + 'static {}

/// Generic copied handle naming a value in the central custom asset store.
pub struct Handle<T: Asset> { /* generational store key + PhantomData<T> */ }
impl<T: Asset> Copy for Handle<T> { /* … */ }

/// Borrow guard returned by `Assets::get(handle)?` or
/// `AssetReadiness::Ready` when a custom asset is ready. This guard holds the
/// generic asset-store mutex; keep it in a short lexical scope and drop it
/// before nested `Assets` calls or `Renderer`/`Audio` mutation.
pub struct AssetRead<'a, T: Asset> { /* store read guard over T */ }
impl<'a, T: Asset> std::ops::Deref for AssetRead<'a, T> {
    type Target = T;
    fn deref(&self) -> &Self::Target;
}

pub enum AssetReadiness<'a, T: Asset> {
    /// Load or install is still pending.
    Loading,
    /// Ready asset data. Holds the generic asset-store mutex through `AssetRead`.
    Ready(AssetRead<'a, T>),
    /// Failed loader result. The shared `Arc` preserves error identity/downcasts
    /// across repeated polls and is cheap to clone for logging or UI state.
    Failed(std::sync::Arc<anyhow::Error>),
}

/// Built-in value types — the pure Rust payloads that live inside the
/// matching handle store. Image state flips to `Ready` once decode is complete
/// and renderer-owned CPU/resource install accepts the payload; backend
/// texture upload may still be lazy. Sound readiness includes active-backend
/// install. Backend-native handles and GPU ids are stored in subsystem-owned
/// sidecars keyed by the asset handle; they never appear in these payload
/// values or in `LoadedAsset`.
pub struct SoundData { /* wraps the decoded or encoded SoundPayload */ }
                                 impl Asset for SoundData       {}
pub enum   ImageData { /* Rgba8, A8 — see §3.1 for variants */ }
                                 impl Asset for ImageData       {}
pub struct TtfFontData;          impl Asset for TtfFontData     {}
pub struct BitmapFontData;       /* renderer-created payload, not a default loader output */
/// Raw bytes are stored in a Sync container; `Assets::take_binary` moves the
/// `Vec<u8>` out without copying it.
pub struct BinaryAssetData {
    bytes: std::sync::Mutex<Option<Vec<u8>>>,
}
impl Asset for BinaryAssetData {}

/// Built-in handles are opaque two-word-or-smaller copied keys containing a
/// private runtime owner plus a local generational store key.
#[derive(Clone, Copy)] pub struct Sound;
#[derive(Clone, Copy)] pub struct Image;
#[derive(Clone, Copy)] pub struct Font; // internal TTF-or-bitmap payload

/// `BinaryAsset` is a thin newtype so raw-byte loads remain distinct from
/// arbitrary `Handle<BinaryAssetData>` values. Access remains owner-side on
/// `Assets`, matching custom asset handles.
#[derive(Clone)]
pub struct BinaryAsset(Handle<BinaryAssetData>);

/// Renderer-constructed store-backed handles. Not loadable (no `Loader`
/// produces them); produced by `Renderer::create_*` or by helper crates
/// that parse archives. They carry the same store-backed `Copy` handle shape
/// as loadable handles but don't go through the load pipeline, so there's no
/// host-runner load request for these handles. Sprite regions may be pending
/// while their source image loads, then become ready or stable failed.
#[derive(Clone, Copy)] pub struct IndexedImage;    // owner + store key
#[derive(Clone, Copy)] pub struct PaletteVariant;  // owner + store key
#[derive(Clone, Copy)] pub struct SpriteSheet;     // owner + store key
#[derive(Clone, Copy)] pub struct SpriteRegion;    // owner + store key
#[derive(Clone, Copy)] pub struct Atlas;           // owner + store key

/// ID-based, retained graphics / runtime state (not assets).
#[derive(Clone, Copy)] pub struct LayerId;       // owner + local ID
#[derive(Clone, Copy)] pub struct ItemId;        // owner + local ID
#[derive(Clone, Copy)] pub struct AudioGroupId;  // owner + local ID

/// Event-scope handle for an active voice — not a resource.
#[derive(Clone, Copy)] pub struct PlaybackHandle; // owner + local ID
```

**The split mirrors Bevy's vocabulary** (data type is marked as `Asset`; handles are separate typed values) **but skips Bevy's ECS `Assets<T>` resource**. We don't have ECS to make `Res<Assets<T>>` ergonomic, and hot-reload / weak handles aren't in scope, so game code uses owner-side methods such as `ctx.assets.readiness(handle)?`, `ctx.assets.status(handle)?`, `ctx.assets.get(handle)?`, `ctx.assets.error(handle)?`, and `ctx.assets.unload(handle)?`.

`IndexedImage`, `PaletteVariant`, `SpriteSheet`, `SpriteRegion`, and `Atlas` are not `Handle<…>` because they're never produced by file-format loaders — `Assets::load::<T>` never returns one. They are renderer-created store-backed handles. `SpriteRegion` is the exception to the direct-ready rule: a region backed by a still-loading image can be pending until `Renderer::prepare()` validates its source rectangle, then becomes ready or stable failed/non-drawable.

### Assets

All asset I/O lives here. The game calls the `load_*` / `load::<T>` methods; the host runner registers loaders at startup, drains the load channel onto its worker, and pushes typed completions back.

Choose the handle for the job: `load_image` returns a renderer-owned `Image` ready
for pending sprite creation; `load::<ImageData>` returns pure decoded pixels
borrowed through `Assets::get`. They share decoder selection, but have different
handle types, stores, readiness and unload lifetimes; they are not aliases and
using both may perform two loads. Each path is deduplicated within its requested
asset identity. The same distinction applies to `Sound`/`SoundData` and
`Font`/`TtfFontData`. `BinaryAsset` is specifically a wrapper over the same
`Handle<BinaryAssetData>` reservation. A registered payload loader participates
in both generic loading and its corresponding dedicated helper.


```rust
pub struct Assets { /* ... */ }

impl Assets {
    // Construction is exclusively through host::RuntimeBuilder::take_assets so
    // this facade shares one private owner with Renderer and Audio.

    // --- Loader registry (host-runner-facing; called at startup) ---
    //
    // Default loaders shipped by the framework:
    //   • PNG, JPEG          → ImageData       (game-facing handle: Image)
    //   • TTF                → TtfFontData     (game-facing handle: Font)
    //   • WAV, OGG Vorbis, MP3 → SoundData     (game-facing handle: Sound)
    //   • <any extension>    → BinaryAssetData (game-facing handle: BinaryAsset)
    //
    // FLAC / WebP / KTX2 / GIF / BMP / etc. are NOT defaults —
    // game-side helpers register them via `Game::loaders()` if needed.
    //
    // Reference host runners additionally register every loader returned
    // from `Game::loaders()`. Registering a loader for an `(extension,
    // Output type)` pair already claimed is rejected.

    pub fn register_loader<L: Loader>(&mut self, loader: L) -> anyhow::Result<()>;
    pub fn register_boxed(&mut self, loader: BoxedLoader) -> anyhow::Result<()>;

    // --- High-level (game-facing): submit-and-forget ---
    //
    // Each cache-miss load enqueues a LoadRequest internally and returns a
    // store-backed handle immediately. The handle is `Loading` until the load
    // channel completes. Pure data assets become `Ready` during
    // `Assets::prepare`; image/font/sound payloads briefly become
    // `Installing` while they are handed to subsystem install queues. Image/font
    // handles become `Ready` after `Assets::prepare_renderer`; synchronously installed
    // sound handles become `Ready` after `Assets::prepare_audio` / `Audio::prepare`; async backend installs
    // return the sound to `Loading` until backend completion arrives.

    // Loads are deduplicated by (path, asset type).
    // Repeat calls return clones of the same handle and do not enqueue
    // a second LoadRequest — calling load_image every frame is safe.

    pub fn load_audio(&mut self, path: &str)                  -> Sound;       // SoundData decoder, audio-owned installed handle
    pub fn load_image(&mut self, path: &str)                  -> Image;       // ImageData decoder, renderer-owned installed handle
    pub fn load_image_in(&mut self, atlas: Atlas, path: &str) -> Image;       // same, packed into the atlas once loaded (ADR 0043)
    pub fn load_ttf(&mut self,   path: &str)                   -> Font;        // loads font outlines; size is per-text-item
    pub fn load_binary(&mut self, path: &str)                 -> BinaryAsset; // wraps load::<BinaryAssetData> in the BinaryAsset newtype
    pub fn load_binary_range(&mut self, path: &str, range: Range<u64>) -> BinaryAsset; // part of a file; deduplicated by (path, range); ADR 0048
    pub fn load_binary_mapped(&mut self, path: &str)          -> BinaryAsset; // whole file, mapped where the host can; own handle per path, no loader; ADR 0098

    // Sources and metadata (ADR 0039). Paths are `[source "://"] path`: no
    // prefix is the game's content, `user://` the player's, other prefixes
    // name mounted game sources.
    pub fn mount(&mut self, name: &str, source: impl AssetSource) -> anyhow::Result<()>;
    pub fn unmount(&mut self, name: &str) -> bool;
    pub fn probe(&mut self, path: &str) -> Handle<AssetProbe>;      // fresh query: entry or None
    pub fn list(&mut self, directory: &str) -> Handle<AssetListing>; // fresh query: sorted entries
    pub fn path_case(&self) -> AssetPathCase;                        // GameConfig::asset_path_case

    /// Generic dispatch. Looks up the loader registered for the path's
    /// extension and asset value type `T`. Returns a `Loading` handle
    /// immediately; completion runs the loader on the host runner's
    /// worker/load pump. `Assets::prepare` settles the requested pure data T
    /// directly, including ImageData, SoundData, and TtfFontData. Dedicated
    /// load_image/load_audio/load_ttf use the same decoder selection but return
    /// subsystem-owned handles with the installation sequence described above.
    /// If no loader matches, the handle resolves to a failed asset state.
    pub fn load<T: Asset>(&mut self, path: &str) -> Handle<T>;

    pub fn status<T: Asset>(&self, handle: Handle<T>) -> anyhow::Result<ResourceStatus>;
    pub fn get<T: Asset>(&self, handle: Handle<T>) -> anyhow::Result<Option<AssetRead<'_, T>>>;
    pub fn error<T: Asset>(&self, handle: Handle<T>) -> anyhow::Result<Option<std::sync::Arc<anyhow::Error>>>;
    /// Single-state query for custom assets. `Ready` carries an `AssetRead`
    /// guard, so copy out owned data before renderer/audio mutation.
    pub fn readiness<T: Asset>(&self, handle: Handle<T>) -> anyhow::Result<AssetReadiness<'_, T>>;
    pub fn unload<T: Asset>(&mut self, handle: Handle<T>) -> anyhow::Result<()>;

    pub fn binary_status(&self, binary: BinaryAsset) -> anyhow::Result<ResourceStatus>;
    pub fn binary_error(&self, binary: BinaryAsset) -> anyhow::Result<Option<std::sync::Arc<anyhow::Error>>>;
    /// Take the bytes once `Ready`. The first successful call moves the
    /// loaded buffer out without a copy; the asset remains `Ready`, but
    /// subsequent calls on any copy return `Err(BinaryAssetTaken)`. Wrap the
    /// bytes in `std::io::Cursor` to stream them.
    pub fn take_binary(&self, binary: BinaryAsset) -> anyhow::Result<Vec<u8>>;
    /// Take everything the read fetched: at least a ranged read's range, up to
    /// the whole file when the source could not read just part of it (ADR 0048).
    /// Counts as the one take.
    pub fn take_binary_range(&self, binary: BinaryAsset) -> anyhow::Result<BinaryRange>;
    /// Take a `load_binary_mapped` as `FileBytes` (derefs to `[u8]`, cheap to
    /// clone, `Send + Sync`, `is_mapped()`); any other binary load comes on
    /// the heap as `take_binary` gives it. `take_binary` and
    /// `take_binary_range` refuse a mapped load with `BinaryAssetMapped` and
    /// leave it (ADR 0098). Counts as the one take.
    pub fn take_binary_mapped(&self, binary: BinaryAsset) -> anyhow::Result<FileBytes>;

    // --- Completion settle (host-runner-facing) ---
    //
    // Reference host runners call this between frames; game code does not.

    /// Drain completed loads. Pure data outputs become `Ready` here;
    /// image/font/sound outputs are routed into the renderer/audio install
    /// queues and become `Ready` after those subsystems prepare.
    pub fn prepare(&mut self) -> anyhow::Result<()>;

    // --- Load bridge (host-runner-facing) ---
    //
    // Wired once at startup. Complete host runners do this internally;
    // custom host runners call these methods themselves.

    /// Take ownership of the load request / completion channels. Called once
    /// at startup. Subsequent calls return `None`.
    pub fn load_channels(&mut self) -> Option<LoadChannels>;

    /// `Send + Sync` dependency requester handed to worker/load pumps. Workers
    /// pass it to `LoadDeps` so custom loaders can request virtual-path
    /// dependencies without filesystem, renderer, or audio access.
    pub fn dependency_requester(&self) -> std::sync::Arc<dyn LoadDependencyRequester>;
}

pub struct LoadChannels {
    pub requests:    LoadRequestRx,
    pub completions: CompletedLoadTx,
}

pub fn decode_load_request_with_deps(
    request: &LoadRequest,
    bytes: Vec<u8>,
    deps: LoadDeps,
) -> CompletedLoad;
```

`Assets` is wired to the live `Renderer` and `Audio` instances at construction (host-side); that wiring is internal and not part of the game-facing API.

### Loaders (extension point)

Loaders are how `Assets` learns about new file formats. Game authors return them from `Game::loaders()`; third-party crates publish `Loader` impls for their archives. Outside startup registration, runtime game code only calls `load_*` / `load::<T>` and never interacts with the trait.

A loader has **one** responsibility: parse bytes into the asset's `Output`. `Assets::prepare` settles pure data outputs directly; installing parsed image/font/sound payloads into engine resources is the matching subsystem's responsibility, drained between frames by `Assets::prepare_renderer`, `Assets::prepare_audio`, `Renderer::prepare`, and `Audio::prepare`.

```rust
/// Parses a stream of bytes into a value of type `Output`. Runs on the host
/// runner's worker/load pump (off the game thread on platforms with worker
/// threads; through an async task on wasm; between frames on libretro).
/// The framework wraps the
/// returned value in a `Handle<Output>` and binds it to the originating
/// load request.
pub trait Loader: Send + Sync + 'static {
    /// The value type the loader produces. Pure Rust data — no renderer,
    /// audio, or backend-native handles. It may contain asset handles returned
    /// by `LoadDeps`. `Asset` is a marker trait (`Send + Sync + 'static`).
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
/// without touching the renderer or audio. Built-in handles returned here are
/// opaque while `Loader::load` is running: store them in the loader output, but
/// do not query direct handle readiness/error/dimensions from the worker.
/// Owner-side queries happen later on the game thread through `Assets`,
/// `Renderer`, or `Audio`.
pub struct LoadDeps { /* sender into the load-request channel + dedup table */ }

impl LoadDeps {
    /// Enqueue a dependent load by path. Returns a `Loading` handle
    /// (`Handle<T>` or built-in alias) exactly like the game-facing
    /// `Assets::load::<T>`. Paths are explicit: `AssetPath::relative(...)`
    /// resolves beside the parent asset and `AssetPath::root(...)` starts at
    /// the asset root.
    pub fn load<T: Asset>(&self, path: AssetPath)             -> anyhow::Result<Handle<T>>;
    pub fn load_image (&self, path: AssetPath)                -> anyhow::Result<Image>;
    pub fn load_audio (&self, path: AssetPath)                -> anyhow::Result<Sound>;
    pub fn load_ttf   (&self, path: AssetPath)                -> anyhow::Result<Font>;
    pub fn load_binary(&self, path: AssetPath)                -> anyhow::Result<BinaryAsset>;
}

pub enum AssetPath { Relative(String), Root(String) }
impl AssetPath {
    pub fn relative(path: impl Into<String>) -> Self;
    pub fn root(path: impl Into<String>) -> Self;
}
```

Example sidecar loaders use parent-relative paths for files referenced beside the parent:

```rust
let image = deps.load_image(AssetPath::relative(image_path_from_xml))?;
let palette = deps.load::<PaletteFileData>(AssetPath::root("examples/assets/shared.pal"))?;
```

When a custom asset stores a renderer-backed image dependency, do not wait for the image to become ready before creating renderer resources that can accept pending handles. Gate on the pure metadata you need to read, copy out owned values in a short readiness scope, then build renderer resources once:

```rust
if self.sheet_scene.is_none() {
    let Some((image, idle_rect)) = ({
        match ctx.assets.readiness(self.kenney_sheet)? {
            AssetReadiness::Loading => None,
            AssetReadiness::Failed(error) => anyhow::bail!("failed to load sheet XML: {error}"),
            AssetReadiness::Ready(data) => Some((data.image, data.rect("idle")?)),
        }
    }) else {
        return Ok(());
    };

    // The XML/custom asset is ready. Do not wait for the sheet image to be ready.
    // Renderer resources accept pending image handles and become drawable later.
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("failed to load sheet image: {error}");
    }
    let sheet = ctx.renderer.create_sprite_sheet(image)?;
    let idle = ctx.renderer.sprite_region(&sheet, idle_rect)?;
    let sprite = ctx.renderer.create_sprite(
        SpriteSource::SpriteRegion(idle),
        SpriteInit::new(self.layer),
    )?;
    self.sheet_scene = Some(SheetScene { sheet, idle, sprite });
}
```

After building resources, surface late sprite-region errors with `ctx.renderer.sprite_region_error(region)?` so failed image loads or invalid rectangles do not silently leave only the clear color on screen.

**Disambiguation when extensions overlap.** Loaders are keyed on the pair `(extension, TypeId of requested asset value)`. The same extension with different output types can coexist — `Assets::load::<T>(path)` then dispatches by `T`. Registering the same `(extension, TypeId)` pair is rejected so accidental loader replacement is a startup error. The built-in raw-byte `BinaryAssetData` loader is the only terminal fallback: `load_binary(path)` / `load::<BinaryAssetData>(path)` can resolve for any extension by returning the fetched bytes unchanged. For every other requested asset type, if no loader is registered for the matching `(extension, T)` pair, the handle resolves to a failed asset state.

### Loading (host-runner-facing types)

Game code never touches these directly — it goes through `ctx.assets.load_*` / `ctx.assets.load::<T>`. The host runner uses them to bridge between `Assets`'s load channels and platform I/O. The host's contract is uniform: pull a request, fetch seekable bytes for its path, build `LoadDeps` from `Assets::dependency_requester()`, call `decode_load_request_with_deps(&request, bytes, deps)`, and push the typed completion back.

```rust
pub type LoadRequestId = u64;

pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

pub struct LoadRequest {
    pub id:              LoadRequestId,
    pub path:            String,
    pub kind:            AssetKind,
    pub asset_type:      std::any::TypeId,
    pub asset_type_name: &'static str,
    pub route:           LoaderRoute,
    pub loader:          Option<BoxedLoader>,
}

/// Typed payload produced by a built-in decoder or request-carried custom loader.
/// `Custom` carries a boxed `Asset` output value downcast by `Assets` against the
/// `asset_type` recorded on the originating `LoadRequest`.
pub enum LoadedAsset {
    Image(ImageData),
    Sound(SoundData),
    Font(TtfFontData),
    Binary(BinaryAssetData),
    Custom { type_id: std::any::TypeId, value: Box<dyn std::any::Any + Send + Sync> },
}

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: Result<LoadedAsset, std::sync::Arc<anyhow::Error>>,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopRegion { /* private fields */ }
impl LoopRegion {
    // `start..end`, `start..` (loops through the end of the sound), or `..end`.
    pub fn seconds(range: impl std::ops::RangeBounds<f32>) -> anyhow::Result<Self>;
    // Sample frames at the sound's own rate; `start..=last` also works.
    pub fn frames(range: impl std::ops::RangeBounds<u64>) -> anyhow::Result<Self>;
    pub fn start_frame(self, sample_rate: u32) -> u64;
    pub fn end_frame(self, sample_rate: u32) -> Option<u64>;       // None = end of sound
    pub fn start_seconds(self, sample_rate: u32) -> f64;
    pub fn end_seconds(self, sample_rate: u32) -> Option<f64>;
    // Resolves an open end and checks the range against the sound (backends use this).
    pub fn frame_range(self, sample_rate: u32, total_frames: u64) -> anyhow::Result<std::ops::Range<u64>>;
}

pub struct PlayParams {
    pub volume:  f32,                  // default 1.0
    pub pan:     f32,                  // default 0.0
    pub pitch:   f32,                  // default 1.0
    pub looping: bool,                 // default false
    pub loop_region: Option<LoopRegion>, // default None
    pub group:   Option<AudioGroupId>, // default None
}
impl Default for PlayParams { /* … */ }
impl PlayParams {
    pub fn volume(self, volume: f32) -> Self;
    pub fn pan(self, pan: f32) -> Self;
    pub fn pitch(self, pitch: f32) -> Self;
    pub fn group(self, group: AudioGroupId) -> Self;
    pub fn looped(self) -> Self;
    pub fn loop_region(self, region: LoopRegion) -> Self;
    pub fn one_shot(self) -> Self;
}

/// Sound payload variants. Audio loaders produce `SoundData` wrapping one of
/// these variants; `Audio::create_sound` accepts a `SoundPayload` directly.
/// All variants are pure Rust data — backend-native handles never appear
/// here. `Clone` so helpers can fan a composite-asset payload (e.g. an `.snd`
/// archive entry) into multiple `Sound` handles via `Audio::create_sound`.
#[derive(Clone)]
pub enum SoundPayload {
    /// Pre-decoded interleaved PCM. Accepted by every audible backend; installs
    /// synchronously. `Audio::create_sound(Pcm)` returns a `Ready` `Sound`;
    /// loaded PCM sounds become `Ready` on the `Audio::prepare` tick that
    /// installs the routed payload.
    Pcm(DecodedPcm),
    /// Game-fed PCM stream ([ADR 0035](../adr/0035-audio-formats-streaming-and-pcm-streams.md)).
    /// Installs `Ready` at once on every audible backend.
    PcmStream(PcmStreamConfig),
    /// Encoded bytes; the active backend decodes on install. May install
    /// synchronously, through native worker completion, or asynchronously
    /// (e.g. `WebAudioBackend` via `decodeAudioData`). Backends that don't
    /// support encoded payloads reject the variant synchronously
    /// (`Err`); accepted-but-async installs return a `Sound` that
    /// starts in `Loading`. `mime` is a hint (e.g. "audio/wav",
    /// "audio/ogg") — backends may sniff bytes.
    Encoded { bytes: Vec<u8>, mime: &'static str },
    /// Streamed encoded audio. Produced by built-in long compressed music loads;
    /// byte sources share one immutable compressed allocation across framework
    /// and backend state. Raw source mechanics are not normal game code.
    Streamed { source: StreamedAudioSource, mime: &'static str },
}

#[derive(Clone)]
pub enum StreamedAudioSource {
    Url(String),
    Bytes(std::sync::Arc<[u8]>),
}

pub struct Audio { /* contains Box<dyn AudioBackend> */ }

impl Audio {
    /// Construction (host runner side; game code never sees it).
    /// The host runner picks the backend appropriate for the platform —
    /// native desktop's software mixer, WebAudioBackend on wasm, future
    /// libretro software mixer, or a custom impl. Same `Audio` type everywhere.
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
    /// - `SoundPayload::Pcm` installs synchronously on every audible backend; the
    ///   returned `Sound` is `Ready` on return.
    /// - Other payloads install according to the active backend:
    ///   unsupported payloads fail immediately (`Err`); synchronously
    ///   supported payloads return `Ready`; async-supported payloads
    ///   return a `Sound` that starts in `Loading` and becomes `Ready`
    ///   through `Audio::prepare`.
    ///
    /// `Audio::sound_status(sound)` is the authoritative readiness check.
    pub fn create_sound(&mut self, payload: SoundPayload) -> anyhow::Result<Sound>;

    pub fn sound_status(&self, sound: Sound) -> anyhow::Result<ResourceStatus>;
    pub fn sound_error(&self, sound: Sound) -> anyhow::Result<Option<String>>;
    pub fn unload_sound(&mut self, sound: Sound) -> anyhow::Result<()>; // idempotent

    /// A sound the game feeds with its own samples (synthesizers, tracker or
    /// MIDI players, custom codecs). Ready at once; plays one voice at a time,
    /// takes no loop region, never ends on its own, and is silent while empty.
    pub fn create_pcm_stream(&mut self, config: PcmStreamConfig) -> anyhow::Result<Sound>;
    /// Appends interleaved frames; returns the frames accepted (as many as fit).
    pub fn push_pcm(&mut self, stream: Sound, samples: &[i16]) -> anyhow::Result<usize>;
    pub fn pcm_stream_free_frames(&self, stream: Sound) -> anyhow::Result<usize>;

    pub fn create_group(&mut self) -> anyhow::Result<AudioGroupId>;
    pub fn destroy_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>; // idempotent; stops members
    /// Multiplies every member's volume, now and for later plays (default 1).
    pub fn set_group_volume(&mut self, group: AudioGroupId, volume: f32) -> anyhow::Result<()>;
    pub fn group_volume(&self, group: AudioGroupId) -> anyhow::Result<f32>;

    /// False until a browser's first user gesture; true on every other host.
    pub fn is_unlocked(&self) -> bool;

    /// Start playback. Does not fail solely because of the sound's load state —
    /// see "Play-on-loading semantics" in §1. A ready sound can return an
    /// actionable error when its backend has no temporary playback capacity;
    /// a voice accepted while loading remains queued at that same boundary.
    /// Returns `Err(StaleHandle)` if `params.group` names a destroyed/unknown
    /// group. Returns a fresh `PlaybackHandle` valid until the voice finishes.
    pub fn play(&mut self, sound: Sound, params: PlayParams) -> anyhow::Result<PlaybackHandle>;

    /// Stop one playback instance. No-op if the voice has already finished
    /// or the handle is unknown (never existed).
    pub fn stop(&mut self, handle: PlaybackHandle);

    /// Pause one playback instance without destroying its playback position.
    /// No-op if the voice has already finished or the handle is unknown.
    pub fn pause(&mut self, handle: PlaybackHandle) -> anyhow::Result<()>;

    /// Resume a paused playback instance from its preserved playback position.
    /// No-op if the voice has already finished or the handle is unknown.
    pub fn resume(&mut self, handle: PlaybackHandle) -> anyhow::Result<()>;

    /// Stop every active voice in the group.
    pub fn stop_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>;

    /// Stop every playback: queued, playing, or paused.
    pub fn stop_all(&mut self);

    /// Update playback parameters mid-flight. No-op for a finished or unknown voice.
    pub fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> anyhow::Result<()>;

    // --- Install bridge (host-runner-facing) ---

    /// Advance pending installs in the active audio backend. Called by
    /// the host runner between frames, before the next `Game::frame`.
    /// For loaded sounds, `Assets::prepare` has already routed completed
    /// payloads here; direct async `create_sound` installs are also polled here.
    /// Cheap by construction for PCM loader paths — heavy decode happened on
    /// the worker/load pump inside `Loader::load`. Backend-native encoded
    /// paths may decode asynchronously inside the backend; this method polls
    /// and completes those installs.
    ///
    /// On backends with synchronous install (e.g. software mixers accepting PCM),
    /// every install completes during this call and affected pending
    /// `Sound` handles flip to `Ready` (or `Failed`).
    ///
    /// On backends with asynchronous install (e.g. `WebAudioBackend`'s
    /// `Encoded` path, which uses `decodeAudioData`), some installs
    /// may not finish in this call. Those sounds stay `Loading` and
    /// finish on a subsequent `prepare`. Game code observes only
    /// `sound_status()` — the multi-tick install is invisible above the
    /// readiness invariant.
    pub fn prepare(&mut self) -> anyhow::Result<()>;

    // --- Mixer output bridge (host-runner-facing) ---

    /// Drain the next `buffer.len()` interleaved i16 samples into `buffer`.
    /// Delegates to the active backend: software-mixer backends
    /// produce real PCM; graph-based backends (WebAudioBackend) leave it
    /// untouched and rely on the platform's own audio output. Always called from the
    /// game thread (`Audio` is !Send):
    ///   - hosts that own their output give the mixer to a sound thread
    ///     instead (ADR 0108), and call this only without a device.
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
pub struct BackendSoundId(u64);
impl BackendSoundId {
    pub fn new(id: u64) -> Self;
    pub fn raw(self) -> u64;
}

pub struct BackendPlaybackId(u64);
impl BackendPlaybackId {
    pub fn new(id: u64) -> Self;
    pub fn raw(self) -> u64;
}

pub enum BackendInstall {
    Ready(BackendSoundId),
    Pending,
    /// No room now (a bounded decode queue is full); nothing was kept, and
    /// `Audio` offers the payload again on each later `prepare`, every
    /// waiting sound in turn.
    Deferred,
}

pub enum BackendPlay {
    Started(BackendPlaybackId),
    Deferred(BackendPlayDeferredReason),
    Suppressed,
}

pub enum BackendPlayDeferredReason {
    Capacity { resource: &'static str, limit: usize },
}

pub enum BackendStartGate {
    Open,
    Suppress,
}

pub enum BackendResume {
    Resumed,
    Pending,
    Finished,
}

pub enum BackendPlaybackEvent {
    ResumeCompleted,
    ResumeFailed(String),
    Finished,
}

pub trait AudioBackend: 'static {
    /// Check whether the host currently permits a submitted playback to be retained.
    /// Browser audio unlock can return `Suppress` before a user gesture.
    fn playback_start_gate(&self) -> BackendStartGate;

    /// Plain unlock query behind `Audio::is_unlocked` (default true). `Audio`
    /// retries queued looping voices once it turns true.
    fn is_unlocked(&self) -> bool { true }

    /// Begin installing a sound payload into the backend. Returns whether
    /// the provided framework id is immediately usable (`Ready`) or reserved
    /// for an asynchronous install (`Pending`). Pending sounds are not usable yet —
    /// `play()` queues the voice until completion lands via `poll_installs`.
    /// Backends reject payload variants they don't support with `Err`
    /// (rejection is synchronous; no backend sidecar is retained).
    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall>;

    /// Drain completion events for previously installed `Pending` sounds.
    /// Each item is `(sound_id, Ok(backend_id))` for a successful install or
    /// `(sound_id, Err(_))` for a failed one. `Audio::prepare` calls this once
    /// per tick and flips the corresponding `Sound` handle states. Backends with only
    /// synchronous installs return an empty vector.
    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        Vec::new()
    }

    /// Cancel backend work previously accepted as `BackendInstall::Pending`.
    /// Core calls this on explicit unload and `Audio` teardown. Backends release
    /// physically cancelable work promptly. Unabortable async work, such as a
    /// started browser `decodeAudioData`, remains charged until settlement and
    /// must discard its result without materializing an installed sound.
    /// Synchronous-only and custom backends may keep the default no-op.
    fn cancel_sound_install(&mut self, sound_id: u64) {}

    /// Drop a previously-installed backend sound. Called on explicit
    /// `Audio::unload_sound` and when `Audio` itself is dropped. If a sound is
    /// unloaded while installation is pending, `Audio` discards the request and
    /// calls `cancel_sound_install`; `drop_sound` is called only if a real
    /// backend object was installed or an eventual successful backend ID is
    /// reported despite cancellation.
    fn drop_sound(&mut self, sound: BackendSoundId) {}

    /// Appends whole interleaved frames to a `PcmStream` sound's buffer and
    /// returns the frames accepted (at most its free space). The default
    /// rejects PCM streams.
    fn push_pcm(&mut self, sound: BackendSoundId, samples: &[i16]) -> anyhow::Result<usize>;
    fn pcm_stream_free_frames(&self, sound: BackendSoundId) -> usize; // default 0

    /// `Deferred` is temporary: core returns it as a direct `Audio::play`
    /// error for a ready sound, but keeps a previously accepted loading voice
    /// queued and retries it through bounded `Audio::prepare` work.
    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> anyhow::Result<BackendPlay>;
    fn stop(&mut self, playback: BackendPlaybackId) {}
    fn pause(&mut self, playback: BackendPlaybackId) -> anyhow::Result<()>;
    fn resume(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<BackendResume>;
    fn set_params(&mut self, playback: BackendPlaybackId, params: &PlayParams) -> anyhow::Result<()>;
    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        Vec::new()
    }

    /// Software-mixer backends produce mixed PCM; graph-based backends leave
    /// the buffer untouched (output is handled by the platform's audio graph).
    fn fill(&mut self, _buffer: &mut [i16]) {}
}
```

**Backend shapes:**

```rust
/// Software mixer in framework Rust code for callback/push hosts. Native
/// desktop, Android, iOS, and libretro share this behavior through `engine-audio`. Must accept
/// `SoundPayload::Pcm`; encoded and streamed support is host-runner-specific.
pub struct SoftwareMixerBackend { /* … */ }
impl SoftwareMixerBackend {
    pub fn new(config: AudioConfig) -> Self;
}
impl AudioBackend for SoftwareMixerBackend { /* … */ }

/// Web Audio bridge for wasm host runners. Accepts all current `SoundPayload` variants:
/// - `Pcm`     → uploaded to an `AudioBuffer` via `copyToChannel` (synchronous).
/// - `Encoded` → decoded via `AudioContext.decodeAudioData` (asynchronous;
///               the backend returns `BackendInstall::Pending`, stores
///               the resulting `AudioBuffer` keyed by that id, and reports
///               completion through `poll_installs`).
/// - `Streamed` → played through browser media elements, using Blob URLs for
///                buffer-backed sources.
/// `fill` is a no-op — output is driven by the browser's audio graph.
pub struct WebAudioBackend { /* … */ }
impl WebAudioBackend {
    pub fn new(/* AudioContext handle */) -> anyhow::Result<Self>;
}
impl AudioBackend for WebAudioBackend { /* … */ }
```

A third party can implement `AudioBackend` for a target the framework hasn't seen yet (FMOD, Wwise, …) without engine changes — and game code doesn't move.

### Inputs

```rust
// Host side (engine_core::host::input): one collector per host runner.
impl HostInput {
    pub fn new(config: &ValidatedInputConfig) -> Self;
    pub fn key(&mut self, key: KeyboardKey, down: bool, time: Duration);
    pub fn connect_controller(&mut self, slot: ControllerSlot, name: &str, time: Duration);
    pub fn disconnect_controller(&mut self, slot: ControllerSlot, time: Duration);
    pub fn controller(&mut self, slot: ControllerSlot, frame: HostControllerFrame, time: Duration);
    pub fn system_button(&mut self, button: SystemButton, down: bool, time: Duration);
    pub fn release_all(&mut self, time: Duration);        // focus loss, hidden page
    pub fn is_key_bound(&self, key: KeyboardKey) -> bool;  // browser preventDefault policy
    pub fn set_capabilities(&mut self, capabilities: InputCapabilities);
    pub fn sample_into(&mut self, time: Duration, pointer: PointerInputSnapshot,
                       bindings: &InputBindings, out: &mut SampledInputs);
}
```

Host runners translate platform devices into raw transitions and hand them to
the shared `HostInput` collector ([ADR 0036](../adr/0036-input-events-raw-devices-and-runtime-bindings.md)):
physical keys with a timestamp, controller frames per slot in the W3C standard
layout (`HostControllerFrame`: 16 `ControllerButton`s and two sticks with Y
growing downward), connections, and host-only system keys such as Android's
Back. Once per frame the collector replays the transitions since the previous
sample in time order and writes `SampledInputs`: player and system buttons
through the game's `InputBindings`, raw keyboard and controller snapshots, and
the ordered event list. Mapping lives in the collector, so every host applies
bindings, controller assignment, edge rules, and focus-loss suppression the
same way.

Games read three layers:

- **Portable controls.** `ctx.input.players()` and `ctx.input.system()` with
  `PlayerButton::{Up, Down, Left, Right, A, B, C, X, Y, Z, Start, Select}` and
  `SystemButton::{Back, Menu}`. `A/B/C/X/Y/Z` are portable arcade/fighter
  labels, not gamepad face labels. Named actions (`ActionBinding`) aggregate
  controls; an action is down while any of its controls is.
- **Raw devices.** `ctx.input.keyboard()` reports every `KeyboardKey`, bound
  or not; `ctx.input.controllers()` reports every `ControllerSlot` (up to
  `MAX_CONTROLLERS`) with connection, name, buttons, and stick axes. Use them
  for "press a key or button" capture, debug keys, or game-owned mappings.
- **Ordered events, one list per level.** `ctx.input.control_events()` lists
  `Player`/`System` transitions (after bindings) for gameplay;
  `ctx.input.device_events()` lists key, pad button, and connection
  transitions (before bindings) for controls screens. Both share a run-wide
  `sequence` (a device event is numbered just before the control events it
  caused) and a host `time` on the clock of `ctx.input.sample_time()`. A tap
  the host saw whole appears as press and release. At most
  `MAX_INPUT_EVENTS` per list per frame; past it that list is cut and its
  `*_overflowed()` flag is true while snapshots stay right.

`ButtonState::pressed`/`released` report any press or release since the
previous frame, so a sub-frame tap reads as pressed and released while not
down, on keys, pad buttons, player buttons, and actions alike.

`InputConfig` declares the player count, the starting keyboard bindings, and
named actions. `ctx.input_bindings` (`InputBindings`) holds the bindings in
use: `set_keyboard`/`reset_keyboard` replace them (validated with the same
limits), and `set_controller_player` makes a slot drive another player or
none (by default slot 0 drives P1, slot 1 P2, up to the declared players). Changes apply from the next frame;
keys and pads held across a change drive nothing until released. Saving
bindings is game data: store `KeyboardKey::code` names through `ctx.storage`.

The default controller mapping is South -> `A`, East -> `B`, West -> `X`,
North -> `Y`, left shoulder -> `C`, right shoulder -> `Z`, Select/Start ->
player `Select`/`Start`, d-pad and left stick -> directions with a fixed
`0.35` deadzone. Triggers, stick clicks, and the right stick are raw-only.

Per host:

- **Native desktop:** winit physical keys and gilrs pads. gilrs events are
  drained in order with their timestamps; a new pad takes the first free slot
  and a disconnect frees it. gilrs maps pads with SDL's controller database.
  A button is also down when the pad's own element for it is down and the
  mapping leaves that element out (on Linux, where the kernel names elements),
  so trigger buttons work on pads whose database entry expects trigger axes.
  The C and Z of six-button pads press the shoulders, as on Android.
- **Android:** the host reads the activity's input queue (ADR 0054). A new pad
  takes the first free slot, with its name, sticks and hat D-pad; triggers are
  digital. The device list is checked once a second, so pads appear and leave
  within that. A device with only a D-pad and center stands in for a pad until a
  real one connects, and its arrows are also keyboard arrows. Keyboards never
  press a pad. Back and Menu are system buttons, except from a pad, where they
  are `Select` and `Start`.
- **iOS:** hardware keyboards, touch, and GameController pads with an
  extended gamepad profile, each in the first free slot, found within a
  quarter second (ADR 0065).
- **Browser:** DOM `KeyboardEvent.code` with `timeStamp`; gamepads polled
  once per frame while one is connected, and otherwise at the frame after a
  `gamepadconnected` or `gamepaddisconnected`, after the page is focused or
  shown again, and twice a second (ADR 0085),
  slot N = `getGamepads()[N]`, stamped with `Gamepad.timestamp`. `mapping == "standard"` pads use the W3C layout, as
  do the pads Android browsers hand over without the word, in that layout's
  arrays (ADR 0079); other pads use their SDL layout when the tables know
  them (ADR 0078), else a generic one (DirectInput button order, left stick,
  a Chromium hat axis as the D-pad; ADR 0065). While the canvas has focus
  the page keeps bound keys from the browser always, and other keys too
  unless Ctrl, Alt, or Meta is held, or the key is Tab or F1-F12.
- **Libretro:** one RetroPad per player port, polled per `retro_run` and
  stamped with frame time; no keyboard. L3 and R3 on any port are also
  `SystemButton::Back` and `Menu` (named in the input descriptors).
  `ctx.input.capabilities()` reports no keyboard and that the frontend
  remaps controls, so games can hide their own controls screen.

Focus loss, hidden tabs, and Android pause call `release_all`: every held key
and button reports one release, and pad buttons or sticks held through it stay
ignored until let go. Hidden/pagehide also resets the next `dt` to zero. The
engine does not pause the game.

```rust
const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
];

fn config() -> GameConfig {
    GameConfig {
        input: InputConfig::default().with_keyboard(KEYS),
        ..GameConfig::default()
    }
}

fn frame(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    if ctx.input.players().p1().a().pressed() {
        // jump, confirm, attack, etc.
    }
    // Controls screen: bind the next key pressed to P1's A.
    if let Some(key) = ctx.input.keyboard().pressed_keys().next() {
        ctx.input_bindings.set_keyboard(&[
            KeyboardBinding::player(key, PlayerId::P1, PlayerButton::A),
        ])?;
    }
    Ok(())
}
```

Rumble (ADR 0055) is a per-slot request table, applied after the frame:

```rust
pub const MAX_RUMBLE_DURATION: Duration; // 5 s, what browsers accept

pub struct RumbleEffect { /* strong, weak in 0.0..=1.0, duration */ }
impl RumbleEffect {
    pub fn dual(strong: f32, weak: f32, duration: Duration) -> Self;
    pub fn uniform(strength: f32, duration: Duration) -> Self;
    pub fn strong(self) -> f32;
    pub fn weak(self) -> f32;
    pub fn duration(self) -> Duration;
    pub fn is_silent(self) -> bool;     // no strength or no time: a stop
}

pub struct Rumble { /* last request per controller slot this frame */ }
impl Rumble {
    pub fn play(&mut self, slot: ControllerSlot, effect: RumbleEffect);
    pub fn stop(&mut self, slot: ControllerSlot);
    pub fn stop_all(&mut self);
}

impl ControllerSnapshot {
    pub fn has_rumble(&self) -> bool;  // the host can rumble this pad
}
```

The last request for a slot in a frame wins and nothing allocates, so a
game may ask from replayed steps. Each request that reaches the host starts
its effect over. Hosts: gilrs force feedback on Linux and Windows (50 ms
steps), the pad's own `Vibrator` on Android (one strength), the Gamepad
API's `vibrationActuator` in browsers that have it, the frontend's rumble
interface on libretro (ended by the core on the frame clock); nothing on
macOS and iOS.

Not covered yet: text input, multi-touch, analog trigger values, rumble on
iOS, and libretro keyboard callbacks (see the backlog).

### Renderer (selected — full surface to be expanded)

```rust
pub enum SpriteSource {
    Image(Image),
    SpriteRegion(SpriteRegion),
    PaletteVariant(PaletteVariant),
}

pub enum Projection {
    Letterbox,
    IntegerScale,
    Stretch,
}

pub struct ViewportConfig {
    pub size: UVec2,
    pub projection: Projection,
}

impl ViewportConfig {
    pub const fn letterbox(size: UVec2) -> Self;
    pub const fn integer_scale(size: UVec2) -> Self;
    pub const fn stretch(size: UVec2) -> Self;
    pub const fn with_size(self, size: UVec2) -> Self;
    pub const fn with_projection(self, projection: Projection) -> Self;
    pub fn fit_to_physical_output(self, physical_output_size: UVec2) -> ProjectionFit;
}

pub enum InvalidLogicalViewport {
    ZeroSize { width: u32, height: u32 },
    ExceedsMaximum { width: u32, height: u32, max_width: u32, max_height: u32 },
}

pub struct RendererConfig {
    pub viewport: ViewportConfig,
    pub clear_color: Color,
    pub backend_caps: RendererBackendCaps,
}

pub struct RendererBackendCaps {
    pub max_texture_size: UVec2,
    pub max_logical_viewport_size: UVec2,
    pub uploads_textures: bool,
    pub grey_textures: bool,
}

pub struct Renderer { /* ... */ }

impl Renderer {
    // Host runners construct this facade only through
    // host::RuntimeBuilder::take_renderer. Game code never sees RendererConfig.
    pub fn viewport(&self) -> ViewportConfig;
    pub fn max_logical_viewport_size(&self) -> UVec2;
    pub fn set_logical_viewport(&mut self, viewport: ViewportConfig) -> anyhow::Result<()>;
    pub fn render_resolution(&self) -> RenderResolution;          // Output (default) or Logical (ADR 0040)
    pub fn set_render_resolution(&mut self, resolution: RenderResolution);
    pub fn clear_mode(&self) -> ClearMode;                         // Always (default) or Never (ADR 0060)
    pub fn set_clear_mode(&mut self, mode: ClearMode);             // Never draws over the frame before, kept offscreen
    pub fn frame_image(&self) -> FrameImage;                       // WhenNeeded (default) or Kept (ADR 0060)
    pub fn set_frame_image(&mut self, image: FrameImage);          // Kept: cleared frames go into the kept image too
    pub fn required_frame_image(&self) -> FrameImage;              // Kept while ClearMode::Never or a present color applies
    pub fn repeat_frame(&mut self);                                // show the last frame again on the next render
    pub fn present_color(&self) -> PresentColor;                   // identity (default): the picture shown as drawn
    pub fn set_present_color(&mut self, color: PresentColor);      // multiply and add the whole picture as it is shown
    pub fn max_texture_size(&self) -> u32;
    pub fn prewarm(&mut self, source: &SpriteSource);              // upload ahead of first use (ADR 0033)
    pub fn has_pending_work(&self) -> bool;                        // loading, deferred, or unrendered prewarm work

    // --- Images: synchronous in-memory constructors ---
    //
    // High-level path-based loading is on `Assets` (`ctx.assets.load_image`).
    // These are the in-memory escape hatches for tests, baked-in defaults, or
    // helper crates that have already parsed their own format.

    pub fn create_image(&mut self, data: ImageData) -> anyhow::Result<Image>;   // sync; handle returns Ready

    // Owner-side queries are authoritative; built-in handles expose no
    // handle-only readiness or payload lookup methods.
    pub fn image_status(&self, image: Image) -> anyhow::Result<ResourceStatus>;
    pub fn image_error(&self, image: Image) -> anyhow::Result<Option<String>>;
    pub fn image_dimensions(&self, image: Image) -> anyhow::Result<Option<(u32, u32)>>;
    pub fn unload_image(&mut self, image: Image) -> anyhow::Result<()>; // idempotent

    pub fn create_indexed_image(&mut self, data: IndexedImageData) -> anyhow::Result<IndexedImage>;

    pub fn palette_variant(
        &mut self,
        source:  IndexedImage,
        palette: Palette,
        policy:  MaskPolicy,
    ) -> anyhow::Result<PaletteVariant>;
    pub fn update_palette_variant(
        &mut self,
        variant: PaletteVariant,
        palette: Palette,
    ) -> anyhow::Result<()>;
    pub fn unload_indexed_image(&mut self, indexed: IndexedImage) -> anyhow::Result<()>;
    pub fn destroy_palette_variant(&mut self, variant: PaletteVariant) -> anyhow::Result<()>;
    // Free only what no sprite or mesh draws (hidden ones count); true when it is gone (ADR 0068).
    pub fn unload_image_if_unused(&mut self, image: Image) -> anyhow::Result<bool>;
    pub fn unload_indexed_image_if_unused(&mut self, image: IndexedImage) -> anyhow::Result<bool>;
    pub fn destroy_palette_variant_if_unused(&mut self, variant: PaletteVariant) -> anyhow::Result<bool>;

    // --- Atlases (images the engine packs and frees as a unit, ADR 0043) ---
    pub fn create_atlas(&mut self) -> anyhow::Result<Atlas>;
    // Pages of `config.page_size` texels a side (a power of two, 256 to 2048; ADR 0071).
    pub fn create_atlas_with(&mut self, config: AtlasConfig) -> anyhow::Result<Atlas>;
    pub fn create_image_in(&mut self, atlas: Atlas, data: ImageData) -> anyhow::Result<Image>;
    pub fn create_indexed_image_in(
        &mut self,
        atlas: Atlas,
        data: IndexedImageData,
    ) -> anyhow::Result<IndexedImage>;
    pub fn destroy_atlas(&mut self, atlas: Atlas) -> anyhow::Result<()>; // idempotent
    // Pages (whole rows), the cells images take of them, and images too large for a page.
    pub fn atlas_memory(&self, atlas: Atlas) -> anyhow::Result<AtlasMemory>;
    // Add only while the atlas then takes at most `most_total_bytes`; `Full(data)` changes nothing (ADR 0070).
    pub fn try_create_image_in(
        &mut self,
        atlas: Atlas,
        data: ImageData,
        most_total_bytes: u64,
    ) -> anyhow::Result<AtlasAdmission<Image, ImageData>>;
    pub fn try_create_indexed_image_in(
        &mut self,
        atlas: Atlas,
        data: IndexedImageData,
        most_total_bytes: u64,
    ) -> anyhow::Result<AtlasAdmission<IndexedImage, IndexedImageData>>;
    // What each page takes and holds, and which page an image lies on.
    pub fn atlas_pages(&self, atlas: Atlas, into: &mut Vec<AtlasPageMemory>) -> anyhow::Result<()>;
    pub fn image_atlas_page(&self, image: Image) -> Option<AtlasPageId>;
    pub fn indexed_image_atlas_page(&self, image: IndexedImage) -> Option<AtlasPageId>;
    // The renderer's palette pages, shared by every atlas.
    pub fn palette_memory(&self) -> PaletteMemory;
    // Writes so far into a page a submitted frame may still read (ADR 0071).
    pub fn busy_texture_writes(&self) -> u64;

    // --- Sprite sheets (regions of one already-packed image) ---
    pub fn create_sprite_sheet(&mut self, image: Image) -> anyhow::Result<SpriteSheet>;
    pub fn sprite_region(
        &mut self,
        sheet: &SpriteSheet,
        rect: SpriteRegionRect,
    ) -> anyhow::Result<SpriteRegion>;
    pub fn sprite_regions(
        &mut self,
        sheet: &SpriteSheet,
        rects: impl IntoIterator<Item = SpriteRegionRect>,
    ) -> anyhow::Result<Vec<SpriteRegion>>;
    pub fn destroy_sprite_sheet(&mut self, sheet: SpriteSheet) -> anyhow::Result<()>;
    pub fn destroy_sprite_region(&mut self, region: SpriteRegion) -> anyhow::Result<()>;
    pub fn sprite_sheet_image(&self, sheet: SpriteSheet) -> anyhow::Result<Image>;
    pub fn sprite_region_status(&self, region: SpriteRegion) -> anyhow::Result<ResourceStatus>;
    pub fn sprite_region_error(&self, region: SpriteRegion) -> anyhow::Result<Option<String>>;
    pub fn sprite_region_rect(&self, region: SpriteRegion) -> anyhow::Result<SpriteRegionRect>;

    // --- Layers (viewport is singleton logical renderer state) ---
    pub fn create_layer(&mut self, config: LayerConfig) -> anyhow::Result<LayerId>;
    pub fn set_layer_transform(&mut self, layer: LayerId, transform: Transform2D) -> anyhow::Result<()>;
    pub fn set_layer_color(&mut self, layer: LayerId, color: LayerColor) -> anyhow::Result<()>;
    pub fn set_layer_clip(&mut self, layer: LayerId, clip: LayerClip) -> anyhow::Result<()>;
    pub fn clear_layer_clip(&mut self, layer: LayerId) -> anyhow::Result<()>;
    pub fn set_layer_visible(&mut self, layer: LayerId, visible: bool) -> anyhow::Result<()>;
    pub fn destroy_layer(&mut self, layer: LayerId) -> anyhow::Result<()>; // idempotent; cascades to items

    // --- Items: typed create + typed update + destroy ---
    pub fn create_sprite(&mut self, source: SpriteSource, init: SpriteInit) -> anyhow::Result<ItemId>;
    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> anyhow::Result<()>;

    pub fn create_mesh(&mut self, init: MeshInit) -> anyhow::Result<ItemId>;
    pub fn update_mesh(&mut self, item: ItemId, mutation: MeshMutation) -> anyhow::Result<()>;
    // Edit vertices in place; same count and triangles; invalid edits leave the mesh unchanged.
    pub fn update_mesh_vertices(&mut self, item: ItemId, edit: impl FnOnce(&mut [MeshVertex])) -> anyhow::Result<()>;

    pub fn create_text(&mut self, init: TextInit) -> anyhow::Result<ItemId>;
    pub fn update_text(&mut self, item: ItemId, mutation: TextMutation) -> anyhow::Result<()>;
    // Box a string covers (widest line x line count * line height), None while the font loads.
    pub fn measure_text(&self, font: Font, font_size_px: u32, text: &str) -> anyhow::Result<Option<Vec2>>;
    pub fn text_size(&self, item: ItemId) -> anyhow::Result<Option<Vec2>>; // after wrapping and scale
    // Ascent, descent and line height at a size, None while the font loads.
    pub fn font_metrics(&self, font: Font, font_size_px: u32) -> anyhow::Result<Option<FontMetrics>>;

    pub fn destroy_item(&mut self, item: ItemId) -> anyhow::Result<()>; // idempotent; works for any item kind

    // --- Fonts (synchronous in-memory constructors only; path-based load is on Assets) ---
    pub fn create_ttf_font(&mut self, data: TtfFontData) -> anyhow::Result<Font>;
    pub fn create_bitmap_font(&mut self, data: BitmapFontData) -> anyhow::Result<Font>;
    pub fn font_status(&self, font: Font) -> anyhow::Result<ResourceStatus>;
    pub fn font_error(&self, font: Font) -> anyhow::Result<Option<String>>;
    pub fn unload_font(&mut self, font: Font) -> anyhow::Result<()>; // idempotent

    // --- Retained graph/backend prepare (host-runner-facing) ---

    /// Validate retained renderer graph state and perform backend-neutral
    /// renderer preparation. Parsed image/font payloads are installed by the
    /// hidden host-runner bridge `Assets::prepare_renderer(&mut Renderer)`
    /// before this call. Image readiness is renderer CPU/resource readiness;
    /// backend texture upload may still happen lazily during host rendering.
    pub fn prepare(&mut self) -> anyhow::Result<()>;

    /// Rebuild GPU resources from CPU mirrors after context loss. Called by
    /// the host runner before forwarding `on_graphics_reset`. Host runners
    /// also refresh backend caps through their hidden reset bridge before this
    /// step so oversized retained resources, such as bitmap font pages, can be
    /// marked failed with handle diagnostics instead of retrying uploads.
    pub fn rebuild_gpu_state_from_cpu_mirrors(&mut self) -> anyhow::Result<()>;

    // --- Frame ---
    pub fn render(&mut self) -> anyhow::Result<()>;
}
```

Host runners that render through extracted primitives compute the frame's `ProjectionFit` from their physical output size and call the doc-hidden scratch host seam, not a game-facing renderer method. OpenGL-family hosts keep pure `engine_gl` planner state (batch, submission, texture residency, buffer capacity mirrors, and scratch) so primitive extraction, batching, command planning, and vertex/index output can reuse storage frame to frame while actual GL/WebGL/GLES/libretro handles remain host-owned:

```rust
let mut primitives = engine_core::host::RenderPrimitiveScratch::default();
let capabilities = normalize_gl_capabilities_for_this_host()?;
let batch_planner = engine_gl::BatchPlanner::new(capabilities)?;
let mut batch_scratch = engine_gl::BatchScratch::default();
let submission_planner = engine_gl::SubmissionPlanner::new();
let mut submission_scratch = engine_gl::SubmissionScratch::default();
let mut buffer_capacity = engine_gl::BufferCapacityState::new();
let mut texture_residency = engine_gl::TextureResidency::new();
let texture_policy = engine_gl::TextureResidencyPolicy::default();
let mut texture_scratch = engine_gl::TextureResidencyScratch::default();
let mut drawable_frame = 0u64;

if !platform_surface_available() {
    submission_planner.skip_surface_unavailable(&mut submission_scratch);
    texture_residency.skip_surface_unavailable(&mut texture_scratch);
    batch_scratch.clear();
    primitives.clear();
    return Ok(());
}

let fit = renderer.viewport().fit_to_physical_output(physical_output_size);
let Some(frame_target) = engine_gl::GlFrameTarget::drawable(
    fit,
    engine_gl::GlLogicalResolution::from_uvec2(renderer.viewport().size),
    engine_gl::FramebufferIntent::UseCurrentDrawable,
    engine_gl::ScissorOrigin::UpperLeft,
) else {
    submission_planner.skip_surface_unavailable(&mut submission_scratch);
    texture_residency.skip_surface_unavailable(&mut texture_scratch);
    batch_scratch.clear();
    primitives.clear();
    return Ok(());
};
let drawable_index = engine_gl::DrawableFrameIndex::new(drawable_frame);
drawable_frame += 1;
let context = engine_core::host::RendererOutputContext::from_projection_fit(fit);
engine_core::host::extract_render_primitives_into(&mut renderer, context, &mut primitives);
let draw_result = match batch_planner.build_frame_with_prewarm_into(
    primitives.drawn(),
    primitives.prewarm(),
    &mut batch_scratch,
) {
    Ok(batch_frame) => {
        let mut applied_actions = engine_gl::AppliedTextureActionPrefix::none();
        let mut applied_buffer_actions = engine_gl::AppliedBufferActionPrefix::none();
        let texture_result = match submission_planner.plan_frame_into(
            frame_target,
            Some(engine_gl::GlClearColor::from(renderer.clear_color())), // None while ClearMode::Never draws over the kept image
            batch_frame,
            &buffer_capacity,
            &mut submission_scratch,
        ) {
            Ok(submission_plan) => {
                let buffer_plan = submission_plan.buffer_upload_plan();
                let result = match texture_residency.plan_submission_drawable_batches_into(
                    drawable_index,
                    batch_frame.batches(),
                    submission_plan.drawable_batches(),
                    &texture_policy,
                    &mut texture_scratch,
                ) {
                    Ok(texture_plan) => match apply_gl_submission(
                        submission_plan,
                        texture_plan,
                        batch_frame,
                    ) {
                        Ok((buffer_prefix, texture_prefix)) => {
                            applied_buffer_actions = buffer_prefix;
                            applied_actions = texture_prefix;
                            Ok(())
                        }
                        Err(error) => Err(error),
                    },
                    Err(error) => Err(error),
                };
                buffer_capacity.commit_applied_buffer_actions(
                    buffer_plan.actions(),
                    applied_buffer_actions,
                );
                result
            }
            Err(error) => Err(error),
        };
        texture_residency.commit_applied_texture_actions(&texture_scratch, applied_actions);
        if texture_result.is_ok() {
            texture_residency.commit_planned_frame(&texture_scratch);
        }
        texture_residency.discard_unapplied_texture_actions(&mut texture_scratch);
        texture_scratch.clear();
        submission_scratch.clear();
        texture_result
    }
    Err(error) => Err(error),
};
batch_scratch.clear();
primitives.clear();
draw_result?;
```

That context and scratch are host-runner-only. The context lets the framework choose TTF output scale and physical snapping from the actual projected content scale while ordinary game code continues to use logical renderer coordinates and `TextInit::font_size_px` values. `GlFrameTarget` is a drawable descriptor, not a framebuffer handle: zero physical size or missing platform/current framebuffer uses the skip path, while an empty projected content rect on a valid surface still emits framebuffer intent, scissor disable, clear color, full-physical-target clear, and content viewport setup but no draws. The clear covers the full physical drawable before viewport/scissor restrict content drawing to the projected content rect, so letterbox pixels do not retain stale contents. Submission planning exposes drawable batches and draw ordinals so texture residency can be planned only for batches that survive target-projected scissor culling; the first dynamic-buffer baseline still uploads the full `BatchFrame` vertex/index byte span, so drawable-only geometry compaction remains deferred. Buffer upload actions are semantic grow/subdata actions with used/retained byte diagnostics and explicit applied-action commits; they are not upload budgets, chunking, ring buffers, fences, or map-buffer/orphaning policy. Texture residency identity excludes upload revision/version so palette variants, glyph atlases, and bitmap font pages can upload newer pixels in place while batch keys still split revision changes for ordering. The residency policy keeps textures resident under a `TextureResidentBudget` (default 64 MiB, counted per format, so an index texel is one byte; hosts build both budgets each frame from the game's `Renderer::texture_budget`, ADR 0042): when resident bytes exceed it, the least recently drawn textures not drawn this frame are deleted until the rest fit, and textures drawn this frame are never evicted (ADR 0030). Textures whose source the game freed (an unloaded image, a destroyed atlas's pages, their tiles) are deleted in the next frame without waiting for the budget: hosts move their ids from `engine_core::host::take_released_textures` into `TextureResidency::queue_released_textures`, which plans `DeleteResident` until the delete is applied (ADR 0043). Surface-unavailable skipped frames require no GL calls. Context loss/reset forgets pure buffer capacity mirrors and texture residents without delete actions when handles are invalid; valid-context prune/destroy delete actions are committed only for backend side effects the host actually applied. Each batch draws with one of the shared `ShaderVariant` programs, which hosts compile at startup, but for the untinted ones: repeat (`TextureWrap::Repeat` wraps with `fract` in the fragment shader, at `highp` where available; it does not imply sampler repeat or linear-repeat equivalence) and color effects (ColorTransform desaturate, invert, add). Draws without repeat sample the interpolated coordinate directly, because a coordinate computed at GLES `mediump` (fp16 on Mali and Adreno) misses texels in textures wider than about 2048 pixels; draws without color effects skip that math, and a batch that mixes the two uses the effects program. A batch with no tint at all (every vertex color exactly white, no color transform, no perspective vertices, and a layer color at the identity this frame) draws with the matching untinted program, which skips the tint math too and which a host compiles when a batch first asks for it; one tinted primitive takes the whole batch back to the general program, so tints never split batches (ADR 0086). Untinted programs come with and without the blend's source scale, and a batch drawn only through palettes of opaque and fully transparent colors has one that skips multiplying by alpha (ADR 0109). `TextureResidencyPolicy` also carries a per-frame `TextureUploadBudget` (default 8 MiB). A use by a batch the frame draws is always granted, spending the budget and counting what it goes over (`TextureUploadStats::over_budget_bytes`); only uses by prewarm batches, which come after the drawn ones (`BatchFrame::first_prewarm_batch`), are paced: the first upload of a frame is always granted, and those that don't fit are deferred: the plan emits no upload or sampler action for them, `TextureActionPlan::is_draw_deferred` tells the host to skip their upload-only draws, and they are planned again next frame (ADR 0020, ADR 0069). Each texture's upload goes before its first use in the frame, with the newest revision any use wants, and a texture a drawn batch uses uploads whole that frame, its prewarm texels too, so a frame never samples a texture and then writes into it (ADR 0071). After each render the host reports the submission and the ids of the textures its plan samples (`engine_core::host::record_gpu_submission`), failed renders too; where the context has fences (GL sync objects on GL 3.2, `GL_ARB_sync` and GLES 3.0, WebGL 2 `fenceSync`; GLES 2 has none) it fences each submission and reports the newest finished one (`record_gpu_completion`) from a poll before the game's frame. The web host, whose every WebGL call crosses into JavaScript, fences only the submission after a frame that placed texels into a page (`engine_core::host::texture_page_placements` grew) and otherwise every 16th, so a placement after a quiet spell sees completion up to 15 frames late (ADR 0088). WebGL, desktop GL, and libretro all consume these shared plans.

For libretro, `GlFrameTarget` physical size means the core drawable/current hardware framebuffer size for the current `retro_run`, not the frontend presentation window; hosts should not bake frontend letterbox bars into the submitted core output.

OpenGL-family hosts normalize platform queries before constructing the planner: wasm/WebGL1 uses `GlCapabilities::webgl1(limits)`, desktop compatibility GL uses `GlCapabilities::desktop_gl(DesktopGlProfile::Compatibility, limits)`, desktop core-profile GL 3.2+ (the native host on macOS) uses `DesktopGlProfile::Core` with the `Glsl150Core` dialect and an engine-owned VAO, and libretro maps the frontend-owned context into `GlCapabilities::libretro(mapped_context, limits)` ([ADR 0026](../adr/0026-gl-family-baseline-with-core-profile.md)).

Selected draw-state data:

```rust
pub enum BlendMode {
    None,
    Alpha,
    Add,
    Subtract,
    Multiply,
    AlphaSrcDst { src: BlendWeight, dst: BlendWeight },
}
impl BlendMode {
    pub const fn alpha_src_dst_u8(src: u8, dst: u8) -> Self;
    pub fn alpha_src_dst(src: f32, dst: f32) -> Result<Self>;
}
pub struct BlendWeight; // 0.0..=1.0, compared by value
impl BlendWeight {
    pub const ZERO: Self;
    pub const ONE: Self;
    pub fn new(weight: f32) -> Result<Self>;
    pub const fn from_u8(weight: u8) -> Self;
    pub const fn get(self) -> f32;
}

pub struct ColorTransform;
impl ColorTransform {
    pub const fn identity() -> Self;
    pub const fn flash(add: Color) -> Self;
    pub fn grayscale(amount: f32) -> Self;
    pub const fn inverted() -> Self;
    pub const fn add(self, add: Color) -> Self;
    pub fn desaturate(self, amount: f32) -> Self;
    pub const fn with_grayscale_weights(self, weights: GrayscaleWeights) -> Self;
    pub const fn with_invert(self) -> Self;
    pub const fn without_invert(self) -> Self;
}

pub struct ClipRect { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }
impl ClipRect { pub fn xywh(x: f32, y: f32, width: f32, height: f32) -> anyhow::Result<Self>; }

pub enum ItemClip { Local(ClipRect), Screen(ClipRect) }
pub enum LayerClip { Layer(ClipRect), Screen(ClipRect) }
```

Extracted image, palette-variant, glyph-atlas, and bitmap-font-page textures use
process-unique `u64` identities assigned by an internal checked allocator. The
IDs do not encode or expose private runtime-owner identity. A host may therefore
reuse one residency cache across renderer replacement without aliasing equal
local handle/page IDs. Upload revision/version remains separate so dynamic
textures update an existing resident object within the same runtime.

### Errors

```rust
#[derive(Debug, thiserror::Error)]
#[error("stale handle: {kind:?} #{id}")]
pub struct StaleHandle {
    pub kind: HandleKind,
    pub id:   u64,
}

/// Handle kinds that can become stale. Store-backed asset handles become stale
/// after explicit unload/destroy calls; retained runtime IDs become stale after
/// their matching destroy call. Playback stop on a finished or unknown handle is
/// a no-op, so it is not represented here.
#[derive(Debug, Copy, Clone)]
pub enum HandleKind {
    Image,
    Sound,
    Font,
    GenericAsset,
    BinaryAsset,
    SpriteSheet,
    SpriteRegion,
    IndexedImage,
    PaletteVariant,
    Layer,
    Item,
    AudioGroup,
}

#[derive(Debug, thiserror::Error)]
#[error("binary asset bytes already taken")]
pub struct BinaryAssetTaken;
```

**Note:** Some supporting data types (`LayerConfig`, `Transform2D`, `ClipRect`, text options, mesh fields, etc.) and full mutation/init field listings remain summarized here; use crate rustdoc/source for exact field sets when implementing against this prototype guide.

---

## Appendix A: Implementing M.U.G.E.N on this Framework

This appendix shows how M.U.G.E.N-specific concepts map onto the generic primitives. **Nothing here is part of the framework core** — it lives in a M.U.G.E.N helper crate on top.

**Determinism and pacing are helper-owned.** The framework deliberately does not impose a fixed-tick loop. M.U.G.E.N's gameplay is canonically 60 Hz, and compatibility with original characters/stages depends on that. The helper runs its own accumulator inside `frame(ctx)` and steps fight logic at fixed 60 Hz regardless of `ctx.dt`; the framework's job is just to deliver inputs and accept render/audio commands. If your project needs libretro netplay or replay determinism, that's the helper's responsibility, not the framework's.

### A.1 SFF asset loading

SFF is M.U.G.E.N's sprite container format. It is **not** a renderer or assets concern — the framework only knows about the raw bytes and the final indexed pixel buffer. The helper has two integration patterns; **a typed archive loader is preferred** for any production use because the archive is shared (every fighter's animations pull from one SFF), and `Assets::take_binary(binary)` is one-shot — calling it moves the bytes out, so subsequent callers (and copies) see `Err`.

**Pattern 1 — composite asset + helper resource construction (preferred).** Publish an `SffArchiveData` asset value type whose loader output is *parsed indexed-pixel data* — sprite directory + per-frame `(indices, width, height)` buffers, no engine handles. The `SffLoader` registers via `Game::loaders()`; gameplay calls `ctx.assets.load::<SffArchiveData>("chars/kfm/kfm.sff")` and gets a `Handle<SffArchiveData>` (typedef'd as `SffArchive` in the helper). Once the archive is ready, the helper builds drawable resources in the pre-fight phase by creating one `Atlas` per archive and calling `ctx.renderer.create_indexed_image_in(atlas, ...)` per sprite (and `palette_variant` for each team palette), so the archive's sprites batch and `destroy_atlas` frees them together. This mirrors the SND pattern in A.7 — the loader is a pure parser, the helper does the engine-resource construction.

**Pattern 2 — parse from `BinaryAsset` (one-off preload/tooling code).** Use only when the archive truly has a single consumer (a quick test fixture, a one-off dump tool). This path intentionally does helper parsing in caller code; keep it in a loading/pre-fight phase, not in timing-critical gameplay frames:

```rust
// At boot:
self.sff = ctx.assets.load_binary("chars/kfm/kfm.sff");

// During a loading/pre-fight phase, once the bytes have arrived.
// `take_binary()` is one-shot, so guard it with helper state or transition out
// of this state after the first successful parse.
if self.kfm_indexed.is_empty()
    && matches!(ctx.assets.binary_status(self.sff)?, ResourceStatus::Ready)
{
    let bytes = ctx.assets.take_binary(self.sff)?;                // the loaded bytes, no copy
    let parser = SffParser::new(std::io::Cursor::new(bytes))?;
    let frame  = parser.read_frame(/* group */ 5000, /* image */ 0)?;
    let img: IndexedImage = ctx.renderer.create_indexed_image(IndexedImageData::new(
        frame.width, frame.height, frame.indices,
    )?)?;
    self.kfm_indexed.insert((5000, 0), img);
}
```

The resulting `IndexedImage` is a store-backed handle; pair it with a palette to get a drawable `PaletteVariant`.

### A.2 P1 / P2 palette variants

Same character indices, different team colors, on screen at the same time:

```rust
let p1 = renderer.palette_variant(img, p1_palette, MaskPolicy::Index0Transparent)?;
let p2 = renderer.palette_variant(img, p2_palette, MaskPolicy::Index0Transparent)?;

let p1_item = renderer.create_sprite(
    SpriteSource::PaletteVariant(p1),
    SpriteInit::new(world_layer)
        .z(0)
        .position(vec2(200.0, 300.0)),
)?;
let p2_item = renderer.create_sprite(
    SpriteSource::PaletteVariant(p2),
    SpriteInit::new(world_layer)
        .z(0)
        .position(vec2(600.0, 300.0)),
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

Both are clipping rects authored by M.U.G.E.N in screen or stage coordinates; the helper maps them to screen-space or target-layer typed clips before submission:

```rust
renderer.set_layer_clip(
    stage_layer,
    LayerClip::screen_xywh(stage.window.x, stage.window.y, stage.window.w, stage.window.h)?,
)?;
```

### A.5 Fighting-game HUD (life bars, power bars)

Crop-from-edge for bar fill via per-item clip:

```rust
// Life bar — crop from the right (65% remaining)
let visible_w = full_width as f32 * 0.65;
renderer.update_sprite(
    life_bar,
    SpriteMutation::new().clip(ItemClip::local_xywh(0.0, 0.0, visible_w, full_height as f32)?),
)?;
```

For HUD elements that need to scale a visible region (M.U.G.E.N's `.window` plus stretch behavior), use a mesh whose UVs cover only the visible portion of the source.

### A.6 M.U.G.E.N blend syntax (`AS128D128`, `A1`, `S`, …)

Maps directly onto the generic blend primitives:

| M.U.G.E.N        | Framework                                    |
|------------------|----------------------------------------------|
| `(none)`         | `BlendMode::None`                            |
| `A`              | `BlendMode::Add`                             |
| `A1`             | `BlendMode::alpha_src_dst(1.0, 0.5)`         |
| `AS<src>D<dst>`  | `BlendMode::alpha_src_dst(src / 256.0, dst / 256.0)`, capped at `1.0`: the weights count out of 256, which stays exact as floats |
| `S`              | `BlendMode::Subtract`                        |

### A.7 Audio (.snd archives, character voice channels)

`.snd` is M.U.G.E.N's sound container. **Each entry is a WAV file** — the container does not normalize to raw PCM, but the format inside is always WAV by the M.U.G.E.N spec. Stage BGM is OGG or MP3, lives outside `.snd`, and is referenced by path in the stage `.def`; both can go through `assets.load_audio`, with long compressed BGM using the streamed `Sound` path when supported.

#### Audio readiness is mandatory for M.U.G.E.N

The framework's *play-on-loading* convenience (a `play()` call on a still-loading `Sound` queues a voice that starts when the backend installs the payload) is appropriate for casual SFX where a missed first frame doesn't matter. **It is not appropriate for fighting-game gameplay.** A punch SFX that starts late because its PCM was not ready on the intended frame is a correctness bug, not a cosmetic glitch — original M.U.G.E.N expects every entry in `.snd` to be available the moment fight logic runs.

The helper therefore enforces a strict readiness rule:

1. **Decode at load time.** Audio decoding happens during `Loader::load` (on the host runner's worker/load pump, never inside `play()`). The archive that lands in the loaded handle carries fully-decoded `SoundPayload::Pcm` entries.
2. **Preload the bank.** The character-load step submits the `.snd` archive load (and any auxiliary sounds) before the fight screen is allowed to start.
3. **Build the bank into `Sound` handles.** Once the archive is ready, the helper iterates its entries and calls `ctx.audio.create_sound(payload)` per entry to produce real `Sound` handles, building a `MugenSoundId -> Sound` bank in helper state.
4. **Gate fight start on per-`Sound` readiness.** The preferred `.snd` path emits `SoundPayload::Pcm`, so `ctx.audio.create_sound(SoundPayload::Pcm(...))` returns `Ready` immediately on every backend. The helper still polls every `Sound` as a defensive invariant and to keep the same gate shape if a future helper deliberately emits an asynchronously installed payload. If a load or install fails, the helper surfaces the error (loading screen → error dialog) — it does not enter the fight with a broken bank.

Inside the running fight, gameplay code does *not* check readiness — by construction, every `Sound` in the bank is already `Ready`. `audio.play(punch, params)?` is the only playback call; any error at that point is handle misuse such as a stale sound or stale group.

#### Integration pattern (preferred): composite asset + helper resource construction

The loader contract (`fn extensions(&self) -> &'static [&'static str]` plus `fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> anyhow::Result<Self::Output>`) gives a loader no access to `Renderer` or `Audio` — it can't directly produce engine resources like `Sound` handles. The clean pattern is **composite asset plus helper-owned resource construction**: the loader produces parsed/decoded *data*; the helper turns that data into `Sound` handles in the pre-fight phase using `ctx.audio.create_sound(...)`.

```rust
// Helper-published value type — plain data marked Asset:
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct MugenSoundId { pub group: u16, pub number: u16 }

pub struct SndArchiveData {
    pub entries: HashMap<MugenSoundId, SoundPayload>, // helper-owned key -> decoded payload
}
impl Asset for SndArchiveData {}

// Ergonomic alias for the handle game code holds:
pub type SndArchive = Handle<SndArchiveData>;

// Helper-published loader. Runs on the host runner's worker/load pump:
impl Loader for SndLoader {
    type Output = SndArchiveData;
    fn extensions(&self) -> &'static [&'static str] { &["snd"] }
    fn load(&self, stream: StreamPayload, _deps: &LoadDeps)
        -> anyhow::Result<SndArchiveData>
    {
        let parser = SndParser::new(stream)?;
        let mut entries = HashMap::new();
        for entry in parser.entries() {
            let wav  = parser.read_entry(entry)?;             // raw WAV bytes
            let pcm  = decode_wav(&wav)?;                     // CPU-side decode
            entries.insert(
                MugenSoundId { group: entry.group, number: entry.sound },
                SoundPayload::Pcm(pcm),
            );
        }
        Ok(SndArchiveData { entries })
    }
}
```

The fight helper then walks the archive once on the game thread to build the bank:

```rust
// Pre-fight load step:
self.snd_archive = ctx.assets.load::<SndArchiveData>("chars/kfm/kfm.snd");
self.bank        = None;

// Build once: create Sound handles from the archive's payloads.
if self.bank.is_none() {
    let Some(entries) = ({
        match ctx.assets.readiness(self.snd_archive)? {
            AssetReadiness::Loading => None,
            AssetReadiness::Failed(err) => anyhow::bail!("failed to load SND archive: {err}"),
            AssetReadiness::Ready(archive) => Some(archive.entries.clone()),
        }
    }) else {
        return Ok(());                                    // stay on loading screen
    };
    let mut bank = HashMap::new();
    for (id, payload) in entries {
        bank.insert(id, ctx.audio.create_sound(payload)?);
    }
    self.bank = Some(bank);
}

// Final gate: every Sound must report Ready.
// For the preferred `.snd` path this is true immediately because the loader
// emits SoundPayload::Pcm, which every backend installs synchronously.
for sound in self.bank.as_ref().unwrap().values() {
    if ctx.audio.sound_status(*sound)? != ResourceStatus::Ready {
        return Ok(());                                      // stay on loading screen
    }
}

// Fight start: every Sound in the bank is Ready.
```

This pattern keeps `Loader` as a pure parser, avoids adding `Audio` access (or child-asset creation APIs) to `LoadDeps`, and makes the readiness rule explicit at exactly one point in helper code.

#### Fallback: parse from `BinaryAsset`

The composite-asset pattern above is the right path for production. For one-off helper code (test fixtures, dump tools) where registering a full `Loader` is overkill, you can skip the loader registry and parse from a `BinaryAsset` directly. This path intentionally opts out of the framework-managed non-blocking loader contract, so keep parsing in a loading/pre-fight phase rather than timing-critical gameplay frames. Note that `Assets::take_binary(binary)` is one-shot, so this path is unsuitable for archives shared across multiple consumers:

```rust
// At boot:
self.snd = ctx.assets.load_binary("chars/kfm/kfm.snd");

// During a loading/pre-fight phase, once the bytes have arrived.
// `take_binary()` is one-shot, so parse only while the helper bank is still empty
// or transition out of this state after the first successful parse.
if self.bank.is_empty() && matches!(ctx.assets.binary_status(self.snd)?, ResourceStatus::Ready) {
    let bytes = ctx.assets.take_binary(self.snd)?;                       // the loaded bytes, no copy
    let parser = SndParser::new(std::io::Cursor::new(bytes))?;
    for entry in parser.entries() {
        let wav_bytes  = parser.read_entry(entry)?;                      // a complete WAV file
        let pcm        = decode_wav(&wav_bytes)?;                        // helper-bundled (e.g. `hound`)
        let sound: Sound = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;
        self.bank.insert(
            MugenSoundId { group: entry.group, number: entry.sound },
            sound,
        );
    }
}

// One AudioGroup per character keeps voice channels manageable
if self.p1_voice.is_none() {
    self.p1_voice = Some(ctx.audio.create_group()?);
}
```

A simpler shape works when each `.snd` entry has been pre-extracted to disk: just call `ctx.assets.load_audio(path)` per entry and let the registered audio loader do the work.

**Decode and install failures surface according to the path.** In the preferred composite archive path, `SndLoader::load` errors are reported on the failed `SndArchive` handle; later `ctx.audio.create_sound(payload)?` construction errors propagate at that helper call site. In the pre-extracted per-entry path, `ctx.assets.load_audio(path)` errors surface on each failed `Sound` handle, so `play()` on a failed sound is a silent no-op and `Audio::sound_error(sound)` exposes the cause. In the manual `Assets::take_binary(binary)` fallback, helper calls such as `decode_wav(&wav_bytes)?` propagate directly as `anyhow::Error` at that call site because no loader-owned handle is wrapping that decode.

**`AudioGroupId` is an ownership bucket, not the full M.U.G.E.N channel model.** The framework's group is good for "stop every active sound that belongs to player 1" (KO, character switch) — that's the batch-stop use case. M.U.G.E.N's full channel semantics — `PlaySnd` channel routing, automatic replacement of an older instance on the same channel, persistent channel assignments per character, owner-channel arithmetic, sound-bank lookup by `MugenSoundId` — stay in the helper. The helper owns the channel table and decides which `Sound` to play, which `PlaybackHandle` to `stop` for replacement, and which `AudioGroupId` to attach for batch-stop.

```rust
// PlaySnd 5000,0 with channel = p1's voice
if let (Some(&punch), Some(group)) = (
    self.bank.get(&MugenSoundId { group: 5000, number: 0 }),
    self.p1_voice,
) {
    let handle = ctx.audio.play(punch, PlayParams::default().group(group))?;
    self.channel_table[ChannelId::P1Voice].active = Some(handle);
}

// Character KO'd — silence their channel (batch stop via group)
if let Some(group) = self.p1_voice {
    ctx.audio.stop_group(group)?;
}
```

`bank.get` returns a `&Sound`; `play` takes `Sound` by value because handles are cheap, copyable store keys. Inside the running fight there is no per-call readiness check — the *bank-level* gate at fight start (see *Audio readiness is mandatory for M.U.G.E.N* above) guarantees every `Sound` is already `Ready`. Framework-level play-on-loading still works as a safety net for not-yet-ready sounds (they queue and start late), and failed sounds become silent no-ops, but production fight logic must not depend on either behavior.

### A.8 Bitmap font loading

M.U.G.E.N FNT files are helper-owned font formats, not framework font defaults. A helper registers an FNT loader through `Game::loaders()`, parses the binary FNT header and embedded page data into pure asset data, and builds the result once into generic `BitmapFontData` before calling `renderer.create_bitmap_font(...)`.

For legacy FNT v1, the helper reads `[Def]` metrics, `[Map]` glyph records, and the embedded PCX page. Preserve-palette fonts should produce `BitmapFontData` with `BitmapFontColorMode::preserve_palette(MaskPolicy::Index0Transparent)`, then draw through the normal retained `Text` API. `TextInit::color(Color::WHITE)` preserves the authored PCX palette; non-white colors intentionally multiply the retained text quads.

```rust
fn loaders() -> Vec<BoxedLoader> {
    vec![BoxedLoader::new(MugenFntV1Loader)]
}

// At boot:
self.fnt = ctx.assets.load::<MugenFntV1Data>("font/f-6x9f.fnt");

// During loading, once only:
if self.font.is_none() {
    let Some(bitmap) = ({
        match ctx.assets.readiness(self.fnt)? {
            AssetReadiness::Loading => None,
            AssetReadiness::Failed(err) => anyhow::bail!("failed to load FNT: {err}"),
            AssetReadiness::Ready(data) => Some(mugen_helper::build_fnt_v1_bitmap_font_data(&data)?),
        }
    }) else {
        return Ok(());
    };
    let native_height_px = bitmap.native_glyph_height_px();
    let font = ctx.renderer.create_bitmap_font(bitmap)?;
    self.font = Some(font);

    ctx.renderer.create_text(
        TextInit::new(font, hud_layer)
            .text("ROUND 1")
            .font_size_px(native_height_px) // 1:1 bitmap scale
            .color(Color::WHITE),
    )?;
}
```

SFF-backed FNT v2, complete PCX feature coverage, BMFont/AngelCode parsing, and framework default bitmap-font loaders are separate helper/default-loader plans. They should still land on the same generic `BitmapFontData` boundary.

### A.9 Z-order conventions for a fight scene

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

> **You don't need this section for the implemented native desktop, Android, wasm or libretro hosts.**
> This appendix is for custom ports to another platform (a console SDK, embedded
> device, or experimental window system).

A custom host runner reads `Game::config()` and `Game::loaders()`, builds the runtime, constructs `GameAdapter<G>`, and drives it through the internal `HostAdapter` trait once per platform tick. Host-runner seams are documented through `engine_core::host`; the `engine::prelude` import surface is for game code. The startup ceremony is one-time:

The exact runtime-composition API is:

```rust
pub struct RuntimeBuilder { /* private owner and one-shot slot state */ }

pub enum RuntimePart {
    Assets,
    Renderer,
    Audio,
}

pub struct RuntimePartAlreadyTaken {
    pub part: RuntimePart,
}

impl RuntimeBuilder {
    pub fn new() -> engine_core::Result<Self>;
    pub fn take_assets(&mut self) -> engine_core::Result<Assets>;
    pub fn take_renderer(
        &mut self,
        config: RendererConfig,
    ) -> engine_core::Result<Renderer>;
    pub fn take_audio(&mut self, config: AudioConfig) -> engine_core::Result<Audio>;
    pub fn take_audio_with_backend(
        &mut self,
        config: AudioConfig,
        backend: Box<dyn AudioBackend>,
    ) -> engine_core::Result<Audio>;
}
```

Each `take_*` slot succeeds at most once. A duplicate take returns an error with
a downcastable `RuntimePartAlreadyTaken` source naming the consumed
`RuntimePart`. A failed facade construction does not consume its slot. After all
three slots succeed, the builder releases its owner reference; facade lifetimes
then determine deterministic shared-store teardown.

The following is a **host integration sketch**, not a complete launcher. Names
starting with `platform_`, `MyPlatformBackend`, and `start_load_pump` are host-owned
placeholders. The framework calls and their order are exercised by
`crates/engine-core/src/host/tests.rs`. Native and wasm runtime modules are the
complete reference implementations; copy their checked driver execution when
implementing GL rather than inventing a renderer-owned GPU rebuild method.

```rust
pub fn run<G: Game>() -> anyhow::Result<()> {
    let cfg = G::config();
    let input_config = cfg.input.validate()?;
    let backend_caps = platform_renderer_caps()?;
    let mut runtime = engine_core::host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    for loader in G::loaders() {
        assets.register_boxed(loader)?;
    }
    let mut renderer = runtime.take_renderer(RendererConfig {
        viewport: ViewportConfig {
            size: cfg.internal_resolution,
            projection: cfg.projection,
        },
        backend_caps,
        ..RendererConfig::default()
    })?;
    let mut audio = runtime.take_audio_with_backend(
        cfg.audio, Box::new(MyPlatformBackend::new(cfg.audio)?),
    )?;
    let LoadChannels { requests, completions } = assets.load_channels()
        .ok_or_else(|| anyhow::anyhow!("load channels already taken"))?;
    let deps = assets.dependency_requester();
    let mut host_input = engine_core::host::input::HostInput::new(&input_config);
    let mut input = SampledInputs::empty_for_host_config(&input_config);
    let mut input_bindings = InputBindings::for_host_config(&input_config);
    let mut input_resolver = InputResolver::new(&input_config);
    // Saved data loads before the game is constructed (ADR 0021).
    let backend = G::storage().unwrap_or_else(platform_default_storage);
    let (mut storage_driver, mut storage) =
        engine_core::host::StorageDriver::start(cfg.storage_id, backend)?;
    while !storage_driver.poll_load(&mut storage) {
        platform_wait_briefly();
    }
    // Workers from Game::workers (ADR 0022); one OS thread each here.
    let mut workers = engine_core::host::thread_workers::<G>()?;
    let mut host_effects = Vec::new();
    let mut adapter = GameAdapter::<G>::new(&mut FrameContext {
        frame: 0, dt: std::time::Duration::ZERO, time: platform_frame_time(),
        focused: true, input: &input,
        input_bindings: &mut input_bindings, render_stats: RenderStats::default(), assets: &mut assets,
        renderer: &mut renderer, audio: &mut audio, storage: &mut storage,
        workers: &mut workers, host_effects: &mut host_effects,
    })?;
    // Game construction may enqueue requests. Start workers only after it
    // succeeds; partial pump startup must cancel/join without consuming work.
    let load_pump = start_load_pump(requests, completions, deps)?;
    let mut frame = 0u64;
    let mut render_stats = RenderStats::default();
    let result = (|| -> anyhow::Result<()> {
        loop {
            // Constructor effects are unsupported; use GameConfig for startup.
            host_effects.clear();
            // Platform callbacks fed host_input.key(..)/controller(..) since
            // the previous frame.
            host_input.sample_into(
                platform_now(), platform_pointer(), &input_bindings, &mut input,
            );
            input_resolver.resolve(&mut input);
            // Capped at engine_core::host::MAX_FRAME_DT; zero after a hidden gap.
            let dt = platform_frame_delta();

            // A synchronous host advances queued I/O here; a worker/async host
            // has its own pump. Never recursively wait for child dependencies.
            platform_advance_load_pump(&load_pump)?;
            assets.prepare()?;
            assets.prepare_renderer(&mut renderer)?;
            assets.prepare_audio(&mut audio)?;
            renderer.prepare()?;
            audio.prepare()?;

            if platform_graphics_reset_pending() {
                // Host owns GPU handles: forget lost-context objects, or delete
                // live-context objects, then recreate host buffers/programs.
                platform_reset_gpu_objects()?;
                engine_core::host::refresh_renderer_backend_caps_for_reset(
                    &mut renderer, platform_renderer_caps()?,
                )?;
                adapter.on_graphics_reset(&mut FrameContext {
                    frame, dt, time: platform_frame_time(), focused: platform_focused(),
                input: &input, input_bindings: &mut input_bindings,
                    render_stats, assets: &mut assets,
                    renderer: &mut renderer, audio: &mut audio,
                    storage: &mut storage, workers: &mut workers,
                    host_effects: &mut host_effects,
                })?;
            }
            // Replies arrive between frames, never during one.
            workers.pump();
            adapter.frame(&mut FrameContext {
                frame, dt, time: platform_frame_time(), focused: platform_focused(),
                input: &input, input_bindings: &mut input_bindings,
                render_stats, assets: &mut assets,
                renderer: &mut renderer, audio: &mut audio,
                storage: &mut storage, workers: &mut workers,
                host_effects: &mut host_effects,
            })?;
            storage_driver.pump(&mut storage, dt);
            platform_pump_audio(&mut audio, dt)?;
            render_stats = platform_draw_and_present(&mut renderer)?;
            // Drain callback-emitted effects too, with bounded reset handling.
            if platform_apply_host_effects(&mut host_effects)? {
                break Ok(()); // quit
            }
            frame += 1;
        }
    })();
    // Let workers finish their current message, then write saved data.
    if !workers.shutdown(std::time::Duration::from_secs(5)) {
        eprintln!("a worker was still busy at exit");
    }
    // Write pending saved data before exit, with a bounded wait.
    if !engine_core::host::finish_storage_blocking(
        &mut storage_driver, &mut storage, std::time::Duration::from_secs(5),
    ) {
        eprintln!("saved data may be incomplete: {:?}", storage.status());
    }
    // Close dependency reservations before joining a worker that could be
    // waiting for an owner-thread response. Preserve this order on errors too.
    drop(assets);
    drop(load_pump);
    result
}
```

`platform_draw_and_present` owns extraction scratch, GL batching, submission,
residency, and the active framebuffer. See `engine_core::host` and `engine_gl`,
and the native/wasm GL adapters. On a skipped surface it clears scratch without
advancing residency history. On a failed GPU operation it commits only confirmed
buffer/texture action prefixes before propagating the error; never discard a
successful prefix merely because a later action failed. Reset and shutdown must
release driver objects while their context is valid, and close audio/listener
resources when the frame loop terminates.


The worker/load pump pulls from `requests`, fetches bytes through the platform's I/O, runs `decode_load_request_with_deps` to invoke the built-in decoder or request-carried custom loader, and pushes typed completions back through `completions`. Threaded targets use a worker pool; wasm-like async targets use an async task/event-loop pump; non-async single-threaded targets such as libretro use a synchronous loop drained between ticks.

Custom host runners that want to ship with the framework itself implement the platform glue as a separate crate (mirroring `engine::native`) and are surfaced through their own entry macro.

---

**This is a draft.** Feedback from the team on naming, ownership, and missing pieces is welcome before finalizing the module structure.
