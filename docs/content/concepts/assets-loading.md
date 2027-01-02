+++
title = "Load a file"
weight = 110
+++

Suppose the player can choose which side of the screen to start on.
If the position file is missing, starting on the left is fine. If the
character picture is missing, the player can't see where to move.

Decide what your game can do without before you ask for either file.
The [complete loading screen](@/concepts/loading-screens.md) uses both
rules. Start with the [Quick Start](@/quick-start/_index.md) project
and its asset pack.

## Ask Now, Use Right Away

In `Game::new`, ask for each file once. Keep the returned **handle**
in your game struct. It's a way to refer to the request while work
continues and to the result afterwards.

| Call | Loads | Handle |
|---|---|---|
| `load_image` | PNG or JPEG pictures | `Image` |
| `load_image_in` | A picture packed into an atlas with the other pictures drawn alongside it ([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)) | `Image` |
| `load_audio` | WAV, OGG, or MP3 sounds | `Sound` |
| `load_ttf` | TrueType fonts (`.ttf`, `.ttc`) | `Font` |
| `load_binary` | Any file, as raw bytes | `BinaryAsset` |
| `load::<T>` | Your own file formats, read by your loader | `Handle<T>` ([Your own file formats](@/advanced/custom-asset-pipelines.md)) |

## Use A Handle Before It Is Ready

Here is the Quick Start's whole `new` method inside `impl Game for Course`.
Its `image` field has type `Image`. The renderer remembers the sprite,
skips its picture while it loads and can draw it once ready.

<!-- BEGIN COMPILED: load-first-image -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self { image })
    }
```
<!-- END COMPILED: load-first-image -->

A missing picture can leave you with an invisible character forever.
Keep the Quick Start's check in `frame`. It calls this helper with
`self.image` and the same path each frame.

<!-- BEGIN COMPILED: load-check-image -->

```rust
fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}
```
<!-- END COMPILED: load-check-image -->

A return value of `false` means try again next frame. The error branch
reports the path and stops play. To try this, close the game, rename
`assets/characters/beige_idle.png`, then run `cargo run --features native`.
Look for the original path in the terminal. Restore the name and restart.
If that fails too, check [the content folder](@/concepts/asset-paths.md).

For fonts use `ctx.renderer.font_status` and `font_error`. For sounds
use `ctx.audio.sound_status` and `sound_error`. A sound can wait for
loading, though the browser drops one-shot effects before audio unlocks.

## Loading Screens

To keep the player out of a half-built level, [wait for the level](@/concepts/loading-screens.md).
That also gives the renderer time to prepare pictures before the first move.

## Waiting For Data Before Going On

Unlike a sprite, your level builder needs actual data. For a custom
[loader](@/advanced/custom-asset-pipelines.md), match the result of
`ctx.assets.readiness(handle)?`. On `Loading`, return for this frame.
On `Failed(error)`, report the problem. On `Ready(data)`, build once
and change screens. A dependency can still fail independently, so check
each required file.

## When A File Is Missing

For raw bytes, the loading screen saves
`ctx.assets.load_optional_binary(SIDE)` in a field. Here `SIDE` names
`assets/side.txt`, a file you can add yourself. This helper goes beside
the game struct. Call it each loading frame until it returns a position.

<!-- BEGIN COMPILED: loading-side -->

```rust
fn read_side(ctx: &mut FrameContext<'_>, file: BinaryAsset) -> engine::Result<Option<f32>> {
    let x = match ctx.assets.binary_status(file)? {
        ResourceStatus::Ready => {
            let bytes = ctx.assets.take_binary(file)?;
            match std::str::from_utf8(&bytes)?.trim() {
                "left" => 96.0,
                "right" => 416.0,
                _ => anyhow::bail!("Expected left or right in {SIDE}"),
            }
        }
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(file)?.expect("failed load");
            if !error.is::<AssetNotFound>() {
                anyhow::bail!("{SIDE}: {error:#}");
            }
            96.0
        }
        _ => return Ok(None),
    };
    ctx.assets.unload_binary(file)?;
    Ok(Some(x))
}
```
<!-- END COMPILED: loading-side -->

Only `AssetNotFound` selects the default. An unreadable file or a word
other than `left` or `right` needs attention. Image, font and sound
error queries give messages. Use a binary or generic load when you need
to distinguish absence by type.

Optional loads (`load_optional_binary`, `load_optional_binary_range`
and `load_optional`) still fail on a miss. They log it at debug level.
Other failures still warn. A required load of the same missing file
later warns once. See [search several folders](@/reference/asset-not-found.md)
for a fallback that tries another path.

Matching live requests can share a handle, including a failed result.
Changing the atlas, range or output type can make a separate request.
A whole-file `take_binary` moves the buffer out **once across all copies**.
Unload the entry before requesting fresh bytes. Here the helper unloads
after either usable answer, so the game must stop calling it as soon
as it gets `Some`. See [who should unload](@/concepts/resource-lifetime.md).

## Where Files Come From

[Choose the content, player, program or mounted folder](@/concepts/asset-paths.md#where-files-come-from).

### Program files: `app://`

