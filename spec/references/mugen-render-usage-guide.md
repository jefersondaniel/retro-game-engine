# 2D Runtime & Render Framework — Practical Usage Guide (Draft for Team Review)

**This is a generic, reusable 2D game engine.**
The framework's core is game-agnostic. Game-specific concerns (asset formats, coordinate systems, parallax DSLs, HUD layout) belong in a helper layer on top.

> **Motivation.** This framework was originally designed to host M.U.G.E.N-style fighting games. M.U.G.E.N-specific patterns (SFF assets, P1/P2 palette variants, parallax DSL, fighting-game HUDs) live in **Appendix A**, mapped onto the generic primitives in Sections 1–6.

**Purpose:** A **portable game framework** so you can write your game logic **once** and compile to multiple platforms: **Libretro (RetroArch), Mobile (Android/iOS), Web (WebAssembly), and Standalone desktop**.

**HostAdapter is the default and primary way to use this library.**

If your goal is to support **Libretro + Mobile + Web** (the main targets of this project), you implement `HostAdapter`. This is not optional — it is the contract that makes cross-platform compatibility automatic.

The `HostAdapter` (`tick()` + `sync()`) is what enables:
- Deterministic fixed-tick simulation (required for libretro netplay and replay)
- Clean save state support
- Graphics context reset handling (critical for mobile and web)
- Host-owned input, audio, and file loading
- The **same game code** running everywhere without platform-specific branches

If you don't want `HostAdapter`, this library is not for you. There are many other lightweight renderers for single-platform games. This framework exists specifically to solve the **write once, run on Libretro + Mobile + Web** problem.

**Vocabulary used throughout this doc:**
- **framework** — this library.
- **HostAdapter** (or *HostAdapter impl*) — the user's game-side runtime that implements the `HostAdapter` trait.
- **host runner** — the platform-side loop (libretro shim, standalone window, web bootstrap, etc.) that drives `tick`/`sync` and owns the GL context, audio device, and filesystem.

