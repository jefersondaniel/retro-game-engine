+++
title = "Package your Vita game"
weight = 123
+++

Turn the [Quick Start](@/quick-start/_index.md) library into
`my-game-vita.vpk`. Your desktop and browser launchers stay as they
are. Vita uses a separate program and a build script outside `cargo rge`.

| Evidence | Scope |
| --- | --- |
| Artifact checked | The Quick Start library and published crates built outside the engine checkout with tools unpacked from a local archive of the release tag. The VPK contained the program, title information, character and notices. |
| Run in an emulator | The character appeared near the left on blue. The game was still running after 18 seconds. The tester [unpacked the VPK directly](@/advanced/playstation-vita.md) into the emulator's app folder. |
| Untested | Downloading the release archive, installing through the emulator's menu and running on a physical console. |

## Get the tools

Use x86_64 Linux with Rust installed through rustup, Git, Bash,
Python 3.11, curl, tar, bzip2 and unzip. Start in the **parent**
of `my-game`. Keep this terminal open for all the commands.

Download **Source code (tar.gz)** from the
[release](https://github.com/jefersondaniel/retro-game-engine/releases)
matching your `rge-engine` version. Save it beside `my-game` under the filename in the next step.
Run the [two archive commands](@/advanced/playstation-vita.md#build-your-own)
to set `tools` and unpack it. Keep the whole folder. The script reads
linker settings, patches and licence texts elsewhere in the archive.

Install the SDK into a new folder. The installer checks the download's
checksum. If you already have that SDK, skip the first line and set
`VITASDK` to its absolute path. The last two lines read the required
nightly from the script and install the standard library source.
The script builds that library for Vita.

```sh
"$tools/scripts/vita/install_sdk.sh" "$PWD/vitasdk"
export VITASDK="$PWD/vitasdk"
export PATH="$VITASDK/bin:$PATH"
nightly=$(grep -oE 'nightly-[0-9-]+' "$tools/scripts/vita/build.sh" | head -1)
rustup toolchain install "$nightly" --component rust-src
```

## Make the program

Create `my-game/vita/src`. Put this in `my-game/vita/Cargo.toml`.
Replace the repository address with the source of your game before
sharing it.

```toml
[package]
name = "my-game-vita"
version = "0.1.0"
edition = "2021"
repository = "https://github.com/me/my-game"

[package.metadata.rge]
content-root = ".."      # the folder your asset paths start from

[package.metadata.rge.vita]
title-id = "MYGM00001"   # four capital letters and five digits
label = "My Game"        # the name on the home screen

[workspace]
```

Append the [dependency table](@/advanced/playstation-vita.md#build-your-own)
to that same file. Include the two extra pins only for networking.
The empty `[workspace]` gives this program its own lock file.
It depends on the game one folder up. The host is in beta and its
API can change.

Give each game a unique `title-id` and keep it across updates.
An installer can replace another program with the same ID even if
the label differs. The package version above becomes `00.01`.
Only the first two numbers count and each must fit in two digits.

Put this in `my-game/vita/src/main.rs`.

<!-- BEGIN COMPILED: vita-launcher -->

```rust
#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<my_game::Course>()
}

#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("Build this launcher for Vita.");
}
```
<!-- END COMPILED: vita-launcher -->

For another game, change `my-game` in the dependency table and
`my_game::Course` in the launcher to match its library and public
game type. The second `main` lets ordinary development tools open
the package on your computer. It cannot start the game there.

## Build the package

Run the first command once. Keep the resulting `vita/Cargo.lock`
with the launcher. Repeat the second command after changing the game.

```sh
cargo generate-lockfile --manifest-path my-game/vita/Cargo.toml
"$tools/scripts/vita/build.sh" --game my-game/vita
```

The build uses the release profile and requires a current lock file.
It keeps symbols until conversion and enables panic unwinding for the
[error screen](@/advanced/playstation-vita.md#when-the-game-ends-with-an-error).
Cargo may warn that it dropped `cdylib`. The launcher can still link
the Quick Start's `rlib`. Look for the final title ID and VPK path.

For a launcher already in a larger workspace, pass the workspace
directory and `-p my-game-vita`. Put feature choices after `--`,
for example `-- --features cheats` if the launcher defines that
feature. These options also reach Cargo's dependency queries.
Use `CARGO_BUILD_JOBS` to limit parallel work.

## Inspect the VPK

```sh
vpk="${CARGO_TARGET_DIR:-my-game/vita/target}/vita/my-game-vita.vpk"
unzip -t "$vpk"
unzip -l "$vpk"
unzip -p "$vpk" THIRD-PARTY-NOTICES.txt | less
```

Use the printed path if Cargo has a custom output directory.
Check these entries among the files listed.

```text
my-game-vita.vpk
├── eboot.bin                         program
├── sce_sys/
│   ├── param.sfo                     title ID, label, version, memory request
│   └── icon0.png                     only with a custom icon
├── assets/
│   └── characters/beige_idle.png     image the first frame needs
└── THIRD-PARTY-NOTICES.txt           library licences and rebuild steps
```

Missing character? `content-root` is relative to the launcher's
manifest. With `".."` it points to `my-game`. The script includes
`assets` if present. For more folders set `assets = ["assets", "levels"]`
under `[package.metadata.rge]`. This replaces the default. Hidden
entries are skipped and links are followed, so check what you ship.
For external files see [memory card content](@/advanced/playstation-vita.md#files-the-player-copies).

For an icon add `icon = "vita-icon.png"` under
`[package.metadata.rge.vita]`. Put it beside the launcher manifest.
Use a non-interlaced 128×128 PNG with an 8-bit palette and no
transparency. The script checks the format before compiling and
suggests a conversion command for a bad image.

[Install the VPK in the emulator](@/advanced/playstation-vita.md#in-the-emulator).
Choose **My Game**. Compare it with the Quick Start picture. Look for
a stationary character near the left against blue. This first game
has no movement or sound. Check any error for the exact asset path.

## Pick a size that fits the screen

The screen is 960×544. Pixel art looks even only at a whole scale:

| `internal_resolution` | Scale | Bars |
|---|---|---|
| 480×272 | 2x | None: the best fit for pixel art |
| 320×180 | 3x | 2 pixels above and below |
| 960×544 | 1x | None |
| 640×360 | 1.5x, uneven | 2 pixels above and below |
| 320×240 | 2.27x, uneven | About 117 pixels at each side |

[Viewport and projection](@/concepts/viewport-projection.md) explains why, and
the setting that keeps the scale whole.

## Plan with the memory there is

The VPK requests extra main memory. Treat these as planning limits.
The actual allocation on a console remains unverified.

```text
Main memory requested (365 MiB)          Video memory (112 MiB)
├── Fixed heap (160 MiB)                 ├── Screen buffers (6 MiB)
│   Game data, files, decoded sound      └── Large textures
│   and images, engine allocations               │
├── Thread stacks                               │ if allocation fails
└── Small textures and overflow  ◄───────────────┘
```

The heap is **inside** main memory. Extra space above the usual
256 MiB helps with textures. It cannot grow the heap. The larger
request can also limit which system applications can open during play.
Textures smaller than 256 KiB go straight to main memory. Larger
ones, including exactly 256 KiB, try video memory first.

`ctx.available_heap_bytes` reports a startup estimate that stays
fixed. Subtract space for the engine, game and loading before sizing
a cache. For example, reading a 12 MiB file whole while decoding
32 MiB of pixels can require 44 MiB at once, even before the GPU
copy. A small compressed VPK tells you little about that peak.
[Read in parts](@/concepts/assets-loading.md#reading-part-of-a-big-file)
where possible. A failed allocation can end the program without
an error screen.

## Keep loading short

Measure on the storage you intend to use. Console timings are unknown.
Group small images on sheets, load behind a
[loading screen](@/concepts/assets-loading.md) and match filename
case exactly. Case-insensitive lookup can search each directory
on the way to the file.

## Licences

The SDK supplies a thread library under the GNU LGPL. When distributing
the game, provide what players need to relink it with a modified
library. Check the generated notices against the exact build. An
unpacked archive can leave only a repository address without a revision.
Supply the matching release. Outside Git the generated rebuild command
can also omit the launcher directory. Tell players to pass `--game my-game/vita`
from the parent directory for this layout. Check that the source link includes your changes. For private
source, arrange another way to meet the relinking requirements.

Supply the licences for your own game, local path dependencies and
assets separately. Review any build warning about computer paths
embedded in the executable before distributing it.