[Find program files on each host](@/concepts/asset-paths.md#program-files-app).

## Writing Paths

[Check separators, relative names and case](@/concepts/asset-paths.md#writing-paths).

## Player Content: `user://`

### What it is for

[List and inspect player files](@/concepts/player-content.md).

### Where players put the files

[Find the player folder on each host](@/concepts/player-content.md#where-players-put-the-files).

### Importing files in a browser

[Open the picker and refresh after an import](@/concepts/player-content.md#importing-files-in-a-browser).

## Finding Files Before Loading Them

[List a folder or check one entry](@/concepts/player-content.md#why-refresh-takes-two-steps).

Shipped web and Android package files use `asset-index.txt` for listings.
`cargo rge web` and Android packaging generate it. For a separate root,
run `cargo rge asset-index <dir>` after changing its files.

## Reading Part Of A Big File

[Check the first bytes of a pack](@/advanced/large-files.md#reading-part-of-a-big-file).

### What it really costs

[Compare the work each source does](@/advanced/large-files.md#what-it-really-costs).

### Reading several parts of one file

[Reuse a whole response](@/advanced/large-files.md#reading-several-parts-of-one-file).

### Android: store these files uncompressed

[Choose which APK entries to store uncompressed](@/advanced/large-files.md#android-store-these-files-uncompressed).

### At the end of a file

[Handle short reads and invalid offsets](@/advanced/large-files.md#at-the-end-of-a-file).

### Hosting on another domain

[Expose the reply headers](@/advanced/large-files.md#hosting-on-another-domain).

## Keeping Big Files Out Of Memory

[Choose when to map a file](@/advanced/large-files.md#keeping-big-files-out-of-memory).

### Where it maps

[Check for a copy](@/advanced/large-files.md#where-it-maps).

### Only for files that stay as they are

[Avoid changing a mapped file](@/advanced/large-files.md#only-for-files-that-stay-as-they-are).

## Your Own Archives: Mounting A Source

The engine reads no archive or compression format. If your game keeps
content in zip files, packs, or a format of its own, your code opens the
container and **mounts** it as a source. After that, every ordinary load
works inside it, and files loaded from it find their dependencies in it too.

A source answers each request synchronously. It gets no `FrameContext`,
and a slow read can hold up a browser frame. For a portable archive
source, load the archive first and hand its bytes to the source. Taking
a zip of levels the player
added as an example:

```text
 user://castle.zip ──load_binary──▶ bytes ──ZipPack::open──▶ mount("castle") ──▶ castle://level.json
```

```rust
// 1. Load the zip like any file.
self.zip = Some(ctx.assets.load_binary("user://castle.zip"));

// 2. On a later frame, once it has loaded, take its bytes, open it, and mount it.
if let Some(zip) = self.zip {
    match ctx.assets.binary_status(zip)? {
        ResourceStatus::Ready => {
            let bytes = ctx.assets.take_binary(zip)?;
            ctx.assets.unload_binary(zip)?;
            self.zip = None;
            ctx.assets.mount("castle", ZipPack::open(bytes)?)?;

            // 3. Load from it like from anywhere else.
            self.level = Some(ctx.assets.load::<Level>("castle://level.json"));
        }
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(zip)?;
            anyhow::bail!("loading castle.zip: {error:?}");
        }
        _ => {}
    }
}
```

`ZipPack` is your type. It implements `AssetSource`, which has three required
methods: `read(path)` returns a whole file, `probe(path)` describes one
entry, and `list(dir)` lists a folder. `read` and `list` return
`AssetNotFound` for a path the source does not have. Paths arrive without the `castle://`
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
        // Decompresses this entry only. A missing entry is `AssetNotFound`,
        // so loads from the pack can tell missing from broken.
        let mut file = match archive.by_name(path) {
            Err(zip::result::ZipError::FileNotFound) => return Err(AssetNotFound::new(path).into()),
            entry => entry?,
        };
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
        if !dir.is_empty() && !self.probe(dir)?.is_some_and(|entry| entry.is_directory()) {
            return Err(AssetNotFound::new(dir).into());
        }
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
  mounted. Each `read` decompresses one entry. `ctx.assets.unmount("castle")`
  removes the mount. Loads already started can keep the archive alive
  until they finish. Split very large archives or ship them unpacked.
- **Ranged reads.** A fourth method, `read_range(path, range)`, answers
  `load_binary_range` and is optional: by default it calls `read` and answers
  with the whole file, which is correct, and a game can
  [use all of it](#reading-several-parts-of-one-file), but it reads the whole
  file each time. Override it when your format can fetch just those bytes, such
  as an uncompressed entry you can seek into, and answer with
  `BinaryRange::new(range.start, bytes)`.
- **Mapped reads.** A fifth, `read_mapped(path)`, answers `load_binary_mapped`
  and is optional too: by default it calls `read`, and the game gets those
  bytes in memory. A source keeping the file in memory already can return
  them as `FileBytes::from(bytes)`.
- **Speed.** Sources run on load threads (and on the browser's main thread),
  so keep each call quick: build indexes in `open`, as above, not on every
  call.
- **Case.** With `AssetPathCase::Insensitive`, match names regardless of case
  (for example, key `sizes` by the lowercased path).
- **Names.** `user`, `app`, `http`, `https`, `file`, `data`, and `blob` cannot be
  used as source names.

Why the game loads the archive first: a source answers synchronously,
while reading player files in a browser is asynchronous, so a source cannot
reach into another source's files on every host. Loading the archive's bytes
through `ctx.assets` works the same everywhere.

## Your Own File Formats

Level files, dialogue scripts, and sprite sheet descriptions are formats of
your own. You can read them yourself from `load_binary` bytes, as above, or
write a **loader**: a function that turns a file's bytes into your own Rust
type. A registered loader runs in the background like the built-in ones,
can ask for the files the format refers to (the tileset picture a level
names), and makes `ctx.assets.load::<Level>("levels/1.json")` work.
[Your own file formats](@/advanced/custom-asset-pipelines.md) shows how, and the
[Custom Loader Sprite Sheet example](@/examples/custom-loader-sprite-sheet.md) is a complete
one.

**Next:** [Saving data](@/concepts/saving-data.md) keeps settings and progress
between sessions. [Freeing resources](@/concepts/resource-lifetime.md) explains
when to unload files.