**Key Decisions Already Locked:**
- `anyhow::Error` for all fallible APIs; `thiserror` for concrete error types (downcastable from `anyhow::Error`)
- `HostAdapter` (`tick` + `sync`) as the **default and primary contract**
- No high-level `Game` trait (game logic lives in `HostAdapter` implementation)
- Retained-mode renderer (ID-based, explicit `sync`) — cache-friendly, safe across graphics reset, cheap per-frame updates
- First-class explicit `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`
- CPU-only indexed → RGBA conversion (no shader)
- **Single-threaded framework** (host runner services may be async; the HostAdapter sees only synchronous `tick`/`sync`)
- No hard dependency on macroquad/miniquad
- `TaskRequest` deferred (only file loading via `LoadRequest` / `CompletedLoad` in v1)
- Streamed BGM deferred (parallel to `TaskRequest`); v1 plays sounds fully decoded into memory
- Content loading uses **seekable streams**: `CompletedLoad` carries a `Box<dyn ReadSeek + 'static>` so archive helpers (SFF/SND) can extract individual entries without buffering the whole file. The `Send` bound is gated by the `multi_thread_loaders` cargo feature (default-on for native; off for wasm/web)
- Unified sprite item API: `SpriteSource` accepts `ImageId`, `AtlasRegionId`, or `PaletteVariantId`; indexed/palette behavior stays at the resource level, not as a separate item kind
- Typed per-item mutations (`update_sprite`, `update_mesh`, `update_text`) — no generic `update_item`
- Per-item `z: i32` for stable, deterministic draw order **within a layer** (ties break by insertion order). Full sort key is `(layer.priority, item.z, insertion_order)`.
- **Cascading + idempotent** resource destruction; non-idempotent operations on stale IDs return `Err(StaleHandle)` (never panic)
- Framework-level audio resources (`SoundId`, `PlaybackHandle`, `AudioGroupId`) with **built-in decoders** for `Pcm16`, `Wav`, `OggVorbis`, and `Mp3`. Decoder backends are a **platform-internal implementation detail** — native targets bundle pure-Rust decoders; wasm/web bridges to the browser's `AudioContext.decodeAudioData` (no MP3 decoder shipped in the wasm binary)
- **Sound readiness is reported via `TickInput`:** decode completion arrives as `sound_ready: Vec<SoundId>` (and `sound_failed: Vec<SoundDecodeFailure>` for decode errors). HostAdapters MUST NOT emit `AudioEvent::Play` for a `SoundId` until they have observed it in `sound_ready`. The framework does **not** queue `Play` events targeting not-yet-ready sounds — it drops them, because that would mask game sequencing bugs
- **Singleton output `Viewport`** configured on `Renderer` at construction; not a runtime resource
- `Audio` is configured with `AudioConfig { sample_rate, tick_rate_hz, channels }` at construction; an internal fixed-point accumulator handles fractional samples per tick deterministically
- HostAdapter owns the `PlaybackHandle` counter via a framework-provided `PlaybackHandleAllocator`, embedded in HostAdapter state so it serializes with save-states and stays consistent across netplay peers
- **Resource-creation timing invariant:** resources are created in `sync()`; an ID returned from frame N's `sync` is referenceable starting in frame N+1's `tick` (see §1 *Resource Creation Timing*)
- **`sync()` is repeat-safe reconciliation, not pure idempotence:** it reconciles framework registries with gameplay state via the HostAdapter **presentation cache**. Repeated calls without an intervening `tick`/load/reset converge to the same retained set — same insertion order, no duplicates. `sync()` may mutate the presentation cache and framework registries; it MUST NOT mutate gameplay state
- **HostAdapter state has two buckets:** *gameplay state* (deterministic, serialized, mutated by `tick`) and *presentation cache* (transient, never serialized, holds cached framework IDs and readiness flags, mutated by `sync` and by `tick`'s consumption of `sound_ready`)
- **Framework resource IDs are transient presentation handles** — `ImageId`, `IndexedImageId`, `PaletteVariantId`, `AtlasId`, `LayerId`, `ItemId`, `FontId`, `SoundId`, `AudioGroupId` live in the presentation cache and MUST NOT be serialized. Gameplay state holds logical references (asset keys, character/state IDs, RNG, timers, animation state) and `sync()` rebuilds the framework IDs after restore
- **Save-state restore boundary:** `deserialize_state(&mut self, bytes, &mut Renderer, &mut Audio)` clears framework transient state (active playback, decoder jobs, accumulator, transient renderer items) as part of restore; pending host-side loads are canceled by the host runner before the call

---

## 1. Core Architecture: HostAdapter

### Primary Contract

```rust
pub trait HostAdapter {
    fn tick(&mut self, input: TickInput) -> anyhow::Result<TickOutput>;
    fn sync(&mut self, renderer: &mut Renderer, audio: &mut Audio) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self) -> anyhow::Result<()>;
    fn on_graphics_destroy(&mut self);
}
```

Each frame the host runner runs:

```rust
let output = host_adapter.tick(tick_input)?;
// ... apply output (load_requests, audio_events, host_effects) ...
host_adapter.sync(&mut renderer, &mut audio)?;
renderer.render()?;
```

- `tick`: advance the simulation by one fixed step. Deterministic; no access to mutable resource state. Mutates gameplay state only.
- `sync`: reconciles retained renderer/audio registries with the HostAdapter's gameplay state — creating, updating, and destroying framework resources to match. **Repeat-safe reconciliation**, not pure idempotence — see below.
- `renderer.render()`: host runner submits the already-synced renderer (draw call).

**`sync()` is repeat-safe reconciliation.** It reconciles framework renderer/audio registries with the HostAdapter's gameplay state, using the **presentation cache** (see *HostAdapter State* below) to track which framework resources already exist. `sync()` may create resources (when the cache shows a logical thing has no framework handle yet), update resources (when the cache already has a handle), and destroy resources (when gameplay state no longer needs them). The first call after a fresh start or restore allocates handles; later calls update or no-op. Internal state therefore *does* change between calls — `sync()` is **not** idempotent in the strict mathematical sense. What is guaranteed is convergence:

- Repeated `sync()` calls **without an intervening `tick()`, completed load, or reset event** must produce the same observable presentation: same retained items in the same insertion order, no duplicate sounds, no z-order drift.
- `sync()` MUST NOT mutate gameplay state. It may mutate the presentation cache and framework registries; it must read gameplay state as input only. This is what makes `sync()` safe to re-run after a graphics reset and after save-state restore — neither path is allowed to alter the deterministic simulation.

This contract is what lets graphics reset, save-state restore, and deterministic netplay share one code path: `sync()` is always safe to re-run, because the presentation cache absorbs the "have I built this yet?" question and the gameplay state is the single source of truth.

**Why does `sync` get both `Renderer` and `Audio`?** Both are framework-owned resource registries with the same retained-mode lifecycle: create on demand, mutate per frame, rebuild after a reset. Threading them through `sync` keeps resource creation in one place and out of `tick` (which must stay deterministic and free of host-side I/O).

**Why `tick()` + `sync()` separation? (The Cross-Platform Magic)**

This separation is what makes your game **automatically portable** to Libretro, Mobile, and Web:

- **Determinism** (`tick()`): Game logic runs at a fixed rate with no platform-specific timing. **Required** for libretro netplay, replays, and consistent behavior across phones, browsers, and desktops.
- **Graphics Reset Safety** (`sync()`): Mobile and Web frequently lose the graphics context. `sync()` lets you re-upload all retained renderer state without touching your game logic.
- **Host-owned services**: Input sampling, audio output, and file loading are provided by the host runner. Your game code never calls platform APIs directly — no `#ifdef` for Android vs Web vs Libretro.
- **Save states & replays**: The `HostAdapter` boundary makes save states and deterministic replays clean and automatic.

### TickInput / TickOutput

```rust
pub struct TickInput {
    pub frame:           u64,
    pub sampled_inputs:  SampledInputs,
    pub completed_loads: Vec<CompletedLoad>,
    pub sound_ready:     Vec<SoundId>,            // sounds whose decode finished and are now playable
    pub sound_failed:    Vec<SoundDecodeFailure>, // sounds the framework could not decode
}

pub struct SoundDecodeFailure {
    pub sound: SoundId,
    pub error: anyhow::Error,
}

pub struct TickOutput {
    pub load_requests: Vec<LoadRequest>,
    pub audio_events:  Vec<AudioEvent>,
    pub host_effects:  Vec<HostEffect>,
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

The host runner owns the outer loop, input sampling, filesystem, audio output, and graphics context. The HostAdapter owns deterministic game progression and emits effects/requests.

`sound_ready` / `sound_failed` are the readiness signal for sounds created in earlier `sync()` calls. See *Audio Contract* below — HostAdapters MUST NOT emit `AudioEvent::Play` for a `SoundId` until they have observed it in `sound_ready`.

### HostAdapter State: Gameplay vs. Presentation Cache

The HostAdapter holds **two distinct kinds of state**. The split is structural and load-bearing — most of the framework's invariants are easier to state and harder to violate when expressed in these terms.

- **Gameplay state** — the deterministic simulation: current screen/state, character positions, RNG, timers, animation cursors, asset keys, sound-bank lookup tables. Mutated *only* by `tick()`. Serialized whole into save-states. Identical across netplay peers given the same inputs. Never holds framework resource IDs.
- **Presentation cache** — transient bookkeeping that maps gameplay state onto the live framework: cached `ImageId`/`SoundId`/`ItemId` handles (typically `Option<ItemId>` fields next to the gameplay object that owns them), decode-readiness flags built from `TickInput.sound_ready`, "have I created the title-background sprite yet?" markers, etc. Mutated by `sync()` (which creates/updates/destroys handles) and by `tick()` (which records readiness/failure signals from `TickInput`). **Never serialized.** Wiped and rebuilt from gameplay state on save-state restore; survives a graphics reset (CPU mirrors are intact, so handles stay valid).

Why the split matters:

- **`tick()` determinism** — `tick()` mutates gameplay state only; it never touches framework registries directly. This is what makes the simulation reproducible across runs and netplay peers.
- **`sync()` safety** — `sync()` mutates presentation cache and framework registries only; it MUST NOT mutate gameplay state. This is what makes `sync()` safe to re-run after a graphics reset or a save-state restore.
- **Save-state cleanliness** — only gameplay state serializes. Framework IDs (`ImageId`, `SoundId`, `AudioGroupId`, …) live in the presentation cache and never reach the save buffer (see *Save-State Boundary*).
- **Graphics reset** — the renderer rebuilds GPU objects from CPU mirrors; the presentation cache stays valid and `sync()` reasserts whatever the cache requires.

A typical layout:

```rust
struct MyGame {
    // ---- Gameplay state (serialized) ----
    current_screen:       ScreenState,
    rng:                  Pcg32,
    entities:             Vec<Entity>,          // logical: id, position, asset key, anim cursor
    handles:              PlaybackHandleAllocator,

    // ---- Presentation cache (NOT serialized) ----
    world_layer:          Option<LayerId>,                // built on first sync()
    title_bg_item:        Option<ItemId>,                 // singleton presentation handle
    entity_sprites:       HashMap<EntityId, ItemId>,      // per-entity sprites
    sound_bank:           HashMap<SoundKey, SoundEntry>,  // SoundEntry { id, ready }
    sound_ready_pending:  HashSet<SoundId>,
}
```

#### The reconcile loop

A `sync()` body is a reconciliation against gameplay state. The cache answers "have I built this yet?" and `update_*` does the cheap per-frame work. Concretely:

```rust
fn sync(&mut self, renderer: &mut Renderer, audio: &mut Audio) -> anyhow::Result<()> {
    // First-appearance / post-reset: build singletons the cache hasn't yet seen.
    let world_layer = match self.world_layer {
        Some(layer) => layer,
        None => {
            let layer = renderer.create_layer(LayerConfig { priority: 0 })?;
            self.world_layer = Some(layer);
            layer
        }
    };

    // Pass 1 — create-or-update for every gameplay entity.
    for entity in &self.entities {
        match self.entity_sprites.get(&entity.id).copied() {
            Some(item) => {
                // Already cached: cheap per-frame update.
                let mut m = SpriteMutation::new(item);
                m.set_position(entity.x, entity.y);
                renderer.update_sprite(item, m)?;
            }
            None => {
                // Not yet built: create once, store the handle in the cache.
                let source = self.sprite_source_for(entity.sprite_key, renderer)?;
                let item = renderer.create_sprite(
                    source,
                    SpriteInit {
                        layer:    world_layer,
                        position: (entity.x, entity.y),
                        ..Default::default()
                    },
                )?;
                self.entity_sprites.insert(entity.id, item);
            }
        }
    }

    // Pass 2 — destroy cache entries whose gameplay entity is gone.
    let live: HashSet<EntityId> = self.entities.iter().map(|e| e.id).collect();
    self.entity_sprites.retain(|entity_id, item| {
        if live.contains(entity_id) {
            true
        } else {
            let _ = renderer.destroy_item(*item); // idempotent; safe regardless of prior state
            false
        }
    });

    Ok(())
}
```

Why this shape works:

- **Repeated `sync()` does not duplicate.** The cache lookup short-circuits the `create_*` branch on every call after the first.
- **Repeated `sync()` does not change order.** `create_*` runs at most once per logical entity (or once per logical entity *per reset*), so insertion order is fully determined by the order entities first appeared in gameplay state.
- **Restore works without special cases.** `deserialize_state` clears the cache, then the next `sync()` re-runs the same body — every cache lookup misses, every `create_*` fires, the renderer is rebuilt from gameplay state.
- **Graphics reset works without special cases.** The renderer's CPU mirrors are intact, so cached `ItemId`s are still valid; every cache lookup hits, every `update_*` fires, no rebuild needed. (If the host runner ever decides to wipe CPU state too, it goes through `reset_for_restore` and the restore path applies.)
- **Gameplay state is untouched.** `sync()` reads `self.entities` but writes only to the cache and the renderer.

Singletons (HUD layers, title backgrounds, font handles) follow the same shape with `Option<ItemId>` / `Option<FontId>` instead of a map — see the `world_layer` block above. Per-character sprite collections, sound banks, and atlas regions follow the map shape.

`serialize_state` writes only the gameplay-state group; `deserialize_state` calls `audio.reset_for_restore()`, `renderer.reset_for_restore()`, then wipes every presentation-cache field (back to `None` / empty maps), then restores the gameplay group from `bytes`. The next `sync()` rebuilds everything from the restored state via the loop above.

### Content Loading (Seekable Streaming)

```rust
pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

pub struct LoadRequest {
    pub id:   LoadRequestId,
    pub path: String,
    pub kind: LoadKind,
}

pub enum LoadKind {
    Binary,
    Image,        // host runner may pre-decode if it wants; otherwise raw bytes
    Audio,        // raw bytes; framework decodes via AudioFormat in create_sound
    Font,         // TTF bytes
}

#[cfg(feature = "multi_thread_loaders")]
pub type LoadPayload = Box<dyn ReadSeek + Send + 'static>;
#[cfg(not(feature = "multi_thread_loaders"))]
pub type LoadPayload = Box<dyn ReadSeek + 'static>;

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<LoadPayload>,
}
```

The HostAdapter emits `LoadRequest`s in `TickOutput.load_requests`. The host runner fulfills them however it likes (filesystem, HTTP with range support, libretro VFS, asset bundle, …) and returns `CompletedLoad`s in the next `TickInput.completed_loads`.

Completions carry a `Read + Seek` stream so indexed archives (SFF, SND, packed atlases) can extract individual entries without buffering the whole file in helper memory. A host runner that has only a buffer can wrap one in `std::io::Cursor<Vec<u8>>`, which implements both traits. Hosts whose backing store is naturally non-seekable (e.g. a forward HTTP body) must materialize to a buffer first.

**Web fallback.** A v1 web host runner is free to satisfy the seekable contract by buffering the whole fetched file into a `Cursor<Vec<u8>>`. That works correctly for any archive size that fits in memory but is not memory-optimal for very large SFFs. A range-backed `ReadSeek` (HTTP `Range` requests, IndexedDB-cached chunks, etc.) can be added later **without changing the HostAdapter contract** — only the host runner's loader implementation changes.

**Send bound (cargo feature `multi_thread_loaders`).** On native targets the feature is enabled by default and `LoadPayload` is `Send + 'static`, so a worker thread can hand the stream to the HostAdapter thread. Web/wasm builds disable the feature; loaders may then yield non-Send streams (e.g. a wrapper around a JS-backed reader). The framework itself is single-threaded either way.

