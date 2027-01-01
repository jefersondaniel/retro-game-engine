+++
title = "Assets And Loading"
weight = 110
+++

## Ask Now, Use Right Away

Games need files: pictures, sounds, fonts, level data. Reading a file takes
time, and a game that waited for each file would freeze. So the engine never
makes your code wait. You ask for a file and get a **handle** back at once,
like a ticket; the file loads in the background, and the handle starts
working when it is ready.

```rust
let player = ctx.assets.load_image("game/sprites/player.png"); // Image
let jump = ctx.assets.load_audio("game/sounds/jump.ogg");      // Sound
let font = ctx.assets.load_ttf("game/fonts/ui.ttf");           // Font
let level = ctx.assets.load_binary("game/levels/1.dat");      // BinaryAsset: raw bytes
```

| Call | Loads | Handle |
|---|---|---|
| `load_image` | PNG or JPEG pictures | `Image` |
| `load_image_in` | A picture packed into an atlas with the other pictures drawn alongside it ([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)) | `Image` |
| `load_audio` | WAV, OGG, or MP3 sounds | `Sound` |
| `load_ttf` | TrueType fonts (`.ttf`, `.ttc`) | `Font` |
| `load_binary` | Any file, as raw bytes | `BinaryAsset` |
| `load::<T>` | Your own file formats, read by your loader | `Handle<T>` ([Your own file formats](@/advanced/custom-asset-pipelines.md)) |

