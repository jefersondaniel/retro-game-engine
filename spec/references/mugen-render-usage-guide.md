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

**Key Decisions Already Locked:**
- `anyhow::Error` for all fallible APIs
- `HostAdapter` (`tick` + `sync`) as the **default and primary contract**
- No high-level `Game` trait (game logic lives in `HostAdapter` implementation)
- Retained-mode renderer (ID-based, explicit `sync`) — cache-friendly, safe across graphics reset, cheap per-frame updates
- First-class explicit `Image`, `IndexedImage`, `PaletteVariant`, `Atlas`
- CPU-only indexed → RGBA conversion (no shader)
- Single-threaded runtime (host services can be async)
- No hard dependency on macroquad/miniquad
- `TaskRequest` deferred (only file loading via `LoadRequest` / `CompletedLoad` in v1)
- Content loading is **streaming**: `CompletedLoad` carries a `Box<dyn Read + Send>`, not a buffer
- Typed per-item mutations (`update_sprite`, `update_indexed_sprite`, `update_mesh`, `update_text`) — no generic `update_item`

---

## 1. Core Architecture: HostAdapter

### Primary Contract

```rust
pub trait HostAdapter {
    fn tick(&mut self, input: TickInput) -> anyhow::Result<TickOutput>;
    fn sync(&mut self, renderer: &mut Renderer) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self) -> anyhow::Result<()>;
    fn on_graphics_destroy(&mut self);
}
```

Each frame the host runs:

```rust
let output = host_adapter.tick(tick_input)?;
// ... apply output (load_requests, audio_events, host_effects) ...
host_adapter.sync(&mut renderer)?;
renderer.render()?;
```

- `tick`: advance the simulation by one fixed step.
- `sync`: update retained renderer state from current game state. Idempotent — safe to call again after a graphics reset.
- `renderer.render()`: host submits the already-synced renderer (draw call).

**Why `tick()` + `sync()` separation? (The Cross-Platform Magic)**

This separation is what makes your game **automatically portable** to Libretro, Mobile, and Web:

- **Determinism** (`tick()`): Game logic runs at a fixed rate with no platform-specific timing. **Required** for libretro netplay, replays, and consistent behavior across phones, browsers, and desktops.
- **Graphics Reset Safety** (`sync()`): Mobile and Web frequently lose the graphics context. `sync()` lets you re-upload all retained renderer state without touching your game logic.
- **Host-owned services**: Input sampling, audio pacing, and file loading are provided by the host. Your game code never calls platform APIs directly — no `#ifdef` for Android vs Web vs Libretro.
- **Save states & replays**: The `HostAdapter` boundary makes save states and deterministic replays clean and automatic.

### TickInput / TickOutput

```rust
pub struct TickInput {
    pub frame: u64,
    pub sampled_inputs: SampledInputs,
    pub completed_loads: Vec<CompletedLoad>,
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
    // ...
}
```

The host owns the outer loop, input sampling, filesystem, audio submission, and graphics context. The HostAdapter owns deterministic game progression and emits effects/requests.

### Content Loading (Streaming)

```rust
pub struct LoadRequest {
    pub id:   LoadRequestId,
    pub path: String,
    pub kind: LoadKind,
}

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<Box<dyn std::io::Read + Send + 'static>>,
}
```

The runtime emits `LoadRequest`s in `TickOutput.load_requests`. The host fulfills them however it likes (filesystem, HTTP, libretro VFS, asset bundle, …) and returns `CompletedLoad`s in the next `TickInput.completed_loads`.

Completions carry a `Read` stream rather than a `Vec<u8>` so large assets can be parsed incrementally without holding the full file in memory. A host runner that does want a buffer can wrap one in `Cursor<Vec<u8>>`.

After a save-state restore, pending host-side load work is **canceled**. The runtime reissues needed requests on the next tick.

### HostAdapter Creation

```rust
pub trait HostAdapterFactory {
    type HostAdapter: HostAdapter;
    fn create(config: HostAdapterConfig) -> anyhow::Result<Self::HostAdapter>;
}

pub struct HostAdapterConfig {
    // Reserved for future host→runtime configuration. Currently empty.
}

pub trait SaveStateHostAdapterFactory: HostAdapterFactory
where
    Self::HostAdapter: SaveStateHostAdapter,
{}
```