After a save-state restore, pending host-side load work is **canceled** by the host runner before `deserialize_state` is called (see *Save-State Boundary*). The HostAdapter reissues needed requests on the next tick.

### HostAdapter Creation

```rust
pub trait HostAdapterFactory {
    type HostAdapter: HostAdapter;
    fn create(config: HostAdapterConfig) -> anyhow::Result<Self::HostAdapter>;
}

pub struct HostAdapterConfig {
    // Reserved for future host runner→HostAdapter configuration.
}

pub trait SaveStateHostAdapterFactory: HostAdapterFactory
where
    Self::HostAdapter: SaveStateHostAdapter,
{}
```

Host runners use `register_libretro_host_adapter::<MyHostAdapterFactory>()` or equivalent for standalone.

### Save-State Boundary

```rust
pub trait SaveStateHostAdapter: HostAdapter {
    fn serialize_state(&self) -> anyhow::Result<Vec<u8>>;
    fn deserialize_state(
        &mut self,
        bytes:    &[u8],
        renderer: &mut Renderer,
        audio:    &mut Audio,
    ) -> anyhow::Result<()>;
}
```

Save states serialize **deterministic gameplay state only**. The framework enforces this structurally, but restoring also requires explicit cleanup of transient framework state — otherwise sounds from before the save can keep playing, and renderer items orphaned by the restore can survive in the registries. The HostAdapter owns this cleanup as part of `deserialize_state`.

**Framework resource IDs are transient presentation handles, not durable save data.** `ImageId`, `IndexedImageId`, `PaletteVariantId`, `AtlasId`, `LayerId`, `ItemId`, `FontId`, `SoundId`, and `AudioGroupId` are valid only for the lifetime of the current `Renderer` / `Audio` instance. HostAdapters MUST NOT serialize them. Save **logical references** instead — asset keys/paths, character or screen identifiers, RNG state, timers, animation cursors, etc. — and rebuild the framework IDs in the post-restore `sync()` (the same path used after a graphics reset). `reset_for_restore` on `Renderer` and `Audio` invalidates any cached IDs the HostAdapter may be holding from before the save; the rebuild step repopulates them.

**What's serialized:**
- HostAdapter's own gameplay state (logical references only — never framework IDs).
- The `PlaybackHandleAllocator` counter (lives inside HostAdapter state, so handle allocation stays deterministic across save/restore and netplay peers — see *Audio Contract*).

**What's NOT serialized (transient framework state):**
- Renderer items, atlases, GPU objects, palette variants, fonts.
- Sound buffers, active playback instances, audio decoder jobs, the audio rate accumulator.
- Pending file loads and platform-side I/O tasks.

**Restore protocol** (host runner orchestrates the outer steps; HostAdapter handles the inner ones):

1. **Host runner:** cancels all pending file loads (the loader is host-owned).
2. **Host runner:** calls `host_adapter.deserialize_state(bytes, &mut renderer, &mut audio)`.
3. **Inside `deserialize_state` (HostAdapter):**
    - Calls `audio.reset_for_restore()` — stops all playback, clears decoder jobs, resets the rate accumulator.
    - Calls `renderer.reset_for_restore()` — destroys all retained items, atlases, images, fonts; CPU mirrors are wiped so the next `sync()` rebuilds from scratch.
    - **Clears the HostAdapter's presentation cache** — every cached `ImageId`/`SoundId`/`ItemId`, every readiness flag, every "already built" marker. The cache is rebuildable from gameplay state, so the next `sync()` will recreate it; leaving stale handles in the cache after the framework registries have been reset is the bug this step prevents.
    - Restores gameplay state from `bytes`.
4. **Host runner:** calls `host_adapter.sync(&mut renderer, &mut audio)` — reconciles renderer/audio registries with the restored gameplay state, repopulating the presentation cache as it goes (same path as graphics reset, just with an empty cache).

Libretro can require or probe `SaveStateHostAdapter`.

### Graphics Reset Rules

Explicit call order after the host runner receives a context reset:

1. Renderer rebuilds/restores GPU objects from CPU mirrors.
2. `host_adapter.on_graphics_reset()`
3. `host_adapter.sync(&mut renderer, &mut audio)`
4. `renderer.render()`

- Gameplay state and screen state **survive** reset.
- Retained IDs survive if CPU state survives.
- Renderer owns CPU mirrors and rebuilds GPU objects internally.
- HostAdapter calls `sync` to reassert item state if needed.
- The host runner owns context callbacks; the framework does **not** rebuild gameplay state — that lives in the HostAdapter.

### Tick Rate Ownership

The framework does **not** own catch-up policy. The host runner owns pacing.

- Standalone host runners can run accumulator/catch-up outside the framework.
- Libretro normally calls one tick per `retro_run()`.

Game logic is free to assume a fixed simulation rate (60 Hz is common); that's a documented convention shared between the HostAdapter and its host runner, not a framework config field.

### Threading

The framework is single-threaded: `Renderer` and `Audio` are not `Send`/`Sync`-safe across threads, and the HostAdapter is invoked sequentially. Host runner services (e.g. async file loading, audio output thread) may run on other threads, but they communicate with the HostAdapter only through `TickInput`/`TickOutput` — never by calling into framework state directly.

### Host Runner Services (Seams)

```rust
pub trait InputSource {
    fn sample_inputs(&mut self) -> SampledInputs;
}

// `AudioPlayer` (the final PCM sink) is defined in §6 alongside `Audio`.
```

Host runners implement these traits. The HostAdapter communicates with the host runner primarily through `TickInput` (consumes sampled input + completed loads) and `TickOutput` (emits load requests, audio events, and host effects). File loading flows entirely through `LoadRequest` / `CompletedLoad` — there is no separate `Filesystem` trait in the public framework API.

`AudioPlayer` is just the final PCM sink. The framework-owned `Audio` struct (see *Audio Contract* below) sits between the HostAdapter's `AudioEvent`s and `AudioPlayer`, owning sound resources and the mixer.

### Resource Lifetime

The framework **does not** model screen scopes, asset bundles, or "rooms." Lifetime management is entirely the game's responsibility. The framework just provides reliable creation and destruction primitives.

**Rules:**

1. **Explicit create, explicit destroy.** Every resource (`ImageId`, `IndexedImageId`, `PaletteVariantId`, `AtlasId`, `LayerId`, `ItemId`, `FontId`, `SoundId`, `AudioGroupId`) has a `create_*` and a `destroy_*` method. `AtlasRegionId` is owned by its parent atlas (no separate destroy). `PlaybackHandle` is an event-scope handle, not a resource — `Stop`/`SetParams` on a finished or unknown handle behave per the rules below.
2. **Cascading destroy.** Destroying a container destroys its contents:
    - `destroy_layer(layer)` destroys all items in that layer.
    - `destroy_atlas(atlas)` invalidates regions; sprites pointing at those regions go stale.
    - `destroy_indexed_image(img)` invalidates all `PaletteVariantId`s derived from it.
    - `destroy_group(group)` stops all members (like `AudioEvent::StopGroup`) and invalidates the group ID; member `SoundId`s themselves are not destroyed.
