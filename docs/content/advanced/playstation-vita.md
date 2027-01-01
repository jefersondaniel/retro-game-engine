+++
title = "PlayStation Vita (experimental)"
weight = 122
+++

The engine can run games on a PlayStation Vita. This is **experimental**: it
has been tested in the [Vita3K](https://vita3k.org) emulator, and never on a
real console. If you try it on one, please
[tell us how it went](https://github.com/jefersondaniel/retro-game-engine/issues),
whether it worked or not.

This page has two parts: installing the ready-made demo, and building a
package of a game.

## Play the demo

The demo is a small platform scene. Download it from the
[releases page](https://github.com/jefersondaniel/retro-game-engine/releases),
under **Assets**. The file for the Vita is `rge-platform-demo-v…-vita.vpk`. The
same file is for a console and for the Vita3K emulator.

### On a console

You need a PS Vita or PlayStation TV that can run homebrew. If yours cannot
yet, follow [vita.hacks.guide](https://vita.hacks.guide/) first. You also need
the file manager [VitaShell](https://github.com/TheOfficialFloW/VitaShell).

1. Download the `-vita.vpk` file on your computer.
2. Open VitaShell on the console and press **SELECT**. Depending on its
   settings, it shows an FTP address or connects by USB.
   - **USB:** connect the cable. The memory card appears on your computer as a
     drive. A PlayStation TV has no USB connection to a computer: use FTP.
     If VitaShell answers that it lacks permission, it runs in safe mode,
     where only FTP works: press **START** and set the SELECT button to FTP.
   - **FTP:** open the address it shows, such as `ftp://192.168.1.20:1337`, in
     an FTP program on a computer in the same network.
3. Copy the `.vpk` file to the memory card, for example into `ux0:data/`, and
   close the connection.
4. In VitaShell, go to the file, press the confirm button on it, and answer
   **Yes** to install it. It asks for no extended permissions.
5. Close VitaShell. **rge platform-scene** is now on the home screen. You can
   delete the `.vpk` file.

To remove the demo, hold your finger on its icon on the home screen and delete
it like any other application.

### In the emulator

1. Set up Vita3K with its
   [quickstart](https://vita3k.org/quickstart.html), including both firmware
   packages.
2. Choose **File > Install Archive** and pick the `-vita.vpk` file.
3. Start **rge platform-scene** from the list.

Vita3K 0.2.1 skips two of the processor's instructions. The demo starts there,
but some calculations come out wrong, such as positions in Ogg music. The engine
is tested with a
[corrected Vita3K](https://github.com/jefersondaniel/Vita3K/tree/dynarmic-vqadd-vqsub-64),
which you would have to build yourself.

### Controls

| Button | Does |
|---|---|
| Directional pad | Walk |
| Cross | Jump |
| Circle | Pause and resume the music |

### If it does not work

Open an [issue](https://github.com/jefersondaniel/retro-game-engine/issues)
with the model of your console, its system version, the name of the file, and:

- **It does not install:** the code VitaShell shows, such as `0x8010113D`.
- **It shows an error text:** the file `ux0:data/rge/last-error.txt`, which has
  the same text if the screen names it, or else a photo.
- **It closes with an error, such as C2-12828-1:** what you were doing. The
  console leaves a file in `ux0:data/` whose name starts with `psp2core-`.
  It can contain information from your console, so say that you have it rather
  than attaching it.
- **The picture or the sound is wrong:** a photo or a short video.

## Build your own

You need x86_64 Linux and Python 3.11. The build uses
[VitaSDK](https://vitasdk.org), the community's open development kit. Your game's
code does not change: the Vita gets a small program of its own beside it.

### Make the program

Put a package in your game's folder, for example in `vita/`:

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

It depends on your game and on `rge-vita`, in the version of your `rge-engine`. The
crate is in **beta**: its API can still change.

<!-- x-release-please-start-version -->
```toml
[dependencies]
anyhow = "1"
my-game = { path = ".." }
rge-vita = "0.14.0"
```
<!-- x-release-please-end -->

If your game uses [`rge-net`](@/concepts/networking.md), add two more lines there. These
libraries under it need a change to build for the Vita, and the engine has that change for
one version of each:

```toml
ring = "=0.17.14"
rtc-shared = "=0.21.5"
```

With any other version the build script stops and says which to write. After a change to
`[dependencies]`, run `cargo update` in `vita`, so that the lock file has it too.

and in `vita/src/main.rs`:

```rust
#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<my_game::MyGame>()
}

#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("this program is for the PlayStation Vita");
}
```

Choose a `title-id` no other program has, and keep it. The console takes a package with
the same one for a new version of the same program, and replaces it. The version
shown there is the first two numbers of the package's.

The `assets` folder of the content root goes into the package. If your game uses other
folders, list them as `cargo rge` has it:
`assets = ["assets", "levels"]` in `[package.metadata.rge]`. Hidden files stay out.

### Build the package

`cargo rge` does not package for the Vita yet. A script in the engine's repository
does. Take it from the release with the same version:

<!-- x-release-please-start-version -->
```bash
git clone --branch v0.14.0 https://github.com/jefersondaniel/retro-game-engine
retro-game-engine/scripts/vita/install_sdk.sh ~/vitasdk
export VITASDK=~/vitasdk
rustup toolchain install nightly-2026-09-01 --component rust-src

cargo generate-lockfile --manifest-path my-game/vita/Cargo.toml
retro-game-engine/scripts/vita/build.sh --game my-game/vita
```
<!-- x-release-please-end -->

It prints where the `.vpk` file is. If the program is a package of a larger workspace,
give the workspace's folder and the package: `--game my-game -p my-game-vita`. What
follows `--` goes to every Cargo command the script runs, so only options that choose
features or configuration belong there, such as `-- --features cheats`. For fewer build
jobs, set `CARGO_BUILD_JOBS`.

Your release profile may strip symbols: the script keeps them until the console's format is made. It may also say
`panic = "abort"`, but the script builds with `unwind`, which the
[error screen](#when-the-game-ends-with-an-error) needs.

If your game uses `rge-net`, expect a long warning from Cargo about the changed
dependencies of `ring` and `rtc-shared`. It is about later versions of Cargo, and the
script always builds with the same nightly.

### Pick a size that fits the screen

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

### Give it an icon

Name a picture in the Vita program's `Cargo.toml`, relative to its folder:

```toml
[package.metadata.rge.vita]
icon = "vita-icon.png"
```

It must be a 128×128 PNG with an 8-bit palette and no transparency, the only
kind the console takes. The build refuses any other and prints the command
that converts it. Without an icon, the system shows its own.

### Files the player copies

A game's files are normally in its package. If the player brings them instead,
for example because they are large or are the player's own, name a folder on the
memory card in the Vita program's `main`:

```rust
fn main() -> anyhow::Result<()> {
    engine_vita::run_from::<MyGame>("ux0:data/my-game")
}
```

It takes the place of the package: `assets/player.png` is then
`ux0:data/my-game/assets/player.png`, and nothing is read from the package. The
player copies the files with VitaShell, as they copied the package.

That folder holds everything the game loads, so your own assets have to be in it too, beside
the player's files: `user://`, which keeps the two apart on other hosts, is not available
on the Vita yet.

An `assets` folder in the content root still goes into the package. Set `assets = []` in
`[package.metadata.rge]` to leave it out, above all when the files are not yours to give away.

### When the game ends with an error

An error that `new` or `frame` returns, or a panic in them, is shown on the screen in
place of the game, until the player presses a button. For the first two seconds buttons
do nothing, as someone who is playing presses them all the time. The text begins with the game's
title, says whether it could not start or stopped, and gives your error with its
causes, so write errors the player can act on. With `run_from` it names the folder the
files are read from, and when that folder is missing it says so. The same text goes to
`ux0:data/rge/last-error.txt`, which the next error replaces. The screen names that file
only when it could be written.

A panic somewhere else does what it does on the other hosts: the engine logs it, and a
[worker](@/concepts/background-work.md#limits-and-failure) that panics is reported to
the game, which goes on.

When the saved-data state is dropped, including after a startup error or
an unwinding panic, the host tries to finish pending writes for up to
five seconds. A write can still fail or time out.

The text of a panic names a source file. The build script keeps the folders of your
computer out of the program, so it is a path such as `src/level.rs`.

A program that runs out of memory can still close without a word: Rust ends it at an
allocation that does not fit.

### Plan with the memory there is

A Vita program has two memories, and space in one is of no use to the other:

| Memory | Size | Holds |
|---|---|---|
| Main | 365 MiB | The heap, 160 MiB, for all your game and the engine allocate: files, decoded images and sounds, game data. Beside it, small images on the GPU, and large ones once video memory is full |
| Video | 112 MiB | Large images on the GPU, and 6 MiB of screen |

Programs usually get 256 MiB of main memory. The package asks for the larger amount, as many
do. According to [Unity's documentation](https://docs.unity3d.com/550/Documentation/ScriptReference/PlayerSettings.PSVita.PSVitaMemoryExpansionMode.ExpandBy109MB.html),
no other application can then run beside the game, and the web browser and the store
cannot open over it. We have not seen either amount on a console, only in the emulator.

The heap does not grow. When it is full the game ends, so a game that keeps much in
memory should ask how much there is. `ctx.available_heap_bytes` is `Some` on the
Vita, almost all of those 160 MiB, and the same for the whole run:

```rust
// Leave a quarter for what the plan does not count.
let cache = ctx.available_heap_bytes.map_or(DEFAULT_CACHE, |bytes| bytes / 4 * 3);
```

Reading a big file whole takes its size on top of what it is decoded into.
[Read a part of it](@/concepts/assets-loading.md#reading-part-of-a-big-file) instead.

### Keep loading short

Opening a file can be slow on the console: the author of a
[Godot port](https://github.com/WolffsRoom/godot4-psvita) measured about 150 ms for
each one on its memory card. We have not measured it for this engine. To be safe:

- Put small pictures together in one sheet instead of a file each.
- Load behind a [loading screen](@/concepts/assets-loading.md), not in the middle of play.
- Write asset paths in their exact case. `AssetPathCase::Insensitive` can search
  every folder on the way to a file.

### What is different there

- One player, with the buttons, both sticks and the front touch panel. There
  is no keyboard, no rumble and no rear touch panel.
- Two players can be [connected over a network](@/concepts/networking.md), which has only
  been tried in the emulator. The link ends when the console sleeps. In Vita3K 0.2.1 the
  Two-Player Link example can stop after some seconds or minutes, because it runs both players'
  links in one program. We have not seen it with one link.
- `user://` and `app://` files are not available.
- `ctx.focused` is always true: the system stops the whole game while its menu
  is open.
- Saves are in `ux0:data/rge/`, in a folder named by your game's storage id.

### Licences

A Vita program contains a thread library, pthread-embedded, under the GNU
LGPL. If you give your game to others, you must meet that licence. The
packages the build makes have a `THIRD-PARTY-NOTICES.txt` that names every
library inside, with its licence. For the LGPL it tells players how to build the program
with another version of that library, so it needs the address of your source:
`repository` in the program's `Cargo.toml`. If the source is not public, you must
give players what they need for that in another way. Your game's own licence is not in
the file, and neither is that of a crate you take from a folder of your own, such as a
changed copy: add those yourself.