Hosts use `register_libretro_host_adapter::<MyHostAdapterFactory>()` or equivalent for standalone.

### Save-State Boundary

```rust
pub trait SaveStateHostAdapter: HostAdapter {
    fn serialize_state(&self) -> anyhow::Result<Vec<u8>>;
    fn deserialize_state(&mut self, bytes: &[u8]) -> anyhow::Result<()>;
}
```

Libretro can require or probe this capability. Renderer / audio / load handles are **not** part of serialized state.

### Graphics Reset Rules

Explicit call order after the host receives a context reset:

1. Renderer rebuilds/restores GPU objects from CPU mirrors.
2. `host_adapter.on_graphics_reset()`
3. `host_adapter.sync(&mut renderer)`
4. `renderer.render()`

- Gameplay state and screen state **survive** reset.
- Retained IDs survive if CPU state survives.
- Renderer owns CPU mirrors and rebuilds GPU objects internally.
- HostAdapter calls `sync` to reassert item state if needed.
- Host owns context callbacks; the runtime does **not** rebuild gameplay state.

### Tick Rate Ownership

The runtime does **not** own catch-up policy. The host runner owns pacing.

- Standalone hosts can run accumulator/catch-up outside the runtime.
- Libretro normally calls one tick per `retro_run()`.

Game logic is free to assume a fixed simulation rate (60 Hz is common); that's a documented convention shared between the game and its host runner, not a runtime config field.

### Task Model vs Single-Threaded

The runtime itself is single-threaded. Host services (e.g. async file loading) run on host threads and feed completions in through `TickInput`. This does not violate the single-threaded model.

### Host Services (Seams)

```rust
pub trait InputSource {
    fn sample_inputs(&mut self) -> SampledInputs;
}

pub trait AudioPlayer {
    fn submit_interleaved_i16(&mut self, samples: &[i16]);
}
```

Host runners implement these traits. The runtime communicates with the host primarily through `TickInput` (consumes sampled input + completed loads) and `TickOutput` (emits load requests, audio events, and host effects). File loading flows entirely through `LoadRequest` / `CompletedLoad` — there is no separate `Filesystem` trait in the public framework API.

### Screen Lifecycle (Game Layer Only — Not in Core)

The core framework does **not** include a `Screen` trait.

**Reason:** Most games manage their own screen/state stack inside their `HostAdapter` implementation. Adding a formal `Screen` abstraction makes the framework more complex without adding enough value for everyone.

**Simpler model (recommended):**
- Your `HostAdapter` implementation owns a state machine (current screen/state).
- In `tick()`, you delegate to the current state.
- In `sync()`, you update the renderer based on current state.

If a game wants a reusable screen stack, it can implement one **on top** of the core `HostAdapter` (as a separate crate or module). This keeps the framework minimal and generic.

### Audio Contract

The runtime emits `AudioEvent` intents in `TickOutput.audio_events`.

Flow: `Runtime AudioEvents → shared AudioRuntime/Mixer (owned by host runner) → PCM batch → host AudioPlayer::submit_interleaved_i16`

Even with zero AudioEvents, the host/audio runtime **must** submit a pacing batch (silence) per tick for libretro compatibility.

### Error Handling

`anyhow::Error` everywhere for rich error context and easy `?` propagation.

### Libretro Integration (Hidden from Game Code)

The primary public API for libretro targets is a single registration call:

```rust
my_game::register_libretro_host_adapter::<MyHostAdapterFactory>();
```

The libretro layer:
- Converts libretro input into `SampledInputs`
- Handles framebuffer binding, GL state cleanup, and present logic
- Hides every libretro symbol from game code

**Result:** Your game works with `TickInput` / `TickOutput`, retained renderer primitives, and host services — nothing else.

---

## 2. Framework Priorities

In order:

1. **Retained mode** — so existing games port with minimal changes.
2. **Explicit `Image` + `IndexedImage` + `PaletteVariant` + `Atlas`** — full control, no hidden magic, easy to debug.
3. **CPU indexed → RGBA** — reliable performance on old tiled GPUs (no shader texture lookups).
4. **Generic output projection** — one `Viewport` + per-`Layer` `Transform2D`. Game-specific coordinate systems live in a helper layer.
5. **Single-threaded + libretro friendly** — no thread surprises.
6. **Clean extension points** — Game-specific features (parallax DSLs, tiled backgrounds, mesh skew, dynamic palettes) are easy to add on top without polluting the core.

---

## 3. Practical Examples

> The renderer does **not** handle input, mouse, keyboard, or gamepad. That belongs in your game code or a separate `InputContext`. All examples below assume you have your own input system.
>
> **All create and update functions return or accept IDs** (`ImageId`, `ItemId`, `AtlasId`, `LayerId`, `PaletteVariantId`, `FontId`, …), never objects. The renderer owns all state internally.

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

Each item kind has its own typed mutation struct and `update_*` method. The compiler keeps you from setting `palette_row` on a text item, etc. Batching/optimization happens **internally** in the renderer.

```rust
// Sprite
let mut m = SpriteMutation::new(item_id);
m.set_position(100.0, 200.0);
m.set_scale(1.5);
m.set_color_mod(Color::rgba(255, 200, 200, 255));
renderer.update_sprite(item_id, m)?;

// Indexed sprite (only this method accepts palette_row)
let mut m = IndexedSpriteMutation::new(item_id);
m.set_palette_row(7);
renderer.update_indexed_sprite(item_id, m)?;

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
- Type-safe (you can't set invalid properties on the wrong item type).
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

`create_sprite` takes a `SpriteSource` (any of the three drawable kinds) plus a `SpriteInit` whose fields mirror `SpriteMutation`'s — so creation and update use the same vocabulary.

```rust
pub enum SpriteSource {
    Image(ImageId),
    AtlasRegion(AtlasRegionId),
    PaletteVariant(PaletteVariantId),
}

pub struct SpriteInit {
    pub layer:     LayerId,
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
        position: (200.0, 300.0),
        ..Default::default()
    },
)?;
```

### 3.5 Viewport & Coordinate Handling

**The renderer owns one generic output `Viewport` + plain `Transform2D` support only. Coordinate math is NOT part of the renderer.**

| Component              | Responsibility |
|------------------------|----------------|
| **Renderer**           | One `Viewport` + `Layer`s + `Transform2D` + items (sprites, meshes, text) |
| **Game Helper Layer**  | All coordinate conversion (authored spaces, camera, parallax, width-based scaling, etc.) |

This is the same model Godot's `RenderingServer` follows. It keeps the renderer fully generic.

```rust
let viewport = renderer.create_viewport(ViewportConfig {
    size:       (1280, 720),
    projection: Projection::PixelPerfect, // or Letterbox, etc.
})?;

// Game helper computes the transforms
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

let mut m = IndexedSpriteMutation::new(item_id);
m.set_blend(BlendMode::AlphaSrcDst { src: 128, dst: 128 });
renderer.update_indexed_sprite(item_id, m)?;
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

### 3.8 Layers, Camera & Parallax

The renderer exposes simple **layers with transforms**. Camera and parallax logic live in your game helper layer — it computes a `Transform2D` per layer (or per element via meshes) and pushes it via `set_layer_transform`.

```rust
let world_layer = renderer.create_layer(LayerConfig { priority: 0 })?;
let hud_layer   = renderer.create_layer(LayerConfig { priority: 100 })?;

// Camera applies only to world
renderer.set_layer_transform(world_layer, camera_transform)?;
renderer.set_layer_transform(hud_layer,   Transform2D::identity())?;

// Background (world layer)
let bg_item   = renderer.create_sprite(
    SpriteSource::Image(bg_image_id),
    SpriteInit { layer: world_layer, ..Default::default() },
)?;

// Character (world layer)
let char_item = renderer.create_indexed_sprite(
    char_variant,
    SpriteInit { layer: world_layer, ..Default::default() },
)?;

// HUD elements (fixed on screen)
let score_text = renderer.create_text(TextInit {
    string:  "Score: 999".to_string(),
    font:    font_id,
    options: TextOptions::default(),
    layer:   hud_layer,
    ..Default::default()
})?;
```