3. **Idempotent destroy.** Destroying an already-destroyed or unknown ID returns `Ok(())`. Useful for the M.U.G.E.N helper which can tear down a screen by destroying its parent layer without first checking whether each child is still alive. `AudioEvent::Stop` on a finished/unknown `PlaybackHandle` is also a no-op (the sound is already gone).
4. **Stale IDs never panic.** Any non-idempotent operation on a destroyed/unknown ID returns `Err(StaleHandle)`:
    ```rust
    renderer.destroy_layer(menu_layer)?;          // wipes children
    renderer.destroy_layer(menu_layer)?;          // Ok — idempotent
    renderer.update_sprite(stale_sprite_id, m)?;  // Err(StaleHandle)
    ```
5. **No reference counting in the framework.** If two screens share a sprite atlas, the game layer must coordinate — destroying the atlas affects both. Reference counting (if needed) lives in the helper.

This keeps the framework minimal while letting the M.U.G.E.N layer build whatever screen / scope policy it wants on top.

### Resource Creation Timing

Resources are always created during `sync()` (where `&mut Renderer` and `&mut Audio` are available). Bytes for new resources arrive in `tick()` via `CompletedLoad`s. The typical pattern is:

```text
Frame N
    tick(input)   → stash bytes from input.completed_loads in HostAdapter state
    sync()        → id = audio.create_sound(EncodedAudio { bytes, format });
                    record id in HostAdapter state for later use

Frame N+1 (or later for sounds — see readiness gate below)
    tick(input2)  → once id has been observed in input2.sound_ready,
                    can emit AudioEvent::Play { sound: id, .. }
```

**Invariant:** A resource ID created in frame N's `sync` is *referenceable* starting in frame N+1's `tick` and onward — i.e., the ID is allocated and may be stored in HostAdapter state. It is **not** referenceable in the same frame's tick — that tick already ran before sync.

Same applies to `create_image`, `create_indexed_image`, `create_ttf_font`, `create_bitmap_font`, `create_atlas` + `add_image_to_atlas` + `upload_atlas`, etc.

**Sounds add a second gate: decode readiness.** A `SoundId` is *playable* only after it appears in `TickInput.sound_ready` (see *Audio Contract*). On native this is normally the very next tick after creation; on wasm it may take additional ticks because the browser decodes asynchronously. Emitting `AudioEvent::Play` before that point is a HostAdapter bug — the framework drops the event rather than queueing it.

HostAdapters that need a resource on screen immediately should preload during initialization (the first few ticks emit the load requests; a splash/loading screen covers the latency before the resources are ready to use).

### Screen Lifecycle (Game Layer Only — Not in Core)

The core framework does **not** include a `Screen` trait.

**Reason:** Most games manage their own screen/state stack inside their `HostAdapter` implementation. Adding a formal `Screen` abstraction makes the framework more complex without adding enough value for everyone.

**Simpler model (recommended):**
- Your `HostAdapter` implementation owns a state machine (current screen/state).
- In `tick()`, you delegate to the current state.
- In `sync()`, you update the renderer based on current state.

If a game wants a reusable screen stack, it can implement one **on top** of the core `HostAdapter` (as a separate crate or module). The cascading-destroy rule above makes per-screen layers a clean teardown unit.

### Audio Contract

Audio uses the same retained-mode shape as graphics: you upload a `SoundId` once, then play/stop instances via `AudioEvent`s emitted from `HostAdapter::tick()`. The framework provides built-in decoders for common formats; the M.U.G.E.N (or other) helper layer handles game-specific containers (.snd archives, character banks) by extracting payload bytes, detecting their format from the payload signature, and feeding them into `create_sound` with the matching `AudioFormat`.

**Audio is configured at construction (host-side):**

```rust
pub struct AudioConfig {
    pub sample_rate:  u32,   // PCM output rate, e.g. 48_000
    pub tick_rate_hz: u32,   // simulation rate the HostAdapter assumes, e.g. 60
    pub channels:     u16,   // 2 = stereo
}
```

`Audio` carries an internal fixed-point accumulator so `mix_tick()` returns either `floor(sample_rate / tick_rate_hz)` or `ceil(...)` interleaved-PCM samples per call, deterministically — fractional samples never drift. The accumulator is **transient**: it's reset by `audio.reset_for_restore()` during save-state restore (see *Save-State Boundary*).

**Decoder set in v1:** `Pcm16`, `Wav`, `OggVorbis`, `Mp3`. The same `AudioFormat` works on every platform — the framework dispatches internally to a backend appropriate for the target. Game code and helper layers never see this split.

**`create_sound` is the decode/normalization boundary.** A `SoundId` is **playable only after** the framework has successfully decoded its bytes. `AudioEvent::Play` never decodes — the play path takes pre-decoded PCM only.

**Readiness reporting (uniform on every platform).** When decode completes, the framework reports the result on a subsequent `TickInput`:

- success → `TickInput.sound_ready` contains the `SoundId`.
- failure → `TickInput.sound_failed` contains a `SoundDecodeFailure { sound, error }`. The `SoundId` is permanently unplayable; the HostAdapter should `destroy_sound` it and decide whether to surface the error to the player.

HostAdapters MUST track which of their `SoundId`s have appeared in `sound_ready` and MUST NOT emit `AudioEvent::Play` (or `SetParams` / `Stop` for that matter) before that point. The framework drops events targeting a not-yet-ready sound rather than queueing them — silently delaying a `Play` would mask game sequencing bugs. Loading and immediately playing a sound in the same tick is a HostAdapter bug, not something the framework will paper over.

**Platform-internal dispatch:**
- **Native (libretro, standalone, mobile):** decoders are pure-Rust crates bundled in the framework. `create_sound` decodes synchronously: on bad bytes it returns `Err(DecodeFailed)` and no `SoundId` is allocated; on success the `SoundId` appears in the very next tick's `sound_ready` (consistent with the *Resource Creation Timing* invariant).
- **Wasm/web:** the framework bridges to the browser's `AudioContext.decodeAudioData` (no MP3 decoder is shipped in the wasm binary, keeping the bundle slim). `create_sound` returns `Ok(SoundId)` immediately while decode runs asynchronously in the browser. The `SoundId` appears in `sound_ready` (or `sound_failed`) on a later tick — typically one or two, but no upper bound is guaranteed.

The API surface (`AudioFormat`, `create_sound`, `AudioEvent`, `sound_ready`, `sound_failed`) is identical on every platform. The only observable difference is timing — how many ticks pass between `create_sound` returning a `SoundId` and that `SoundId` showing up in `sound_ready`.

```rust
pub struct EncodedAudio {
    pub bytes:  Vec<u8>,
    pub format: AudioFormat,
}

pub enum AudioFormat {
    Pcm16 { sample_rate: u32, channels: u16 },
    Wav,
    OggVorbis,
    Mp3,
}

pub struct PlayParams {
    pub volume:  f32,                  // 0.0..=1.0
    pub pan:     f32,                  // -1.0..=1.0
    pub pitch:   f32,                  // 1.0 = normal; affects speed
    pub looping: bool,
    pub group:   Option<AudioGroupId>, // for batch stop
}

pub enum AudioEvent {
    Play      { sound: SoundId, params: PlayParams, handle: PlaybackHandle },
    Stop      { handle: PlaybackHandle },
    StopGroup { group: AudioGroupId },
    SetParams { handle: PlaybackHandle, params: PlayParams },
}
```

Resource APIs live on `Audio` (passed into `sync`):

```rust
let snd: SoundId = audio.create_sound(EncodedAudio {
    bytes,
    format: AudioFormat::Wav,
})?;

let group: AudioGroupId = audio.create_group()?;

audio.destroy_sound(snd)?;
audio.destroy_group(group)?;
```

#### PlaybackHandle ownership

`PlaybackHandle`s are allocated by the **HostAdapter** using a framework-provided counter. The counter is part of HostAdapter state, so it serializes with `serialize_state`/`deserialize_state` and netplay peers stay in sync automatically.

