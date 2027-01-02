+++
title = "PlayStation Vita (experimental)"
weight = 122
+++

Try a ready-made game first. A VPK is an installable archive with
the program, its title and its files. You can test the demo without
a game build, then [package your own game](@/advanced/vita-package.md).

| Evidence | What it tells you |
| --- | --- |
| Run in an emulator | The demo drew the scene, a line of status text and a rotating gem. The [Quick Start package](@/advanced/vita-package.md) drew its character on blue. |
| Audio captured | A file contained music after a simulated button press. Nobody listened to it. |
| Unconfirmed | Simulated keys reached the demo inconsistently. Controls, jumping, pausing and resuming music, and sound playback remain unconfirmed. |
| Implemented | The host draws with GXM, reads the controls and sends sound to the system. Check each separately in your game. |
| Untested | No run on a physical console. Installation, memory, loading times and play on hardware remain open checks. |

Both runs used the corrected Vita3K build offline on a virtual
display. The emulator logged missing firmware modules and continued.
The tester unpacked both VPKs directly into the emulator's app folder,
so these runs did not test **File > Install Archive**.

## Play the demo

From the [release assets](https://github.com/jefersondaniel/retro-game-engine/releases),
download `rge-platform-demo-v…-vita.vpk`. Keep the filename with
your test results. The same package is intended for both routes below.

### In the emulator

Use the [corrected emulator build](https://github.com/jefersondaniel/Vita3K/tree/dynarmic-vqadd-vqsub-64)
used for engine testing. You may need to compile it yourself.
Vita3K 0.2.1 skips two processor instructions. The demo can start
even though calculations such as positions in Ogg music come out
wrong. Repeat sound or timing problems on the corrected build before
changing your game.

1. Follow the [emulator setup guide](https://vita3k.org/quickstart.html),
   including both firmware packages.
2. Choose **File > Install Archive** and select the VPK.
3. Start **rge platform-scene** from the list. For a game of your own,
   look for the label in its Vita manifest.

### Controls

Try these one at a time. A still picture only checks the first draw.

| Action | Check |
| --- | --- |
| Hold left, then right on the directional pad | Does the character walk in both directions? |
| Press Cross on the ground | Does the character jump? With sound enabled, listen for the jump too. |
| After music starts, press Circle twice a few seconds apart | Does the music pause and resume? |

### On a console

These are steps to try on a system already set up for homebrew.
See the [setup guide](https://vita.hacks.guide/) and use a
[file manager](https://github.com/TheOfficialFloW/VitaShell) that
can install VPKs. Check the title ID before replacing an installation.

1. Press **SELECT** in the file manager. For USB, connect the cable
   and open the memory card as a drive. If USB is unavailable or
   permission is denied, press **START** and set SELECT to FTP.
   Connect to the displayed address from the same network.
2. Copy the VPK into `ux0:data/` and close the connection.
3. Select the file on the console, confirm installation and look for
   **rge platform-scene** on the home screen. The build requests no
   extended permissions.
4. Launch it and repeat the control checks. Keep the installer until
   you know the game starts. To uninstall, use the home screen's
   delete action on the installed icon.

### If it does not work

Open an [issue](https://github.com/jefersondaniel/retro-game-engine/issues)
with the emulator build or console system version, the name of the file, and:

- **It does not install:** the code the installer shows, such as `0x8010113D`.
- **It shows an error text:** the file `ux0:data/rge/last-error.txt`, which has
  the same text if the screen names it, or else a photo.
- **It closes with an error, such as C2-12828-1:** what you were doing. The
  console leaves a file in `ux0:data/` whose name starts with `psp2core-`.
  It can contain information from your console, so say that you have it rather
  than attaching it.
- **The picture or the sound is wrong:** a photo or a short video.

## Build your own

Start with the [VPK recipe](@/advanced/vita-package.md). The two
release-specific pieces it uses are here. Keep the tools and
`rge-vita` on the same release as `rge-engine`.

<span id="make-the-program"></span>
<span id="build-the-package"></span>

Save the release source archive with the filename shown below.
Run these commands from the folder containing both the archive and
`my-game`. Then [install the tools](@/advanced/vita-package.md#get-the-tools).

<!-- x-release-please-start-version -->
```sh
tools=retro-game-engine-0.14.0
tar -xzf v0.14.0.tar.gz
```

Add these dependencies to `my-game/vita/Cargo.toml` after the
[launcher settings](@/advanced/vita-package.md#make-the-program).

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

With an unsupported version the build script stops and says which to write.
For a new launcher, write `main.rs` first. The `cargo generate-lockfile`
step in the packaging guide includes both pins. If you add these
pins to an existing launcher with a lock file, run `cargo update` in `vita`.

The script patches copies of those libraries. Cargo may warn about
their changed dependencies. Keep the nightly selected by the script.

Return to [the launcher](@/advanced/vita-package.md#make-the-program)
to write `main.rs` and build the package.

### Files the player copies

By default `engine_vita::run` reads from the installed package
(`app0:`). For player-supplied content, change the launcher's call to
`engine_vita::run_from::<my_game::Course>("ux0:data/my-game")`.
Copy the **whole** content tree there. The character now belongs at
`ux0:data/my-game/assets/characters/beige_idle.png`. There is no
fallback to packaged files and no separate `user://` or `app://` root.

Changing the call does not change packaging. Set `assets = []` under
`[package.metadata.rge]` in the launcher to exclude the files,
especially if you lack permission to distribute them.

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

The text of a panic names a source file. The build script tries to remove build directories from source paths, so it is a path such as `src/level.rs`.

A program that runs out of memory can still close without a word: Rust ends it at an
allocation that does not fit.

### What is different there

- One local player, with buttons, both sticks and one finger on the front panel. There
  is no keyboard, no rumble and no rear touch panel.
- Two players can be [connected over a network](@/concepts/networking.md), which has only
  been tried in the emulator. The link ends when the console sleeps. In Vita3K 0.2.1 the
  Two-Player Link example can stop after some seconds or minutes, because it runs both players'
  links in one program. We have not seen it with one link.
- `ctx.focused` is always true: the system stops the whole game while its menu
  is open.
- Saves are in `ux0:data/rge/`, in a folder named by your game's storage id.

## Prepare for distribution

<span id="give-it-an-icon"></span>
<span id="pick-a-size-that-fits-the-screen"></span>
<span id="plan-with-the-memory-there-is"></span>
<span id="keep-loading-short"></span>
<span id="licences"></span>

- [Check the package and icon](@/advanced/vita-package.md#inspect-the-vpk)
- [Choose a screen size](@/advanced/vita-package.md#pick-a-size-that-fits-the-screen)
- [Budget memory](@/advanced/vita-package.md#plan-with-the-memory-there-is)
- [Reduce loading time](@/advanced/vita-package.md#keep-loading-short)
- [Check licences and rebuild instructions](@/advanced/vita-package.md#licences)
