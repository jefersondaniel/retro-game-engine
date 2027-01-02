+++
title = "Let players add files"
description = "List user:// files, import a pack in the browser and check its header again after a replacement."
weight = 113
+++

Give players a way to try a level without rebuilding your game. This
example lists the files they added, looks for `hill.pak` and checks
its first four bytes. It reports to the [log](@/concepts/errors-logging.md).
It draws nothing and needs no pictures or sound.

## Where players put the files

A plain path starts in the [content you ship](@/concepts/asset-paths.md).
The same name under `user://` starts in a separate place. Your game
reads from there. For progress and settings your game writes, use
[save storage](@/concepts/saving-data.md).

| Host | Where to put `hill.pak` |
| --- | --- |
| Desktop | In `user-content` under the working directory. Override it with `--user-content` or, in the absence of that option, `RGE_USER_CONTENT`. |
| Browser | Choose the file in the game or drop it on the canvas. The browser keeps a copy in private storage. |
| Android | In the app's external files folder, `Android/data/<package>/files`, if accessible. |
| iOS | In the app's Documents folder. |
| Libretro | In the folder named by `storage_id` under the frontend's system folder. Both settings are required. |

Vita has no separate player file source. On hosts with a folder, offer
a Refresh button. Copying a file there sends no event to the game.

## Try a replacement

Use the [Quick Start](@/quick-start/_index.md) manifest and launcher.
Replace `src/lib.rs` with the complete example below. From the project
folder, make an empty folder called `packs` and run the game.

```sh
mkdir packs
cargo run --features native -- --user-content packs
```

Look in the terminal for `No hill.pak here`. Save a plain text file
called `hill.pak` in `packs`, with just the four letters `HILL` and
no newline. Press Space. Look for `hill.pak (4 bytes)` and
`Header matches`. Replace the contents with `HI` and press Space
again. Check for `Incomplete header`. These messages appeared in order
on one x86-64 Linux computer with a virtual display and software rendering.
A matching header only identifies a possible pack. Check the remaining
data before using it as a level.

<!-- BEGIN COMPILED: pack-scan -->

```rust
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::A),
];

#[derive(Default)]
pub struct Course {
    revision: u64,
    refresh: bool,
    listing: Option<Handle<AssetListing>>,
    header: Option<BinaryAsset>,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Check a pack",
            storage_id: StorageId::new("org.example.pack-check"),
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(_: &mut FrameContext<'_>) -> engine::Result<Self> {
        Ok(Self {
            refresh: true,
            ..Self::default()
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let player = ctx.input.players().p1();
        if cfg!(target_arch = "wasm32") && player.a().pressed() {
            ctx.host_effects.push(engine::HostEffect::ImportUserContent(
                engine::UserContentImport::Files,
            ));
            engine::log::info!("Click the game to choose files");
        }
        let revision = ctx.assets.user_content_revision();
        if player.start().pressed() || revision != self.revision {
            self.revision = revision;
            self.refresh = true;
        }

        // Finish the old scan before asking for the same bytes again.
        if let Some(handle) = self.header {
            if inspect(ctx, handle)? {
                self.header = None;
            }
            return Ok(());
        }
        if self.refresh && self.listing.is_none() {
            self.refresh = false;
            self.listing = Some(ctx.assets.list("user://"));
        }
        let Some(handle) = self.listing else {
            return Ok(());
        };
        let found = match ctx.assets.readiness(handle)? {
            AssetReadiness::Loading => return Ok(()),
            AssetReadiness::Ready(entries) => {
                for file in entries.files() {
                    engine::log::info!("{} ({} bytes)", file.name, file.size);
                }
                entries.files().any(|file| file.name == "hill.pak")
            }
            AssetReadiness::Failed(error) => {
                engine::log::warn!("Cannot list player files: {error:#}");
                ctx.assets.unload(handle)?;
                self.listing = None;
                return Ok(());
            }
        };
        ctx.assets.unload(handle)?;
        self.listing = None;
        if found {
            self.header = Some(ctx.assets.load_binary_range("user://hill.pak", 0..4));
        } else {
            engine::log::info!("No hill.pak here");
        }
        Ok(())
    }
}

fn inspect(ctx: &mut FrameContext<'_>, handle: BinaryAsset) -> engine::Result<bool> {
    match ctx.assets.binary_status(handle)? {
        ResourceStatus::Loading | ResourceStatus::Installing => return Ok(false),
        ResourceStatus::Stale => anyhow::bail!("Stale pack handle"),
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(handle)?;
            engine::log::warn!("Cannot read hill.pak: {error:?}");
        }
        ResourceStatus::Ready => match ctx.assets.take_binary_range(handle) {
            Ok(read) => engine::log::info!("{}", check_header(&read)),
            Err(error) => engine::log::warn!("Cannot take header: {error:#}"),
        },
    }
    ctx.assets.unload_binary(handle)?;
    Ok(true)
}

fn check_header(read: &BinaryRange) -> &'static str {
    match read.get(0..4) {
        Some(b"HILL") => "Header matches",
        Some(bytes) if bytes.len() == 4 => "Unknown header",
        _ => "Incomplete header",
    }
}

engine::run!(Course);
```
<!-- END COMPILED: pack-scan -->

