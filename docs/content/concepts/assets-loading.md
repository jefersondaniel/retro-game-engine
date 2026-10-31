+++
title = "Assets And Loading"
weight = 110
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
let stage: Handle<StageData> = ctx.assets.load("game/stage.json");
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

## Where Files Come From

Every asset path names a **source**, chosen by its prefix:

| Path | Source | Who puts the files there |
|---|---|---|
| `sprites/hero.png` (no prefix) | The game's content | You, when you ship the game |
| `user://levels/castle/level.pak` | Player content | The player |
| `pack://title.png` | A source your game mounted | Your code, for example from a zip file |

Every `load_*` call, probe, listing, and ranged read accepts all three, so
the rest of the game does not care where a file came from.

**Game content** is what you ship. Each host serves it from its natural
place: the working directory on desktop, the `.app` bundle on iOS, the APK's
`assets/` on Android, the page's own address in a browser, and the folder of
the loaded content on libretro. To try other content without rebuilding,
start a desktop build with `--content <dir>` (or `RGE_CONTENT_DIR`). A
browser game served under a subpath sets
`<meta name="rge-asset-base" content="/my-game/">`.

**Player content** (`user://`) has a section of its own below.

## Writing Paths

- Use `/` as the separator on every host. Backslashes, absolute paths, URLs,
  and empty components are rejected.
- A dependency a loader requests relative to its parent file stays in the
  parent's source: a level loaded from `user://levels/castle/level.pak` that
  asks for `tiles.png` gets `user://levels/castle/tiles.png`.
- `..` moves up a folder as long as it stays inside the source:
  `user://levels/castle/../shared/sky.png` is
  `user://levels/shared/sky.png`, but `user://../x` is an error.

**Upper and lower case.** By default names must match exactly, as on Linux,
Android, and the web. Content made on Windows often mixes case
(`Tiles.PNG` in one place, `tiles.png` in another). For such content, opt in
to case-insensitive lookup:

```rust
fn config() -> GameConfig {
    GameConfig {
        asset_path_case: AssetPathCase::Insensitive,
        ..GameConfig::default()
    }
}

// Now this finds `user://levels/Castle/Tiles.PNG`:
let tiles = ctx.assets.load_image("user://levels/castle/tiles.png");
```

An exact match wins, two files that differ only in case are an error, and
the same file asked for in different cases loads once.

## Player Content: `user://`

### What it is for

Some games let players bring their own files: levels they built, custom
skins, their own music, mods. Those files are not part of your build, and
every player has different ones. `user://` is the path prefix that means
"the folder where this player's own files are". Your game reads from it with
the same calls it uses for everything else:

```rust
let level = ctx.assets.load_binary("user://levels/castle/level.pak");
let tiles = ctx.assets.load_image("user://levels/castle/tiles.png");
```

Three things to keep in mind:

- **The game reads `user://`; it never writes to it.** Only the player adds
  files, by copying them in or, in a browser, by importing them (below).
  Save games and settings that your game writes belong in
  [`ctx.storage`](/concepts/saving-data/), not here.
- **The engine does not interpret the files.** Formats, folder layout, and
  what counts as a valid level pack are your game's rules.
