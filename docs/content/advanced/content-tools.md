+++
title = "Index and load levels"
description = "Generate asset-index.txt, check a level against its entry and start a room through the game's asset queue."
weight = 21
+++

How does a game find the first level if it only knows the folder
name? A desktop game can ask the file system for a list. A browser
game can ask the engine the same question because you ship a list
of files with the game.

Start with the passing test and `01.level` from
[Data-driven games](@/advanced/content-driven-games.md) and the
[command line tools](@/advanced/cli.md). Append all three Rust
blocks to `src/lib.rs` in order. Keep the same dependencies. The
checkpoint is a library test that starts a room without a window.

## Generate the content index

From the project folder run

```sh
cargo rge asset-index content
```

Open `content/asset-index.txt`. With one LF line break after each
row, the file should contain

```text
# <size in bytes> <path>; written by cargo rge asset-index
10 assets/levels/01.level
```

Eight cells plus two line breaks take ten bytes. Two CRLF endings
give twelve bytes. Both files describe the same room. The path
starts **inside** `content/`. Indexing `content/assets` would drop
`assets/` from the entry and the game would ask for the wrong folder.

Use a folder containing only files you intend to share. The command
follows symbolic links, skips names starting with a dot and skips
files whose names start with `asset-index.txt`. Keep line breaks
out of file names because each line describes one file. Empty
folders have no entry.

## Check what the index says

This desktop test reads the index the way a host can. It asks for
the direct children of `assets/levels`, picks the first file ending
in `.level` and checks its recorded size against the actual bytes.

<!-- BEGIN COMPILED: level-index -->

```rust
const FOLDER: &str = "assets/levels";

fn first_level(list: &AssetListing) -> engine::Result<String> {
    let entry = list
        .files()
        .find(|file| file.name.ends_with(".level"))
        .ok_or_else(|| anyhow::anyhow!("{FOLDER}: no .level files"))?;
    Ok(format!("{FOLDER}/{}", entry.name))
}

#[test]
fn check_index() -> engine::Result<()> {
    use engine::host::sources::AssetIndex;
    let text = std::fs::read_to_string("content/asset-index.txt")?;
    let index = AssetIndex::parse(&text)?;
    let list = AssetListing::new(index.list(FOLDER, AssetPathCase::Exact)?);
    let path = first_level(&list)?;
    assert_eq!(path, "assets/levels/01.level");
    let bytes = std::fs::read(format!("content/{path}"))?;
    let entry = index.probe(&path, AssetPathCase::Exact)?.unwrap();
    assert_eq!(entry.size, bytes.len() as u64, "Stale size for {path}");
    assert_eq!(build_room(&path, &bytes)?.player, (0, 0));
    Ok(())
}
```
<!-- END COMPILED: level-index -->

Run `cargo test --lib check_index`. To try a stale index, add or
remove the final line break in `01.level`. The room still passes
`check_room`, but `check_index` should report a stale size. Run
the index command again and repeat the test. A same-size edit can
pass this check even if a cell is wrong. Keep both tests.

## Start the room in the game

Use `ctx.assets.list` in the game. The host decides where to get
the listing. [Asset listings](@/reference/asset-queries.md) sort
entries by name, so use `01.level`, `02.level`, …, `10.level` to
keep the intended order. `first_level` skips subfolders and uses
the exact lowercase suffix.

<!-- BEGIN COMPILED: level-game -->

```rust
enum Stage {
    Listing(Handle<AssetListing>),
    Reading(String, BinaryAsset),
    Playing(Room),
}

pub struct Course(Stage);

impl Course {
    fn advance(&mut self, assets: &mut Assets) -> engine::Result<()> {
        match &self.0 {
            Stage::Listing(handle) => {
                let choice = match assets.readiness(*handle)? {
                    AssetReadiness::Loading => return Ok(()),
                    AssetReadiness::Failed(e) => anyhow::bail!("Listing {FOLDER}: {e}"),
                    AssetReadiness::Ready(list) => first_level(&list),
                };
                assets.unload(*handle)?;
                let path = choice?;
                let file = assets.load_binary(&path);
                self.0 = Stage::Reading(path, file);
            }
            Stage::Reading(path, handle) => match assets.binary_status(*handle)? {
                ResourceStatus::Loading | ResourceStatus::Installing => {}
                ResourceStatus::Stale => anyhow::bail!("{path}: unloaded too soon"),
                ResourceStatus::Failed => {
                    anyhow::bail!("{path}: {:?}", assets.binary_error(*handle)?)
                }
                ResourceStatus::Ready => {
                    let bytes = assets.take_binary(*handle)?;
                    assets.unload_binary(*handle)?;
                    self.0 = Stage::Playing(build_room(path, &bytes)?);
                }
            },
            Stage::Playing(room) => {
                // Start movement and collision checks here.
                debug_assert!(!room.walls.contains(&room.player));
            }
        }
        Ok(())
    }
}

impl Game for Course {
    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        Ok(Self(Stage::Listing(ctx.assets.list(FOLDER))))
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        self.advance(ctx.assets)
    }
}
```
<!-- END COMPILED: level-game -->

Each call to `advance` does one stage of the work. While a request
is pending the game keeps its handle. Once the listing arrives,
the game keeps just the chosen path and releases the listing.
Once the bytes arrive, the game takes them, releases the file
handle and builds the room. A bad file returns an error from
`frame`. This example stops there. It has no retry menu or drawing
code.

## Test the two requests

This test acts as the host. It answers each request from the
`content` folder, then lets the game process the reply. Calling
`advance` before each reply also exercises waiting for the file.

<!-- BEGIN COMPILED: level-queue -->

```rust
#[test]
fn start_level() -> engine::Result<()> {
    use engine::host::{serve_request, sources::DirectorySource, RuntimeBuilder, ServedSources};
    let source = DirectorySource::new("content", AssetPathCase::Exact);
    let mut assets = RuntimeBuilder::new()?.take_assets()?;
    let queue = assets.load_channels().unwrap();
    let mut game = Course(Stage::Listing(assets.list(FOLDER)));
    for path in [FOLDER, "assets/levels/01.level"] {
        game.advance(&mut assets)?;
        let request = queue.requests.try_recv()?;
        assert_eq!(request.path, path);
        let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
        let reply = serve_request(&request, ServedSources::content(&source), deps);
        queue.completions.send(reply).unwrap();
        assets.prepare()?;
        game.advance(&mut assets)?;
    }
    let Stage::Playing(room) = game.0 else {
        anyhow::bail!("Room never started")
    };
    assert_eq!(room.enemies, [(1, 1)]);
    Ok(())
}
```
<!-- END COMPILED: level-queue -->

Run all three checks together.

```sh
cargo test --lib
```

Look for `check_room`, `check_index` and `start_level` to pass.
The last test checks the two requested paths and the enemy in
the running room. It can pass with a missing index because the
directory source lists files directly.

## Ship the same paths

Web and Android package builds generate their own indexes. When you
use this code in a runnable game, keep its launcher and export macro. To
select this example's folder for packaging, add this to `Cargo.toml`.

```toml
[package.metadata.rge]
content-root = "content"
assets = ["assets"]
```

For [separate web hosting](@/advanced/web.md#keep-the-index-beside-the-content),
publish `asset-index.txt` beside `assets/` and point the content
base at their parent. Regenerate and upload the index whenever
files change. Reload the page after updating it because the web
host remembers the index lookup, even a failed one.

If a known path loads but listing fails, check that the index URL
returns the text above. An exact file read can work without an
index. A browser listing needs one. If the listing succeeds but
the file fails to load, check that the upload includes the file
itself with the spelling in the index.