```rust
pub struct PlaybackHandleAllocator { /* counter inside */ }

impl PlaybackHandleAllocator {
    pub fn new() -> Self;
    pub fn next(&mut self) -> PlaybackHandle;
}

// Embed it in your HostAdapter:
struct MyGame {
    handles: PlaybackHandleAllocator,
    // ... other gameplay state ...
}

let handle = self.handles.next();
output.audio_events.push(AudioEvent::Play { sound, params, handle });
```

#### Per-tick flow

```text
host runner   → ready, failed = audio.take_decode_results()
                (folded into next TickInput.sound_ready / sound_failed)
tick()        → emits AudioEvents in TickOutput
host runner   → audio.apply_events(events)
host runner   → samples = audio.mix_tick()
host runner   → audio_player.submit_interleaved_i16(samples)
sync()        → audio.create_sound / audio.destroy_sound, etc.
```

`Audio::mix_tick` always returns a deterministic batch, even when no events were applied — its length is `floor(sample_rate / tick_rate_hz)` or `ceil(...)` from the fixed-point accumulator (always the same sequence given the same `AudioConfig` and reset history). The host runner submits this batch every tick — silence keeps libretro audio pacing consistent.

**Streamed BGM is deferred** to a future version, parallel to `TaskRequest`. v1 plays sounds fully decoded into memory.

### Error Handling

`anyhow::Error` everywhere for rich error context and easy `?` propagation. The framework defines a few well-known concrete errors (using `thiserror`) that callers can downcast and pattern-match on without parsing strings:

- `StaleHandle { kind: HandleKind, id: u64 }` — using a destroyed/unknown ID in a non-idempotent operation.
- `LoadFailed { id: LoadRequestId, source: anyhow::Error }` — host runner could not fulfill a load.
- `DecodeFailed { format: AudioFormat, source: anyhow::Error }` — built-in decoder rejected the bytes.

All other errors propagate as `anyhow::Error`.

### Libretro Integration (Hidden from Game Code)

The primary public API for libretro targets is a single registration call:

```rust
my_game::register_libretro_host_adapter::<MyHostAdapterFactory>();
```

The libretro host runner:
- Converts libretro input into `SampledInputs`
- Handles framebuffer binding, GL state cleanup, and present logic
- Hides every libretro symbol from game code

**Result:** Your game works with `TickInput` / `TickOutput`, retained renderer primitives, and host runner services — nothing else.

---

## 2. Framework Priorities

In order:

1. **Retained mode** — so existing games port with minimal changes.
2. **Explicit `Image` + `IndexedImage` + `PaletteVariant` + `Atlas` + `Sound`** — full control, no hidden magic, easy to debug.
3. **CPU indexed → RGBA** — reliable performance on old tiled GPUs (no shader texture lookups).
4. **Singleton output `Viewport`** — set on `Renderer` at construction. Per-`Layer` `Transform2D` handles all in-game compositing. Game-specific coordinate systems live in a helper layer.
5. **Deterministic ordering** — `(layer.priority, item.z, insertion_order)` triples define draw order. No implicit reordering.
6. **Single-threaded + libretro friendly** — no thread surprises.
7. **Clean extension points** — Game-specific features (parallax DSLs, tiled backgrounds, mesh skew, dynamic palettes, .snd archives) are easy to add on top without polluting the core.

---

## 3. Practical Examples

> The renderer does **not** handle input, mouse, keyboard, or gamepad. That belongs in your game code or a separate `InputContext`. All examples below assume you have your own input system.
>
> **All create and update functions return or accept IDs** (`ImageId`, `ItemId`, `AtlasId`, `LayerId`, `PaletteVariantId`, `FontId`, `SoundId`, …), never objects. The framework owns all state internally.

### 3.1 Creating Images

The renderer does **not** load files or track assets. Your game (or asset manager) is responsible for decoding game-specific formats into ready-to-use bytes.

#### RGBA images

```rust
let pixels: Vec<u8> = your_asset_manager.load_rgba("hero.png");
let image_id: ImageId = renderer.create_image(ImageData::Rgba8 {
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

#### Indexed images and palette variants

Indexed pixel data is **not drawable on its own** — it's just indices into a palette that doesn't exist yet. To draw it, you pair it with a palette → `PaletteVariantId`.

```rust
// 1. Upload raw indices
let indices: Vec<u8> = your_asset_manager.load_indexed("hero.indexed");
let indexed: IndexedImageId = renderer.create_indexed_image(indices, 64, 64)?;

// 2. Pair with a palette to produce a drawable variant
let team_red: PaletteVariantId = renderer.get_or_create_palette_variant(
    indexed,
    red_palette,
    MaskPolicy::Index0Transparent,
)?;

let team_blue: PaletteVariantId = renderer.get_or_create_palette_variant(
    indexed,
    blue_palette,
    MaskPolicy::Index0Transparent,
)?;
```

`get_or_create_palette_variant` is **deduped by `(source, palette, mask_policy)`** — calling it twice with the same inputs returns the same ID and shares the same converted RGBA texture on the GPU.

To re-tint a variant later (only that variant; others sharing the source are untouched):

```rust
renderer.update_palette_variant(team_red, new_red_palette)?;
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
m.set_source(SpriteSource::PaletteVariant(team_blue));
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
- Palette operations stay on `PaletteVariantId` resources; sprite items just point at a drawable source.
- The renderer can batch/optimize internally if desired.
- Game code stays simple and readable.

### 3.3 Atlases

```rust
let atlas: AtlasId = renderer.create_atlas(AtlasConfig {
    size:   (1024, 1024),
    format: AtlasFormat::Rgba8,
})?;

renderer.add_image_to_atlas(atlas, bg_image,   Padding::one())?;
renderer.add_image_to_atlas(atlas, char_image, Padding::one())?;
renderer.upload_atlas(atlas)?;

let bg_region: AtlasRegionId = renderer.atlas_region(atlas, bg_image)?;

let bg_sprite = renderer.create_sprite(
    SpriteSource::AtlasRegion(bg_region),
    SpriteInit { layer: world_layer, ..Default::default() },
)?;
```

### 3.4 Creating Sprites

`create_sprite` takes a `SpriteSource` plus a `SpriteInit` for per-item state. `SpriteMutation` can update the source and the same per-item state, so creation and update use one vocabulary.

**Decision:** `Sprite` and `IndexedSprite` are intentionally unified. Indexed data becomes drawable only after it is converted to a `PaletteVariantId`; from that point onward it has the same item behavior as any other sprite source. Keeping one sprite item avoids duplicate transform, blend, clip, z-order, and lifecycle APIs while still letting the renderer branch internally by source kind for batching or texture binding.

```rust
pub enum SpriteSource {
    Image(ImageId),
    AtlasRegion(AtlasRegionId),
    PaletteVariant(PaletteVariantId),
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
    SpriteSource::PaletteVariant(team_red),
    SpriteInit {
        layer:    world_layer,
        z:        0,
        position: (200.0, 300.0),
        ..Default::default()
    },
)?;
```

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
    SpriteSource::PaletteVariant(char_variant),
    SpriteInit { layer: world_layer, z: 0, ..Default::default() },
)?;
let spark_item = renderer.create_sprite(SpriteSource::Image(spark_image), SpriteInit {
    layer: world_layer, z: 100, ..Default::default()
})?;

// HUD elements (fixed on screen, drawn above world by layer priority)
let score_text = renderer.create_text(TextInit {
    string:  "Score: 999".to_string(),
    font:    font_id,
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
- Within-layer ordering is fully deterministic via per-item `z` (no surprises during netplay).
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
    texture: Some(MeshTexture::Image(bg_image)),
    layer:   world_layer,
    z:       -10,                   // behind characters
})?;
```

Meshes give you full control for skew, perspective, etc.

### 3.10 Text (TTF + Bitmap Fonts)

#### TTF

```rust
// `ttf_reader` is the `Box<dyn ReadSeek + ...>` from a CompletedLoad
let font_id: FontId = renderer.create_ttf_font(TtfFontDesc {
    reader: ttf_reader,
    size:   24,
})?;
```

#### Bitmap fonts (built up front with a descriptor)

Bitmap fonts use the same Image/Atlas system as everything else. Build a `BitmapFontDesc` value (height, ascent, glyphs), then pass it to `create_bitmap_font` to get a `FontId`. Mutations afterward go through `update_bitmap_font` like every other item kind.

```rust
let mut desc = BitmapFontDesc::new(BitmapFontMetrics {
    height: 24.0,
    ascent: 20.0,
});