- **There is no fixed list of files.** Your game discovers what is there with
  listings and probes ([Finding Files Before Loading Them](#finding-files-before-loading-them)).

### Where players put the files

`user://` is a real folder on every host except the browser, so players
add files with the tools they already have. Tell them where it is:

| Host | `user://` is | What players do |
|---|---|---|
| Desktop | `user-content/` in the folder the game runs from; `--user-content <dir>` or the `RGE_USER_CONTENT` variable picks another | Copy files into that folder |
| iOS | The app's Documents folder | Copy files with the Files app or Finder |
| Android | The app's external files folder, `Android/data/<package>/files` | Copy files from a computer over USB |
| Libretro | `<frontend system folder>/<storage id>/` (your `GameConfig::storage_id`) | Copy files into that folder |
| Browser | Private storage inside the browser, kept for your site between visits | Import files through your game, or drop them on the game |

On the desktop, mobile, and libretro hosts nothing else is needed: files
copied there are visible the next time your game lists the folder.

### Importing files in a browser

A web page cannot read the player's disk. The player has to choose the files
in the browser's file picker, and the engine then copies them into the
browser's private storage for your game, where `user://` finds them on this
and every later visit. Three pieces of the API take part:

- **`HostEffect`** is a request from your game to the host (the window, the
  browser) that the engine carries out after the frame. Your game pushes it
  onto `ctx.host_effects`; fullscreen and the mouse cursor work the same way.
- **`HostEffect::ImportUserContent(UserContentImport::Folder)`** asks the
  player to choose a folder. It arrives with its name and subfolders: a
  folder called `levels` becomes `user://levels/...`.
  **`UserContentImport::Files`** asks for one or more files instead; they
  arrive at the top of `user://` (`user://castle.pak`). Files dropped on the
  game canvas are imported the same way, without any code.
- **`ctx.assets.user_content_revision()`** is a number that goes up each
  time an import or drop finishes. Remember the last value you saw; when it
  differs, new files have arrived and you should list the folder again.

Browsers open a file picker only in direct response to a click or key press,
and your frame code never runs inside one. So the picker opens on the
player's **next** click or key press after you push the effect. Show a
prompt for that second press:

```rust
// The player selected "Add levels" in your menu:
ctx.host_effects.push(engine::HostEffect::ImportUserContent(
    engine::UserContentImport::Folder,
));
self.prompt = Some("Press any key to choose your levels folder");

// Every frame: new files arrived, so look again.
if ctx.assets.user_content_revision() != self.seen_revision {
    self.seen_revision = ctx.assets.user_content_revision();
    self.prompt = None;
    self.listing = Some(ctx.assets.list("user://levels"));
}
```

If the player cancels the picker, nothing happens and the revision stays the
same, so clear the prompt on your own "Back" as well. Importing a file with
the same name as one already there replaces it. There is no call to delete
imported files yet; players remove them by clearing the site's data in the
browser. On the other hosts the import effect does nothing and the revision
never changes, so show the folder from the table instead of an import
button.

## Finding Files Before Loading Them

Your own content is known ahead of time; player content is not. Three calls
look at files before (or instead of) loading them:

| Call | Answers | Typical use |
|---|---|---|
| `ctx.assets.list("user://levels")` | Which files and folders are here? | Build a menu with one entry per level pack |
| `ctx.assets.probe("user://levels/castle/level.pak")` | Does it exist? Is it a file or a folder? How big is it? | Skip a pack that is missing its main file |
| `ctx.assets.load_binary_range(path, 0..64)` | What are these bytes of the file? | Read a header or table of contents without loading the whole file |

They work like loads: each returns a handle that becomes ready on a later
frame. Probes and listings are fresh questions every time, so `unload` each
handle once you have read it.

```rust
// Frame 1: ask.
self.listing = Some(ctx.assets.list("user://levels"));

// Later frames: read the answer when it is ready.
if let Some(handle) = self.listing {
    if let Some(listing) = ctx.assets.get(handle)? {
        self.packs = listing.directories().map(|dir| dir.name.clone()).collect();
        ctx.assets.unload(handle)?;
        self.listing = None;
    }
}
```

A missing file probes as "not found"; listing a missing folder fails. The
web origin and Android's APK cannot list their own files: they answer from an
`asset-index.txt` that `scripts/asset_index.sh <dir>` writes (Android
packaging runs it for you).

## Your Own Archives: Mounting A Source

The engine reads no archive or compression format. If your game keeps
content in zip files, packs, or a format of its own, your code opens the
container and **mounts** it as a source. After that, every ordinary load
works inside it, and files loaded from it find their dependencies in it too.

A source cannot open files by itself: it only answers questions about the
files it already holds. So the game first loads the archive like any other
file, then hands its bytes to the source. Taking a zip of levels the player
added as an example:

```text
 user://castle.zip ──load_binary──▶ bytes ──ZipPack::open──▶ mount("castle") ──▶ castle://level.json
```

```rust
// 1. Load the zip like any file.
self.zip = Some(ctx.assets.load_binary("user://castle.zip"));

// 2. On a later frame, once it has loaded, take its bytes, open it, and mount it.
if let Some(zip) = self.zip {
    if ctx.assets.binary_status(zip)? == ResourceStatus::Ready {
        let mut bytes = Vec::new();
        ctx.assets.take_binary(zip)?.read_to_end(&mut bytes)?;
        ctx.assets.mount("castle", ZipPack::open(bytes)?)?;
        self.zip = None;

        // 3. Load from it like from anywhere else.
        self.level = Some(ctx.assets.load::<Level>("castle://level.json"));
    }
}
```

`ZipPack` is your type. It implements `AssetSource`, which has three required
methods: `read(path)` returns a whole file, `probe(path)` describes one
entry, and `list(dir)` lists a folder. Paths arrive without the `castle://`
prefix. This one uses the [`zip`](https://crates.io/crates/zip) crate as a
dependency of your game; this feature set reads ordinary zip files and also
builds for the web:

```toml
zip = { version = "8", default-features = false, features = ["deflate-flate2"] }
```

```rust
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Mutex;

pub struct ZipPack {
    /// The zip, still compressed, behind a lock: sources are shared between
    /// load threads, and reading a zip entry needs `&mut`.
    archive: Mutex<zip::ZipArchive<Cursor<Vec<u8>>>>,
    /// Every file's path and size, read once from the zip's table of contents.
    sizes: HashMap<String, u64>,
}

impl ZipPack {
    pub fn open(bytes: Vec<u8>) -> anyhow::Result<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        let mut sizes = HashMap::new();
        for index in 0..archive.len() {
            let entry = archive.by_index_raw(index)?; // the header only, no decompression
            if entry.is_file() {
                sizes.insert(entry.name().to_string(), entry.size());
            }
        }
        Ok(Self { archive: Mutex::new(archive), sizes })
    }
}

/// The last component of a path: entries are named like files in a folder.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl AssetSource for ZipPack {
    fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        let mut archive = self.archive.lock().unwrap();
        let mut file = archive.by_name(path)?; // decompresses this entry only
        let mut bytes = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn probe(&self, path: &str) -> anyhow::Result<Option<AssetEntry>> {
        if let Some(&size) = self.sizes.get(path) {
            return Ok(Some(AssetEntry::file(file_name(path), size)));
        }
        // Zips list files, not folders: a folder exists if a file is inside it.
        let folder = format!("{path}/");
        let is_folder = path.is_empty() || self.sizes.keys().any(|name| name.starts_with(&folder));
        Ok(is_folder.then(|| AssetEntry::directory(file_name(path))))
    }

    fn list(&self, dir: &str) -> anyhow::Result<Vec<AssetEntry>> {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let mut entries: Vec<AssetEntry> = Vec::new();
        for (name, &size) in &self.sizes {
            let Some(rest) = name.strip_prefix(&prefix) else { continue };
            match rest.split_once('/') {
                None => entries.push(AssetEntry::file(rest, size)),
                Some((folder, _)) if !entries.iter().any(|entry| entry.name == folder) => {
                    entries.push(AssetEntry::directory(folder))
                }
                Some(_) => {}
            }
        }
        Ok(entries)
    }
}
```

Some details:

- **Memory.** The zip stays in memory, compressed, for as long as it is
  mounted; each `read` decompresses one entry. `ctx.assets.unmount("castle")`
  frees it. This suits packs of tens of megabytes. Very large archives are
  better split, or shipped unpacked.
- **Ranged reads.** A fourth method, `read_range(path, range)`, answers
  `load_binary_range` and is optional: by default it calls `read` and copies
  the range out, which is correct but reads the whole file. Override it when
  your format can fetch just those bytes, such as an uncompressed entry you
  can seek into.
- **Speed.** Sources run on load threads (and on the browser's main thread),
  so keep each call quick: build indexes in `open`, as above, not on every
  call.
- **Case.** With `AssetPathCase::Insensitive`, match names regardless of case
  (for example, key `sizes` by the lowercased path).
- **Names.** `user`, `http`, `https`, `file`, `data`, and `blob` cannot be
  used as source names.

Why the game loads the archive first: a source answers synchronously,
while reading player files in a browser is asynchronous, so a source cannot
reach into another source's files on every host. Loading the archive's bytes
through `ctx.assets` works the same everywhere.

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