The paths are explained in [Writing paths](#writing-paths); the short
version is that they start from your game's content folder and use `/`.

## Use A Handle Before It Is Ready

You do not need to wait for a picture before using it. Make the sprite right
away; it shows nothing until the picture has loaded, then appears:

```rust
let image = ctx.assets.load_image("game/sprites/player.png");
let world = ctx.renderer.create_layer(LayerConfig::default())?;
let player = ctx.renderer.create_sprite(
    SpriteSource::Image(image),
    SpriteInit::new(world).position(vec2(48.0, 48.0)),
)?;
```

Text can also wait for a font. A playback can wait for a sound to load.
Before browser audio unlocks, one-shot effects are dropped. Looping
sounds and PCM streams wait.

Repeated loads share a live handle when they ask for the same path and
kind of asset with the same settings. A different atlas, binary range
or output type can give you a separate handle. Probes and directory
listings are fresh requests every time.

If a file is missing or broken, its sprite or sound never appears and the
engine logs a warning that names the file ([Logging](@/concepts/errors-logging.md#where-to-look)).
To react to a missing file in code, for example to look in another folder,
see [When a file is missing](#when-a-file-is-missing).

Files load on background threads on desktop and phones. In a browser,
PNG and JPEG decoding can run in Web Workers. If workers are unavailable,
decoding falls back to the main thread. Other loading work can also run
there between frames. A single large decode can delay a frame. For heavy processing, load
the bytes with `load_binary` and work on them in a
[background job](@/concepts/background-work.md).

## Loading Screens

A sprite appears late if its file is still loading. Once its picture is
ready, the first visible draw uploads it to the graphics chip (GPU), even
if that takes the frame over its
[texture budget](@/advanced/batching-performance.md#texture-budgets).
Showing many new pictures at once can make that frame slow.

A loading screen lets you do that work early. The budget spreads the
prewarm uploads over several frames:

1. Every frame of the loading screen, call `ctx.renderer.prewarm(&source)`
   for each sprite source the next scene needs. This asks the next render
   to upload its textures without drawing it. Pictures on the same atlas
   page share the page upload.
2. After those calls, wait for `ctx.renderer.has_pending_work()` to be
   false. Check that the required files loaded successfully before
   starting the scene. A failed file counts as finished.

A culled item does not cause a draw upload. The renderer can keep
items up to half a screen beyond a camera's view, so an off-screen
picture can upload before it becomes visible. Prewarm large pictures
during loading to keep that work off gameplay frames.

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

- the last render encountered an item or prewarm request waiting for a load;
- the host has not reported the last render yet, or that render put off
  a prewarm upload;
- a source requested for prewarming this frame is still waiting for
  loading or for its upload to be confirmed.

Hidden items alone do not keep the loading screen open. Request their
pictures explicitly if you need them for the next scene.

Call it after the frame's `prewarm` calls. Sources that failed to load count
as done, so the loading screen never waits forever; check asset errors
separately. Don't wait for `ctx.render_stats.deferred_texture_uploads` to
reach 0 instead: it only describes the previous frame, so it reads 0 on the
loading screen's first frame, and it does not see images that are still
loading.

## Waiting For Data Before Going On

Pictures and sounds can be used before they are ready, but some data cannot:
your game cannot build a level before it has read the level file. For those,
check the handle each frame until it is ready.

**Raw bytes** (`load_binary`): wait for `Ready`, then take the bytes:

```rust
// In the game struct: `level_file: Option<BinaryAsset>`.
if let Some(file) = self.level_file {
    match ctx.assets.binary_status(file)? {
        ResourceStatus::Ready => {
            let bytes = ctx.assets.take_binary(file)?; // a Vec<u8>
            self.level_file = None;
            self.start_level(ctx, &bytes)?;
        }
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(file)?;
            anyhow::bail!("level file could not be loaded: {error:?}");
        }
        _ => {} // still loading: try again next frame
    }
}
```

`take_binary` moves out a whole file's byte buffer. Taking a range can
require a copy. A take works once across all copies of the handle.
Unload the entry before loading it again. To read the bytes as a stream,
wrap them:
`std::io::Cursor::new(bytes)`.

**Your own formats** (`load::<T>`): `ctx.assets.readiness(handle)?` returns
`Loading`, `Ready(data)`, or `Failed(error)`:

```rust
match ctx.assets.readiness(self.level)? {
    AssetReadiness::Loading => {} // show the loading screen
    AssetReadiness::Ready(level) if self.world.is_none() => {
        // Copy what you need out of `level`, then build the world once.
        let layout = level.layout.clone();
        self.world = Some(World::build(ctx, &layout)?);
    }
    AssetReadiness::Ready(_) => {} // already built
    AssetReadiness::Failed(error) => anyhow::bail!("level failed: {error}"),
}
```

Build from ready data **once**: keep a flag or an `Option`, as above,
because the handle stays ready on every later frame and building again
would duplicate everything on screen.

**Pictures, sounds, and fonts** have the same kind of check when you need
it: `ctx.renderer.image_status(image)?`, `ctx.audio.sound_status(sound)?`,
`ctx.renderer.font_status(font)?`, each with a matching `_error` call.

## Where Files Come From

Every asset path names a **source**, chosen by its prefix:

| Path | Source | Who puts the files there |
|---|---|---|
| `sprites/hero.png` (no prefix) | The game's content | You, when you ship the game |
| `user://levels/castle/level.pak` | Player content | The player |
| `app://fonts/japanese.ttf` | Program files | You, beside the program |
| `pack://title.png` | A source your game mounted | Your code, for example from a zip file |

Every `load_*` call, probe, listing, and ranged read accepts all of them, so
the rest of the game does not care where a file came from.

**Game content** is what you ship. Each host serves it from its natural
place: the working directory on desktop, the `.app` bundle on iOS, the APK's
`assets/` on Android, the page's own address in a browser, and the folder of
the loaded content on libretro. To try other content without rebuilding,
start a desktop build with `--content <dir>` (or `RGE_CONTENT_DIR`). In a
browser, the page names where the content is with
`<meta name="rge-asset-base" content="./">`: the page `cargo rge web` writes
says "beside this page", so the game works at any address
([Browser games](@/advanced/web.md)).

**Player content** (`user://`) has a section of its own below.

### Program files: `app://`

Some files belong to the program rather than to the content it plays: a
large font for one language, a sound bank only some screens use. Compiling
them in makes every download carry them, even for players who never see
them. `app://` names files shipped beside the program instead, so a browser
fetches one only when the game asks for it:

| Host | `app://` is |
|---|---|
| Desktop | The executable's folder; `--app-dir <dir>` or `RGE_APP_DIR` picks another |
| iOS | `app/` in the `.app` bundle |
| Android | `assets/app/` in the APK |
| Browser | The page's own folder; `<meta name="rge-app-base" content="pkg/">` picks another |
| Libretro | None: a core is one library |
| PlayStation Vita | None |

On libretro and Vita an `app://` load fails with
[AssetSourceUnavailable](@/reference/asset-source-unavailable.md) rather than
`AssetNotFound`, so a game can fall back to a copy it compiled in only where
the host can't have the file, and still notice a build that forgot one.
A browser answers `app://` listings and case-insensitive lookups from an
`asset-index.txt` of its own, like the content's.

## Writing Paths

- Use `/` as the separator on every host. Backslashes, absolute paths, URLs,
  and empty components are rejected.
- A relative dependency without a source prefix stays in the parent's
  source. An explicit prefix chooses another root. A level loaded from
  `user://levels/castle/level.pak` that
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

An exact match wins. Without one, several matches that differ only in
case are ambiguous. Avoid shipping such names together. The load cache
also treats different spellings of the same path as one key.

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
  [`ctx.storage`](@/concepts/saving-data.md), not here.
- **The engine does not interpret the files.** Formats, folder layout, and
  what counts as a valid level pack are your game's rules.
- **There is no fixed list of files.** Your game discovers what is there with
  listings and probes ([Finding Files Before Loading Them](#finding-files-before-loading-them)).

### Where players put the files

`user://` uses a folder on hosts that provide one. The browser imports
files into private storage. Vita has no separate `user://` source.
Tell players where their files go:

| Host | `user://` is | What players do |
|---|---|---|
| Desktop | `user-content/` in the folder the game runs from; `--user-content <dir>` or the `RGE_USER_CONTENT` variable picks another | Copy files into that folder |
| iOS | The app's Documents folder | Copy files with the Files app or Finder |
| Android | The app's external files folder, `Android/data/<package>/files` | Copy files from a computer over USB |
| Libretro | `<frontend system folder>/<storage id>/`, only when the frontend supplies that folder and the game sets `storage_id` | Copy files into that folder |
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
| `ctx.assets.load_binary_range(path, 0..64)` | What are these bytes of the file? | Read a header or table of contents without loading the whole file ([more below](#reading-part-of-a-big-file)) |

They work like loads: each returns a handle that becomes ready on a later
frame. Probes and listings are fresh questions every time, so `unload` each
handle once you have read it.

```rust
// Frame 1: ask.
self.listing = Some(ctx.assets.list("user://levels"));

// Later frames: read the answer when it is ready.
if let Some(handle) = self.listing {
    let packs = match ctx.assets.readiness(handle)? {
        AssetReadiness::Loading => None,
        AssetReadiness::Ready(listing) => {
            Some(listing.directories().map(|dir| dir.name.clone()).collect())
        }
        AssetReadiness::Failed(error) if error.is::<AssetNotFound>() => Some(Vec::new()),
        AssetReadiness::Failed(error) => anyhow::bail!("listing levels: {error:#}"),
    };
    if let Some(packs) = packs {
        self.packs = packs;
        ctx.assets.unload(handle)?;
        self.listing = None;
    }
}
```

A missing file probes as "not found"; listing a missing folder fails. The
web origin and Android's APK cannot list their own files: they answer from an
`asset-index.txt` that `cargo rge asset-index <dir>` writes (`cargo rge web`
and Android packaging write it for you).

### When A File Is Missing

For binary and generic loads, you can distinguish a missing file from
other failures without probing first. Check the stored error for
`AssetNotFound`. The dedicated image, font and sound error queries
return messages, so use a binary or generic load when your fallback
depends on that distinction. That lets a game look for a file
in several places, such as the player's mods first and its own files
second, and move on only when the file is not there:

<!-- BEGIN COMPILED: reference-asset-not-found -->

```rust
/// Looks for a file in several folders, in order: the player's mods first,
/// then the game's own files. Start with `load_optional_binary` of the first
/// folder's file, then call it each frame with the handle of the current
/// attempt; a missing file moves on to the next folder, and any other
/// failure stops the search. Optional loads log no warning for a missing
/// file, so the search reports its own outcome, once.
pub fn find_in_folders(
    ctx: &mut FrameContext<'_>,
    folders: &[&str],
    name: &str,
    attempt: &mut (usize, BinaryAsset),
) -> anyhow::Result<Option<Vec<u8>>> {
    let (folder, file) = *attempt;
    match ctx.assets.binary_status(file)? {
        ResourceStatus::Ready => Ok(Some(ctx.assets.take_binary(file)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(file)?
                .expect("failed loads keep their error");
            if !error.is::<AssetNotFound>() {
                anyhow::bail!("{error:#}");
            }
            let Some(next) = folders.get(folder + 1) else {
                anyhow::bail!("{name} is in none of {folders:?}");
            };
            *attempt = (
                folder + 1,
                ctx.assets.load_optional_binary(&format!("{next}/{name}")),
            );
            Ok(None)
        }
        _ => Ok(None),
    }
}
```
<!-- END COMPILED: reference-asset-not-found -->

A missing file loaded with `load_binary` or `load` logs a warning, which is
how a mistyped path shows up. One place of a search is different: there, a
missing file is an expected answer, and the search reports what it found in
the end. `load_optional_binary`, `load_optional_binary_range` and
`load_optional` load the same way and keep the `AssetNotFound` error, but log
a missing file at debug level only; any other failure is still a warning. A
plain load of the same path later still warns about the miss, once.
A dependency requested through `LoadDeps` has its own handle. If that file
is missing, check the dependency's error. Its parent can still load.
If the loader itself returns `AssetNotFound` for a different path, the
parent load reports `AssetLoadFailed`.

## Reading Part Of A Big File

Some file formats begin with a table of contents that says where everything
is. For those, `load_binary_range` asks for the bytes you name. A menu can
usually read the title of each level pack without fetching the whole pack:

```rust
// Frame 1: ask for the first 64 bytes. Keep an Option<BinaryAsset>.
self.header = Some(ctx.assets.load_binary_range("levels/castle.pak", 0..64));

// Later frames: read the header once.
if let Some(header) = self.header {
    match ctx.assets.binary_status(header)? {
        ResourceStatus::Ready => {
            let bytes = ctx.assets.take_binary(header)?;
            ctx.assets.unload_binary(header)?;
            self.header = None;
            anyhow::ensure!(bytes.len() == 64, "short level header");
            // Read the header here.
        }
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(header)?;
            anyhow::bail!("loading level header: {error:?}");
        }
        _ => {}
    }
}
```

### What it really costs

The call looks the same everywhere, but what it does depends on where the file
lives. Most of the time it reads only those bytes. Three cases cost more, and
you can do something about each of them:

| The file is | What a ranged read does | What to do |
|---|---|---|
| On disk (desktop, iOS, RetroArch), or in `user://` | Reads only those bytes | Nothing |
| On a web server that supports `Range` (most production servers) | Downloads only those bytes | Nothing |
| On a web server that ignores `Range` | **Downloads the whole file, possibly once per read** | Keep what `take_binary_range` returns, below |
| In an APK, stored uncompressed | Reads only those bytes | Nothing |
| In an APK, compressed (the default) | Keeps memory low, but **decompresses everything before those bytes, on every read** | Store the file uncompressed, below |
| In a source you mounted, with no `read_range` of its own | **Reads the whole file, once per read** | Write `read_range`, or keep what `take_binary_range` returns |

`cargo rge web --serve` answers `Range` as production servers do.
`python3 -m http.server`, another common choice for testing a browser build,
ignores it. So a game that feels slow to load with such a server may be fine in
production, and the reverse is also possible if your real server does not
support it.

### Reading several parts of one file

`take_binary` gives you the requested part, shortened at the end of the file.
Check its length before reading a fixed-size header. When a server ignored
`Range`, the rest of the file has already arrived, and `take_binary` lets it go.
If you are about to read other parts of the same file, ask for everything with
`take_binary_range` instead:

```rust
// In the Ready arm above, in place of take_binary:
let read = ctx.assets.take_binary_range(header)?; // a BinaryRange
let bytes = read.get(0..64).unwrap_or_default();
if let Some(entry) = read.get(1_000..1_064) {
    // Already here: this source fetched more than the header.
}
```

`read.get(part)` returns the bytes if they are there and `None` if you still need
to load them. With a server that supports `Range`, you get the bytes you asked
for and nothing else, so nothing is lost by writing your code this way. The
[BinaryRange](@/reference/binary-range.md) reference has a complete reader. Measured
on a server that ignores `Range`, reading three parts this way made one transfer
of the whole file in both Chrome and Firefox; reading them one by one makes three
in Firefox.

A browser may already be holding the whole response outside your game's
memory. `take_binary` takes just the requested part. `take_binary_range`
takes everything fetched, which can be the whole file when the server
ignored `Range`. Take or unload the handle soon after it is ready.

### Android: store these files uncompressed

Android's packaging compresses most files in the APK. To reach a late part of a
compressed file, a read has to decompress everything before it, every time. So
it stays light on memory, but it can take almost as long as loading the whole
file. Reading 64 KiB near the end of a 32 MiB file, on low-end devices:

| The file in the APK | moto e5 play | An Android 5.1 device |
|---|---|---|
| Compressed to 57% of its size | 650 ms | 900 ms |
| Stored uncompressed | 1 frame | 1 frame |
| Loading the whole compressed file, for comparison | 800 ms | 1000 ms |

If your game reads parts of a file on Android, store that kind of file
uncompressed when you build the APK:

```bash
cargo rge apk --no-compress pak
```

The price is a bigger APK, so do this only for the files you read in parts.
Files you always load whole are better left compressed.

### At the end of a file

Reading ahead near the end of a file normally follows these rules.
In a browser, an HTTP 416 response can also produce `AssetRangePastEnd`
at exactly EOF when the file's size is unknown. Expose `Content-Range`
on a cross-origin server to let the engine distinguish these cases.

| The range | Result |
|---|---|
| Runs past the end (`90..200` of a 100-byte file) | Shortened: 10 bytes |
| Starts exactly at the end (`100..200`) | Empty: 0 bytes |
| Starts past the end (`150..200`) | Fails with [AssetRangePastEnd](@/reference/asset-range-past-end.md) |

Offsets that come from a damaged file are the usual cause of the last one. Test
for it with `error.is::<AssetRangePastEnd>()` to handle it apart from a network
error.

### Hosting on another domain

When the game's files come from another domain (a CDN, say), the browser hides
most reply headers from your game unless the server lets it read them. The
engine uses two to check ranged reads: `Content-Range`, to confirm the reply
starts where it asked and to learn the file's size, and `Content-Encoding`, to
notice a reply it cannot use. To allow both, have the server send:

```text
Access-Control-Expose-Headers: Content-Range, Content-Encoding
```

Without this, reads still work on a well-behaved server, but `file_length` is
`None` when the engine cannot find the size another way, and a reply from the
wrong offset goes unnoticed. The engine does notice a wrong offset when it can
read the header, and fails the load rather than hand your game the wrong bytes.

## Keeping Big Files Out Of Memory

A game that keeps a big file for a whole level, and reads pictures or sounds
from it as it goes, holds the whole file in its memory with `load_binary`. On a
phone with 1 GB of memory, a few such files are what gets a game closed.
`load_binary_mapped` loads the whole file too, but where it can, the engine asks
the system to *map* it instead: the file's bytes are read in when your game
touches them, and the system can drop them again when memory runs short, since
the file still has them. They don't count as your game's memory.

```rust
// Frame 1: ask for the file.
self.archive = ctx.assets.load_binary_mapped("levels/castle.pak");

// Later frames: the bytes, once they are there.
if self.pack.is_none() {
    match ctx.assets.binary_status(self.archive)? {
        ResourceStatus::Ready => {
            let bytes = ctx.assets.take_binary_mapped(self.archive)?;
            let header = bytes.get(..64)
                .ok_or_else(|| anyhow::anyhow!("short archive header"))?;
            // Read the header here.
            ctx.assets.unload_binary(self.archive)?;
            self.pack = Some(bytes);
        }
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(self.archive)?;
            anyhow::bail!("loading archive: {error:?}");
        }
        _ => {}
    }
}
```

`FileBytes` reads like a `&[u8]`, clones cheaply, and can move to another
thread. The mapping goes away with the last clone. `take_binary` and
`take_binary_range` refuse a mapped load (`BinaryAssetMapped`), on every
platform, so it is never copied into memory by mistake.

### Where it maps

| The file is | What you get |
|---|---|
| On disk where the host supports mapping, including disk-backed `user://` files | A mapping when available, otherwise bytes in memory |
| In an APK, stored uncompressed | A mapping |
| In an APK, compressed (the default) | A copy in memory, as `load_binary` makes |
| In a browser | A copy in memory: a browser can't map files |
| In a source you mounted, with no `read_mapped` of its own | A copy in memory |

`bytes.is_mapped()` tells which one you got. Where it says `false`, the file is
in your game's memory after all, so on the web and in a compressed APK a big file
is better [read in parts](#reading-part-of-a-big-file). On Android, store the
file uncompressed to have it mapped, as for ranged reads
([above](#android-store-these-files-uncompressed)):

```bash
cargo rge apk --no-compress pak
```

### Only for files that stay as they are

A mapped file must not change while your game holds it. If another program cuts
it short, your game crashes the next time it reads the missing part (on Linux,
macOS, Android and iOS), and Windows won't let anyone delete or replace the file
while it is mapped. That is fine for the game's own fixed content. Use
`load_binary` for a file the player or another program might edit while
the game is using it.

On a 32-bit device a mapping still takes address space: a few hundred megabytes
of mapped files fit, but drop the last level's `FileBytes` before mapping the
next level's. A mapping refused for want of address space fails the load rather
than read the whole file into the same space.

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
