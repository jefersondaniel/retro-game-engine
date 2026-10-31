+++
title = "Assets And Loading"
weight = 50
+++

## Three Responsibilities

Loading is split so I/O and parsing do not execute inside `Game::frame`:

1. `Assets` reserves typed handles, deduplicates requests, and dispatches bytes
   to loaders.
2. The host load pump fetches and parses data outside the game callback.
3. `Renderer` and `Audio` install subsystem-owned payloads between frames.

Game code sees synchronous calls that return handles immediately:

```rust
let image = ctx.assets.load_image(
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png",
);
let sound = ctx.assets.load_audio(
    "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg",
);
let font = ctx.assets.load_ttf(
    "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf",
);
let bytes = ctx.assets.load_binary("game/data.bin");
let stage: Handle<StageData> = ctx.assets.load("game/stage.def");
```

The built-in paths cover images, sounds, TTF fonts, raw binary data, and custom
`Asset` values. A handle is a key into a central store, not the loaded payload.

Native decodes on loader threads. The web host decodes built-in PNG and JPEG
images in Web Workers; fonts, sounds, and custom loaders still run on the
browser main thread from a time-budgeted queue, so one very large custom asset
can still delay a frame there. For heavy custom processing, load the bytes as
binary data and hand them to a [job pool](/concepts/background-work/).

## Submit And Forget

Create pending renderer/audio items directly from loading handles when the API
supports it:

```rust
let image = ctx.assets.load_image(PLAYER_PATH);
let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
let player = ctx.renderer.create_sprite(
    SpriteSource::Image(image),
    SpriteInit::new(layer).position(vec2(48.0, 48.0)),
)?;
```

The sprite exists immediately and draws nothing until the image is installed.
Likewise, `audio.play` can queue a still-loading sound when the host start gate
allows it. This avoids readiness plumbing for ordinary presentation resources.

Loads are deduplicated by normalized path and asset type. Loading the same PNG
as an image twice shares the request; loading the same path as another custom
asset type is a distinct route.

## Loading Screens

Submit and forget has one visible cost: a sprite shows up a few frames late
when its image is still loading, or when its texture is still waiting to be
uploaded to the GPU (hosts upload a limited amount per frame). Most scenery
can fade in like that. Content that must be on screen the very frame it is
first used, like a character's attack frames at the start of a round, goes
behind a loading screen:

1. Every frame of the loading screen, call `ctx.renderer.prewarm(&source)`
   for each sprite source the next scene needs. That uploads its texture
   without drawing anything.
2. When `ctx.renderer.has_pending_work()` is false, everything is on the
   GPU: start the scene.

```rust
// Every frame while the loading screen shows:
for source in &self.round_sprites {
    ctx.renderer.prewarm(source);
}
if !ctx.renderer.has_pending_work() {
    self.start_round(ctx)?;
}
```

`has_pending_work()` stays true while any of these holds:

- an image or font used by a sprite, mesh, text item, or prewarm request is
  still loading;
- the last frame put off a texture upload to a later frame;
- a source prewarmed this frame has not been uploaded yet, which is always
  the case on the loading screen's first frame.

Call it after the frame's `prewarm` calls. Sources that failed to load count
as done, so the loading screen never waits forever; check asset errors
separately. Don't wait for `ctx.render_stats.deferred_texture_uploads` to
reach 0 instead: it only describes the previous frame, so it reads 0 on the
loading screen's first frame, and it does not see images that are still
loading.

## Status, Failure, And Strict Readiness

Built-in renderer and audio owners expose status/error queries. Custom assets
have a single readiness match:

```rust
match ctx.assets.readiness(self.stage)? {
    AssetReadiness::Loading => {}
    AssetReadiness::Ready(stage) if self.scene.is_none() => {
        // Copy what construction needs, then end the readiness borrow.
        let setup = stage.setup.clone();
        self.scene = Some(self.spawn_stage(setup)?);
    }
    AssetReadiness::Ready(_) => {}
    AssetReadiness::Failed(error) => return Err(anyhow::anyhow!(error.to_string())),
}
```

Use strict readiness when timing or pure-data dependencies matter. Do not poll
an image before creating a sprite just because it is asynchronous; the pending
resource path already handles that case.

Materialize ready data once. A game-owned `Option`, screen enum, or preparation
state should transition from requested to active and retain the resources that
must later be destroyed. Re-running construction on every ready frame would
duplicate layers, items, or playback.

`BinaryAsset` is different: `take_binary` moves out its bytes once. All copied
aliases refer to the same one-shot payload.

## Asset Paths

Paths are virtual, host-owned, and root-relative to game content. Use `/` as the
separator. Absolute filesystem paths, URLs, backslashes, empty components, and
parent traversal are rejected. A custom loader uses `LoadDeps` for root or
parent-relative dependencies rather than opening platform files itself.

The host maps that virtual root to its environment. A launcher can mount a
directory, a web shell can choose a URL prefix, and another host can provide
packaged or frontend-mediated bytes. Game code and loaders keep the same path
vocabulary. If a content format has search rules, resolve candidates in helper
code but keep every candidate inside the mounted root.

## Custom Loaders

A custom `Loader` receives a seekable stream plus `LoadDeps` and returns pure
Rust data. It never receives `Renderer`, `Audio`, browser objects, filesystem
handles, or GPU handles. Register loaders through `Game::loaders()` before
`new` runs.

Dependencies can complete out of order. Store their handles in the parsed asset
and decide on the game thread when enough data is ready to construct retained
resources. [Custom Asset Pipelines](/advanced/custom-asset-pipelines/) walks
through that pattern.

For large archives, split parsing, dependency requests, and resource
materialization into explicit phases. A parsed archive can be ready before all
images/audio are installed, and a screen can become usable incrementally. Avoid
turning “load everything” into one frame of palette conversion, font creation,
texture upload, or mesh allocation.

**Next:** [Resource Lifetime](/concepts/resource-lifetime/) explains who owns
the central entries and what copying or dropping a handle does. Study
[Bouncing Sprite](/examples/bouncing-sprite/) for ordinary pending image/audio
use and [Custom Loader Atlas](/examples/custom-loader-atlas/) for dependencies.