## Importing files in a browser

With the [web tools](@/advanced/web.md) installed, run `cargo rge web --serve`.
Open the served page and its console. Press Enter, wait for the prompt
in the log, then click the game. The frame asks for a picker and the
browser host waits for the next user gesture to open it. Choose
`hill.pak`. Check for the file name and header result without pressing
Space. Reload the same page to check the stored copy.

In a headless browser test on the same computer, the click triggered
the file chooser. The test supplied `HILL`, then imported `HI` under
the same name. Both imports refreshed the list automatically. After
reload, the game still found the two-byte copy and logged
`Incomplete header`. The test intercepted the chooser, so it did
not check its appearance. Leaving a third request unanswered caused
no error or new scan. Canceling the picker was untested.

- `Files` puts individual files at the root. Choosing the same name
  again replaces the copy. Editing the original requires another import.
- `Folder` keeps the selected folder name when the browser supplies
  relative paths. For a folder called `packs`, list `user://packs` and
  read `user://packs/hill.pak`. Dropping individual files on the canvas
  also works as an import. Use the folder picker for a directory tree.
- The browser separates copies by origin and storage ID. Games without
  an ID share `default` on the same origin. Changing the port changes
  the origin. Clearing site data can remove these files and saves too.
  The game has no API for deleting individual imports.

The host code leaves the revision unchanged on cancellation.
Give a menu its own way
to dismiss the prompt. Request the picker once per press. The web
host releases its one-use callback when the selection changes, so
canceling without a change leaves that callback allocated.

If opening storage fails, check the console for
`importing user content failed`. Once the host tries writing files it
advances the revision even if every write fails. Check the imported
count and warnings, then list again. An old copy may still be there.

## Why refresh takes two steps

A listing covers one directory. `files()` skips subfolders. Use
`directories()` for a pack per folder, or `probe` for one known path.
Read `entry()` on the ready probe. `None` can mean the path is missing
or the host couldn't access it. Desktop probes can return `None` when
they can't read file details, and browser probes can return it when
both file and folder lookups fail. If a probe finds no entry or a
listing fails, offer to retry. Show an empty menu only after a
successful listing finds no matching files or folders. Neither
operation needs an index for `user://`.

Each [query](@/reference/asset-queries.md) gets a fresh handle.
A second request for the same byte range can share the first handle,
even after a replacement. The example remembers a refresh during a
scan, finishes and unloads the old requests, then starts again. It
can briefly log an earlier result. A menu can discard that result
when another scan is due.

Next, [read a large file](@/advanced/large-files.md) to decide how
much of each pack to keep.