**Key points (matching Godot's `RenderingServer`):**
- `set_layer_transform(layer, transform)` only affects that specific layer.
- HUD layers never receive the camera transform.
- Any number of layers with arbitrary priorities.
- Game-specific parallax DSLs (per-element `delta`, `zoomdelta`, controllers, etc.) are implemented on top using per-element transforms or meshes — they are not renderer primitives. See Appendix A for a M.U.G.E.N example.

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
})?;
```

Meshes give you full control for skew, perspective, etc.

### 3.10 Text (TTF + Bitmap Fonts)

#### TTF

```rust
// `ttf_reader` is a `Box<dyn Read + Send>` from a CompletedLoad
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
    ..Default::default()
})?;

// Cheap update — reuses the glyph cache
let mut m = TextMutation::new(text_item);
m.set_text("K.O.");
renderer.update_text(text_item, m)?;
```

`TextMutation` supports `.set_text(...)`, `.set_color(...)`, `.set_spacing(...)`, etc.

For TTF, glyphs are rasterized once and packed into a texture atlas. For bitmap fonts, glyphs reference existing `atlas_region`s (or full images). Most text draws in a single batch.

---

## 4. Host Runner Example

```rust
loop {
    let tick_input = TickInput {
        frame,
        sampled_inputs:  input_source.sample_inputs(),
        completed_loads: loader.poll_completed(),
    };

    let output = host_adapter.tick(tick_input)?;

    loader.submit(output.load_requests);
    audio_runtime.apply(output.audio_events);
    apply_host_effects(output.host_effects);

    let samples = audio_runtime.mix_tick();
    audio_player.submit_interleaved_i16(&samples);

    host_adapter.sync(&mut renderer)?;
    renderer.render()?;

    frame += 1;
}
```

Standalone hosts may add an accumulator/catch-up around `tick`. Libretro calls this body once per `retro_run()`.

---

## 5. Summary — What the Team Should Review

**Current state (ready for feedback):**

- ✅ `HostAdapter` is the **default contract** for portable games targeting Libretro + Mobile + Web.
- ✅ Thin host-integration contract (`tick` + `sync` + save states).
- ✅ Retained-mode renderer with simple typed mutation methods (batching is internal).
- ✅ Safe graphics reset handling (IDs survive, GPU objects rebuilt on demand).
- ✅ `TaskRequest` deferred (only file loading in v1).
- ✅ Streaming content loading: `CompletedLoad` carries `Box<dyn Read + Send>`.
- ✅ All game-specific logic (coordinate systems, camera, parallax, HUD, asset formats) lives in helper layers (see Appendix A for M.U.G.E.N).

**Open questions for the team:**
- Is the `HostAdapter` scope correct (thin enough)?
- Are the renderer mutation commands sufficient?
- Should we bring back a minimal `TaskRequest` system later?
- Any missing convenience helpers?

Please review and give feedback. We can refine before moving to implementation.

---

## 6. Public API Signatures (Draft)

All APIs use `anyhow::Result` for errors.

### Core HostAdapter

```rust
pub trait HostAdapter {
    fn tick(&mut self, input: TickInput) -> anyhow::Result<TickOutput>;
    fn sync(&mut self, renderer: &mut Renderer) -> anyhow::Result<()>;
    fn on_graphics_reset(&mut self) -> anyhow::Result<()>;
    fn on_graphics_destroy(&mut self);
}

pub trait HostAdapterFactory {
    type HostAdapter: HostAdapter;
    fn create(config: HostAdapterConfig) -> anyhow::Result<Self::HostAdapter>;
}

pub struct HostAdapterConfig {
    // Reserved for future host→runtime configuration.
}

pub trait SaveStateHostAdapter: HostAdapter {
    fn serialize_state(&self) -> anyhow::Result<Vec<u8>>;
    fn deserialize_state(&mut self, bytes: &[u8]) -> anyhow::Result<()>;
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

pub struct AudioEvent {
    // e.g. PlaySound { id: SoundId, volume: f32, pitch: f32 }
}
```

### Loading

```rust
pub struct LoadRequest {
    pub id:   LoadRequestId,
    pub path: String,
    pub kind: LoadKind,
}

pub struct CompletedLoad {
    pub id:     LoadRequestId,
    pub result: anyhow::Result<Box<dyn std::io::Read + Send + 'static>>,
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

pub struct Renderer { /* ... */ }

impl Renderer {
    // --- Images ---
    pub fn create_image(&mut self, data: ImageData) -> anyhow::Result<ImageId>;