let region_a = renderer.atlas_region(my_atlas, image_a)?;
desc.add_glyph('A', GlyphInfo {
    atlas_region: Some(region_a),
    advance:      13.0,
    align:        0.0,
});

let region_b = renderer.atlas_region(my_atlas, image_b)?;
desc.add_glyph('B', GlyphInfo {
    atlas_region: Some(region_b),
    advance:      14.0,
    align:        0.0,
});

desc.add_glyph(' ', GlyphInfo { advance: 6.0, ..Default::default() });

let font_id: FontId = renderer.create_bitmap_font(desc)?;

// Add more glyphs later via mutation
let mut m = BitmapFontMutation::new(font_id);
m.add_glyph('C', GlyphInfo { /* ... */ });
renderer.update_bitmap_font(font_id, m)?;
```

#### Drawing text

```rust
let text_item = renderer.create_text(TextInit {
    string:  "Score: 999".to_string(),
    font:    font_id,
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

For TTF, glyphs are rasterized once and packed into a texture atlas. For bitmap fonts, glyphs reference existing `atlas_region`s (or full images). Most text draws in a single batch.

### 3.11 Audio (Sounds, Groups, Playback)

Sounds are created during `sync` (when a `CompletedLoad` arrives carrying audio bytes). Playback is driven from `tick` via `AudioEvent`s. Two timing rules apply:

1. **Resource Creation Timing invariant** — a `SoundId` returned in frame N's `sync` is *referenceable* (e.g. recordable in HostAdapter state) starting in frame N+1's `tick`.
2. **Decode readiness** — a `SoundId` is *playable* only after the HostAdapter has observed it in `TickInput.sound_ready`. On native this typically happens on the very next tick after creation; on wasm it can take longer because the browser decodes asynchronously. Either way, emitting `Play` before that point is a sequencing bug — the framework drops the event rather than queueing it.

```rust
// During sync(): build a sound from completed bytes, cache the SoundId
let punch: SoundId = audio.create_sound(EncodedAudio {
    bytes:  bytes_from_completed_load,
    format: AudioFormat::OggVorbis,
})?;
self.punch_sound = Some(punch);
self.punch_ready = false;          // gate flipped by sound_ready

// Optional: group instances so the helper can stop them in bulk
let p1_voice: AudioGroupId = audio.create_group()?;
```

```rust
// During tick(): consume readiness signals first
for sound in &input.sound_ready {
    if Some(*sound) == self.punch_sound { self.punch_ready = true; }
}
for failure in &input.sound_failed {
    if Some(failure.sound) == self.punch_sound {
        // permanently unplayable — drop the cached id, surface the error, etc.
        self.punch_sound = None;
    }
}

// Only emit Play once the sound is actually ready
if self.punch_ready {
    let handle = self.handles.next();      // self.handles: PlaybackHandleAllocator
    output.audio_events.push(AudioEvent::Play {
        sound:  self.punch_sound.unwrap(),
        params: PlayParams {
            volume:  1.0,
            pan:     -0.2,
            pitch:   1.0,
            looping: false,
            group:   Some(p1_voice),
        },
        handle,
    });
    self.active_punches.push(handle);
}
```

```rust
// Stop one instance
output.audio_events.push(AudioEvent::Stop { handle });

// Stop everything in a group (e.g. character KO'd, silence its voice channel)
output.audio_events.push(AudioEvent::StopGroup { group: p1_voice });
```

### 3.12 Destroying Resources

Every resource has a `destroy_*` method. Destruction is **cascading + idempotent**.

```rust
// Tear down a whole screen by destroying its parent layer
renderer.destroy_layer(menu_layer)?;       // also destroys all items in it
renderer.destroy_atlas(menu_atlas)?;       // sprites that pointed at it are now stale
audio.destroy_group(menu_voice)?;          // stops all menu sounds; sounds themselves remain

// Idempotent — fine to call again
renderer.destroy_layer(menu_layer)?;       // Ok(())

// Stale IDs from non-idempotent calls return StaleHandle (never panic)
match renderer.update_sprite(stale_sprite, m) {
    Err(e) if e.is::<StaleHandle>() => { /* expected */ }
    other => other?,
}
```

The framework does **not** reference-count. If two screens share an atlas, the helper layer must coordinate.

---

## 4. Host Runner Example

```rust
loop {
    let (sound_ready, sound_failed) = audio.take_decode_results();

    let tick_input = TickInput {
        frame,
        sampled_inputs:  input_source.sample_inputs(),
        completed_loads: loader.poll_completed(),
        sound_ready,
        sound_failed,
    };

    let output = host_adapter.tick(tick_input)?;

    loader.submit(output.load_requests);
    audio.apply_events(output.audio_events);
    apply_host_effects(output.host_effects);

    let samples = audio.mix_tick();
    audio_player.submit_interleaved_i16(samples);

    host_adapter.sync(&mut renderer, &mut audio)?;
    renderer.render()?;

    frame += 1;
}
```

Standalone host runners may add an accumulator/catch-up around `tick`. Libretro calls this body once per `retro_run()`.

---

## 5. Summary — What the Team Should Review

**Current state (ready for feedback):**

- ✅ `HostAdapter` is the **default contract** for portable games targeting Libretro + Mobile + Web.
- ✅ Thin host-integration contract (`tick` + `sync` + save states).
- ✅ Retained-mode renderer with simple typed mutation methods (batching is internal).
- ✅ Unified sprite item API: RGBA images, atlas regions, and palette variants all draw through `SpriteSource`.
- ✅ Safe graphics reset handling (IDs survive, GPU objects rebuilt on demand).
- ✅ Deterministic ordering: `(layer.priority, item.z, insertion_order)`.
- ✅ Cascading + idempotent destroy; non-idempotent operations on stale IDs return `Err(StaleHandle)` (no panics).
- ✅ Resource-creation timing invariant explicit (one-frame delay between `create_*` in sync and use in tick).
- ✅ Singleton output viewport set at construction; layers/z handle compositing.
- ✅ Framework-level audio resources with built-in decoders (Pcm16, Wav, OggVorbis, Mp3 — backends are platform-internal: native bundles pure-Rust decoders; wasm bridges to the browser), groups, a HostAdapter-owned `PlaybackHandleAllocator` for save-state-safe handles, and host-configured `AudioConfig { sample_rate, tick_rate_hz, channels }` with deterministic fixed-point fractional-sample handling.
- ✅ Decode readiness reported via `TickInput.sound_ready` / `sound_failed`; HostAdapters wait for readiness before emitting `Play`. The framework never queues `Play` events for not-yet-ready sounds.
- ✅ `sync()` is **repeat-safe reconciliation** (not pure idempotence): it converges framework registries to match gameplay state via the HostAdapter presentation cache. Repeated calls without intervening `tick`/load/reset produce the same retained set — no duplicates, no z-order drift. `sync()` MUST NOT mutate gameplay state.
- ✅ HostAdapter state is split into *gameplay state* (deterministic, serialized) and *presentation cache* (transient, never serialized, holds framework IDs and readiness flags). The split is what makes the determinism, save-state, and graphics-reset rules compose cleanly.
- ✅ Framework resource IDs (`ImageId`, `SoundId`, etc.) live in the presentation cache; HostAdapters save logical references in gameplay state and rebuild IDs via `sync()` after restore.
- ✅ `TaskRequest` deferred (only file loading in v1). Streamed BGM deferred.
- ✅ Seekable streaming content loading (`Box<dyn ReadSeek + 'static>` in `CompletedLoad`); `Send` bound gated by `multi_thread_loaders` cargo feature so wasm/web can opt out. Web hosts may buffer the whole file initially; range-backed readers are a later optimization that does not change the HostAdapter contract.
- ✅ HostAdapter-owned save-state restore cleanup: `deserialize_state(bytes, &mut Renderer, &mut Audio)` calls `audio.reset_for_restore()` and `renderer.reset_for_restore()` before re-loading state; pending host loads are canceled by the host runner first.
- ✅ All game-specific logic (coordinate systems, camera, parallax, HUD, asset formats, .snd archives, blend DSL) lives in helper layers (see Appendix A for M.U.G.E.N).
- ✅ Canonical vocabulary: *framework* / *HostAdapter* / *host runner*.

**Implementation readiness checklist (HostAdapter authors):**
- Split your HostAdapter state into *gameplay state* and *presentation cache*. Only the first goes into `serialize_state`; `deserialize_state` clears the second.
- Treat `sync()` as reconciliation: consult the presentation cache, `create_*` only on first appearance (or after restore), `update_*` on an existing cached handle, `destroy_*` what gameplay state no longer references. Never recreate every call.
- Never mutate gameplay state inside `sync()` — that path runs on graphics reset and save-state restore, both of which must leave the simulation untouched.
- Preload and decode required sound banks before any gameplay state can reference them; gate references on `TickInput.sound_ready`.
- Keep M.U.G.E.N channel semantics (PlaySnd / StopSnd routing, replacement, owner channels, sound-bank lookup) in the helper layer, not in the framework. `AudioGroupId` is an ownership bucket for batch stop, not the full channel model.
- Treat web full-file buffering as an acceptable v1 fallback; range-backed `ReadSeek` is a later optimization.

**Open questions for the team:**
- Is the `HostAdapter` scope correct (thin enough)?
- Are the renderer mutation commands sufficient?
- Should we bring back a minimal `TaskRequest` system later?
- Any missing convenience helpers?

Please review and give feedback. We can refine before moving to implementation.

---

## 6. Public API Signatures (Draft)

All APIs use `anyhow::Result` for errors. Concrete error types like `StaleHandle`, `LoadFailed`, and `DecodeFailed` derive `thiserror::Error` and can be downcast from `anyhow::Error`.

### Core HostAdapter

```rust
pub trait HostAdapter {
    fn tick(&mut self, input: TickInput) -> anyhow::Result<TickOutput>;
    fn sync(&mut self, renderer: &mut Renderer, audio: &mut Audio) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self) -> anyhow::Result<()>;
    fn on_graphics_destroy(&mut self);
}

pub trait HostAdapterFactory {
    type HostAdapter: HostAdapter;
    fn create(config: HostAdapterConfig) -> anyhow::Result<Self::HostAdapter>;
}

pub struct HostAdapterConfig {
    // Reserved for future host runner→HostAdapter configuration.
}

pub trait SaveStateHostAdapter: HostAdapter {
    fn serialize_state(&self) -> anyhow::Result<Vec<u8>>;
    fn deserialize_state(
        &mut self,
        bytes:    &[u8],
        renderer: &mut Renderer,
        audio:    &mut Audio,
    ) -> anyhow::Result<()>;
}

pub trait SaveStateHostAdapterFactory: HostAdapterFactory
where
    Self::HostAdapter: SaveStateHostAdapter,
{}
```

### TickInput / TickOutput

```rust
pub struct TickInput {
    pub frame:           u64,
    pub sampled_inputs:  SampledInputs,
    pub completed_loads: Vec<CompletedLoad>,
    pub sound_ready:     Vec<SoundId>,
    pub sound_failed:    Vec<SoundDecodeFailure>,
}

pub struct SoundDecodeFailure {
    pub sound: SoundId,
    pub error: anyhow::Error,
}

pub struct TickOutput {
    pub load_requests: Vec<LoadRequest>,
    pub audio_events:  Vec<AudioEvent>,
    pub host_effects:  Vec<HostEffect>,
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

### Loading

```rust
pub type LoadRequestId = u64;

pub trait ReadSeek: std::io::Read + std::io::Seek {}
impl<T: std::io::Read + std::io::Seek> ReadSeek for T {}

#[cfg(feature = "multi_thread_loaders")]
pub type LoadPayload = Box<dyn ReadSeek + Send + 'static>;
#[cfg(not(feature = "multi_thread_loaders"))]
pub type LoadPayload = Box<dyn ReadSeek + 'static>;

pub struct LoadRequest {
    pub id:   LoadRequestId,
    pub path: String,
    pub kind: LoadKind,
}

pub enum LoadKind {
    Binary,
    Image,
    Audio,
    Font,
}

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<LoadPayload>,
}
```

### Audio

```rust
pub type SoundId        = u64;
pub type PlaybackHandle = u64;
pub type AudioGroupId   = u64;

pub struct AudioConfig {
    pub sample_rate:  u32,   // PCM output rate, e.g. 48_000
    pub tick_rate_hz: u32,   // simulation rate the HostAdapter assumes
    pub channels:     u16,   // 2 = stereo
}

pub struct EncodedAudio {
    pub bytes:  Vec<u8>,
    pub format: AudioFormat,
}

pub enum AudioFormat {
    Pcm16 { sample_rate: u32, channels: u16 },
    Wav,
    OggVorbis,
    Mp3,
}

pub struct PlayParams {
    pub volume:  f32,
    pub pan:     f32,
    pub pitch:   f32,
    pub looping: bool,
    pub group:   Option<AudioGroupId>,
}

pub enum AudioEvent {
    Play      { sound: SoundId, params: PlayParams, handle: PlaybackHandle },
    Stop      { handle: PlaybackHandle },
    StopGroup { group: AudioGroupId },
    SetParams { handle: PlaybackHandle, params: PlayParams },
}

/// Embedded in HostAdapter state — serializes with save-state and stays
/// consistent across netplay peers.
pub struct PlaybackHandleAllocator { /* counter inside */ }

impl PlaybackHandleAllocator {
    pub fn new() -> Self;
    pub fn next(&mut self) -> PlaybackHandle;
}

pub struct Audio { /* ... */ }

impl Audio {
    /// Construction (host runner side; HostAdapter never sees it).
    pub fn new(config: AudioConfig) -> anyhow::Result<Self>;

    pub fn create_sound(&mut self, data: EncodedAudio) -> anyhow::Result<SoundId>;
    pub fn destroy_sound(&mut self, sound: SoundId) -> anyhow::Result<()>; // idempotent

    pub fn create_group(&mut self) -> anyhow::Result<AudioGroupId>;
    pub fn destroy_group(&mut self, group: AudioGroupId) -> anyhow::Result<()>; // idempotent; stops members

    /// Apply emitted AudioEvents (called by the host runner once per tick).
    /// Events targeting a SoundId that has not yet been reported as ready are dropped.
    pub fn apply_events(&mut self, events: Vec<AudioEvent>);

    /// Drain decode-completion results for the host runner to fold into the next
    /// `TickInput`. Returns `(ready, failed)` since the previous call.
    pub fn take_decode_results(&mut self) -> (Vec<SoundId>, Vec<SoundDecodeFailure>);

    /// Mix one tick's worth of interleaved i16 PCM. Length is `floor(sample_rate / tick_rate_hz)`
    /// or `ceil(...)` from the internal fixed-point accumulator — deterministic across runs and
    /// netplay peers given the same `AudioConfig` and reset history.
    pub fn mix_tick(&mut self) -> &[i16];

    /// Wipes transient framework-side audio state for save-state restore: stops all active
    /// playback, clears decoder jobs, resets the rate accumulator. Sounds and groups created
    /// from gameplay state are re-created by the next `sync()`. Called by the HostAdapter
    /// inside `deserialize_state` (see §1 *Save-State Boundary*).
    pub fn reset_for_restore(&mut self);
}

/// Implemented by the host runner. The final PCM sink.
pub trait AudioPlayer {
    fn submit_interleaved_i16(&mut self, samples: &[i16]);
}

/// Implemented by the host runner.
pub trait InputSource {
    fn sample_inputs(&mut self) -> SampledInputs;
}
```

### Renderer (selected — full surface to be expanded)

```rust
pub type ImageId          = u64;
pub type IndexedImageId   = u64;
pub type PaletteVariantId = u64;
pub type AtlasId          = u64;
pub type AtlasRegionId    = u64;
pub type LayerId          = u64;
pub type ItemId           = u64;
pub type FontId           = u64;

pub enum SpriteSource {
    Image(ImageId),
    AtlasRegion(AtlasRegionId),
    PaletteVariant(PaletteVariantId),
}

pub struct Renderer { /* ... */ }

impl Renderer {
    // --- Construction (host runner side; shown for completeness) ---
    // pub fn new(config: RendererConfig) -> anyhow::Result<Self>;
    // RendererConfig carries `viewport: ViewportConfig` plus backend fields.
    // The HostAdapter never sees RendererConfig.

    // --- Images ---
    pub fn create_image(&mut self, data: ImageData) -> anyhow::Result<ImageId>;
    pub fn destroy_image(&mut self, image: ImageId) -> anyhow::Result<()>; // idempotent

    pub fn create_indexed_image(
        &mut self,
        indices: Vec<u8>,
        width:   u32,
        height:  u32,
    ) -> anyhow::Result<IndexedImageId>;
    pub fn destroy_indexed_image(&mut self, image: IndexedImageId) -> anyhow::Result<()>; // idempotent; invalidates variants

    pub fn get_or_create_palette_variant(
        &mut self,
        source:  IndexedImageId,
        palette: Palette,
        policy:  MaskPolicy,
    ) -> anyhow::Result<PaletteVariantId>;
    pub fn update_palette_variant(
        &mut self,
        variant: PaletteVariantId,
        palette: Palette,
    ) -> anyhow::Result<()>;
    pub fn destroy_palette_variant(&mut self, variant: PaletteVariantId) -> anyhow::Result<()>; // idempotent

    // --- Atlases ---
    pub fn create_atlas(&mut self, config: AtlasConfig) -> anyhow::Result<AtlasId>;
    pub fn add_image_to_atlas(
        &mut self,
        atlas:   AtlasId,
        image:   ImageId,
        padding: Padding,
    ) -> anyhow::Result<()>;
    pub fn upload_atlas(&mut self, atlas: AtlasId) -> anyhow::Result<()>;
    pub fn atlas_region(&self, atlas: AtlasId, image: ImageId) -> anyhow::Result<AtlasRegionId>;
    pub fn destroy_atlas(&mut self, atlas: AtlasId) -> anyhow::Result<()>; // idempotent; invalidates regions
    // (AtlasRegionId is owned by its parent atlas — no separate destroy.)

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

    // --- Fonts ---
    pub fn create_ttf_font(&mut self, desc: TtfFontDesc) -> anyhow::Result<FontId>;
    pub fn create_bitmap_font(&mut self, desc: BitmapFontDesc) -> anyhow::Result<FontId>;
    pub fn update_bitmap_font(
        &mut self,
        font:     FontId,
        mutation: BitmapFontMutation,
    ) -> anyhow::Result<()>;
    pub fn destroy_font(&mut self, font: FontId) -> anyhow::Result<()>; // idempotent

    // --- Frame ---
    pub fn render(&mut self) -> anyhow::Result<()>;

    // --- Save-state restore ---
    /// Wipes all retained items, atlases, images, palette variants, and fonts (CPU mirrors
    /// included). After this, the next `sync()` rebuilds renderer state from gameplay state.
    /// Called by the HostAdapter inside `deserialize_state` (see §1 *Save-State Boundary*).
    pub fn reset_for_restore(&mut self);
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

/// Handle kinds that can become stale. `AtlasRegion` is included because
/// regions are invalidated when their parent atlas is destroyed. `Playback`
/// is included for `SetParams` on a finished/unknown handle (`Stop` on the
/// same is idempotent and returns `Ok`).
#[derive(Debug, Copy, Clone)]
pub enum HandleKind {
    Image, IndexedImage, PaletteVariant, Atlas, AtlasRegion,
    Layer, Item, Font,
    Sound, AudioGroup, Playback,
}

#[derive(Debug, thiserror::Error)]
#[error("load failed for request #{id}")]
pub struct LoadFailed {
    pub id:     LoadRequestId,
    #[source] pub source: anyhow::Error,
}

#[derive(Debug, thiserror::Error)]
#[error("decode failed for {format:?}")]
pub struct DecodeFailed {
    pub format: AudioFormat,
    #[source] pub source: anyhow::Error,
}
```

**Note:** Supporting data types (`RendererConfig`, `ViewportConfig`, `LayerConfig`, `Transform2D`, `ClipRect`, text options, mesh fields, etc.) plus full mutation/init field listings will be expanded in the next iteration alongside the implementation.

---

## Appendix A: Implementing M.U.G.E.N on this Framework

This appendix shows how M.U.G.E.N-specific concepts map onto the generic primitives. **Nothing here is part of the framework core** — it lives in a M.U.G.E.N helper crate on top.

### A.1 SFF asset loading

SFF is M.U.G.E.N's sprite container format. It is **not** a renderer concern. Your asset layer parses an SFF and produces:

- raw indexed pixel buffers → `renderer.create_indexed_image(indices, w, h)`
- palette tables             → passed into `get_or_create_palette_variant`

```rust
let frame = sff_parser.read_frame("kfm.sff", /* group */ 5000, /* image */ 0)?;
let img   = renderer.create_indexed_image(frame.indices, frame.width, frame.height)?;
```

### A.2 P1 / P2 palette variants

Same character indices, different team colors, on screen at the same time:

```rust
let p1 = renderer.get_or_create_palette_variant(img, p1_palette, MaskPolicy::Index0Transparent)?;
let p2 = renderer.get_or_create_palette_variant(img, p2_palette, MaskPolicy::Index0Transparent)?;

let p1_item = renderer.create_sprite(
    SpriteSource::PaletteVariant(p1),
    SpriteInit {
        layer: world_layer, z: 0,
        position: (200.0, 300.0),
        ..Default::default()
    },
)?;
let p2_item = renderer.create_sprite(
    SpriteSource::PaletteVariant(p2),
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

The M.U.G.E.N helper extracts SFX bytes from a `.snd` archive and feeds them into `create_sound`. **A `.snd` entry carries an arbitrary audio payload** (typically a complete WAV, OGG, or MP3 file as authored by the character maker) — the container does not normalize to raw PCM. The helper detects the payload's real format from its signature (`RIFF...WAVE`, `OggS`, `ID3` / MPEG sync, …) and tags it with the matching `AudioFormat`. With seekable `CompletedLoad` streams the helper reads the SND directory, then seeks to each entry's payload region rather than buffering the whole archive.

**v1 decoder coverage:** Pcm16, Wav, OggVorbis, Mp3 — every common SND payload format is supported out of the box. The helper just tags the detected format; the framework picks the right backend for the platform (native: pure-Rust decoders; wasm: browser bridge). Helpers don't need to know whether they're running on libretro, native desktop, or in a browser tab.

**Pre-decode the sound bank before gameplay states can reference it.** On wasm, decode is async — `create_sound` returns a `SoundId` immediately but the sound is not playable until it appears in `TickInput.sound_ready`. The M.U.G.E.N helper should treat sound-bank loading as a distinct startup phase (typically behind a "loading…" screen) and only let gameplay states begin once every required `SoundId` has been observed as ready. This is how the helper avoids the bug class "PlaySnd fires on round-start but the sound is still decoding."

**`AudioGroupId` is an ownership bucket, not the full M.U.G.E.N channel model.** The framework's group is good for "stop every active sound that belongs to player 1" (KO, character switch) — that's the batch-stop use case. M.U.G.E.N's full channel semantics — `PlaySnd` channel routing, automatic replacement of an older instance on the same channel, persistent channel assignments per character, owner-channel arithmetic, sound-bank lookup by `(group, sound)` — stay in the helper. The helper owns the channel table and decides which `SoundId` to play, which `PlaybackHandle` to `Stop` for replacement, and which `AudioGroupId` to attach for batch-stop.

```rust
// Helper-side: extract group/sound number 5000/0 from kfm.snd.
// `snd_archive` wraps the seekable CompletedLoad payload; extract() seeks to
// the entry and returns the raw payload bytes plus the detected format.
let entry = snd_archive.extract(5000, 0)?;
let format = match entry.detected {
    SndPayload::Wav         => AudioFormat::Wav,
    SndPayload::OggVorbis   => AudioFormat::OggVorbis,
    SndPayload::Mp3         => AudioFormat::Mp3,
    SndPayload::Pcm16 { sample_rate, channels } =>
        AudioFormat::Pcm16 { sample_rate, channels },
};
let punch: SoundId = audio.create_sound(EncodedAudio {
    bytes:  entry.bytes,
    format,
})?;
self.bank.insert((5000, 0), SoundEntry { id: punch, ready: false });

// One AudioGroup per character keeps voice channels manageable
let p1_voice: AudioGroupId = audio.create_group()?;
```

```rust
// Helper-side, in tick(): consume readiness signals first
for sound in &input.sound_ready {
    if let Some(entry) = self.bank.values_mut().find(|e| e.id == *sound) {
        entry.ready = true;
    }
}

// PlaySnd 5000,0 with channel = p1's voice — only if the sound is ready
if let Some(entry) = self.bank.get(&(5000, 0)) {
    if entry.ready {
        let handle = self.handles.next();         // self.handles: PlaybackHandleAllocator
        output.audio_events.push(AudioEvent::Play {
            sound: entry.id,
            params: PlayParams {
                volume: 1.0, pan: 0.0, pitch: 1.0,
                looping: false,
                group: Some(p1_voice),
            },
            handle,
        });
    }
}

// Character KO'd — silence their channel (batch stop via group)
output.audio_events.push(AudioEvent::StopGroup { group: p1_voice });
```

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