    pub fn create_indexed_image(
        &mut self,
        indices: Vec<u8>,
        width:   u32,
        height:  u32,
    ) -> anyhow::Result<IndexedImageId>;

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

    // --- Viewport & Layers ---
    pub fn create_viewport(&mut self, config: ViewportConfig) -> anyhow::Result<ViewportId>;
    pub fn create_layer(&mut self, config: LayerConfig) -> anyhow::Result<LayerId>;
    pub fn set_layer_transform(&mut self, layer: LayerId, transform: Transform2D) -> anyhow::Result<()>;
    pub fn set_layer_clip(&mut self, layer: LayerId, clip: ClipRect) -> anyhow::Result<()>;

    // --- Items: typed create + typed update ---
    pub fn create_sprite(&mut self, source: SpriteSource, init: SpriteInit) -> anyhow::Result<ItemId>;
    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> anyhow::Result<()>;

    pub fn create_indexed_sprite(
        &mut self,
        variant: PaletteVariantId,
        init:    SpriteInit,
    ) -> anyhow::Result<ItemId>;
    pub fn update_indexed_sprite(
        &mut self,
        item:     ItemId,
        mutation: IndexedSpriteMutation,
    ) -> anyhow::Result<()>;

    pub fn create_mesh(&mut self, init: MeshInit) -> anyhow::Result<ItemId>;
    pub fn update_mesh(&mut self, item: ItemId, mutation: MeshMutation) -> anyhow::Result<()>;

    pub fn create_text(&mut self, init: TextInit) -> anyhow::Result<ItemId>;
    pub fn update_text(&mut self, item: ItemId, mutation: TextMutation) -> anyhow::Result<()>;

    // --- Fonts ---
    pub fn create_ttf_font(&mut self, desc: TtfFontDesc) -> anyhow::Result<FontId>;
    pub fn create_bitmap_font(&mut self, desc: BitmapFontDesc) -> anyhow::Result<FontId>;
    pub fn update_bitmap_font(
        &mut self,
        font:     FontId,
        mutation: BitmapFontMutation,
    ) -> anyhow::Result<()>;

    // --- Frame ---
    pub fn render(&mut self) -> anyhow::Result<()>;
}
```

**Note:** Full mutation/init field listings will be expanded in the next iteration alongside the implementation.

---

## Appendix A: Implementing M.U.G.E.N on this Framework

This appendix shows how M.U.G.E.N-specific concepts map onto the generic primitives. **Nothing here is part of the framework core** — it lives in a M.U.G.E.N helper crate on top.

### A.1 SFF asset loading

SFF is M.U.G.E.N's sprite container format. It is **not** a renderer concern. Your asset layer parses an SFF and produces:

- raw indexed pixel buffers → `renderer.create_indexed_image(indices, w, h)`
- palette tables           → passed into `get_or_create_palette_variant`

```rust
let frame = sff_parser.read_frame("kfm.sff", /* group */ 5000, /* image */ 0)?;
let img   = renderer.create_indexed_image(frame.indices, frame.width, frame.height)?;
```

### A.2 P1 / P2 palette variants

Same character indices, different team colors, on screen at the same time:

```rust
let p1 = renderer.get_or_create_palette_variant(img, p1_palette, MaskPolicy::Index0Transparent)?;
let p2 = renderer.get_or_create_palette_variant(img, p2_palette, MaskPolicy::Index0Transparent)?;

let p1_item = renderer.create_indexed_sprite(p1, SpriteInit {
    layer:    world_layer,
    position: (200.0, 300.0),
    ..Default::default()
})?;
let p2_item = renderer.create_indexed_sprite(p2, SpriteInit {
    layer:    world_layer,
    position: (600.0, 300.0),
    ..Default::default()
})?;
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

---

**This is a draft.** Feedback from the team on naming, ownership, and missing pieces is welcome before finalizing the module structure.
