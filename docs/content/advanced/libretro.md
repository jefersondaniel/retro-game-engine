+++
title = "Libretro"
weight = 120
+++

RetroArch and other libretro **frontends** play games packaged as
**cores**: libraries the frontend loads and calls once per emulated frame,
handing them controller input and taking their picture and sound. Your game
becomes a core without code changes; the engine's libretro host connects
the frontend's calls to your `Game`.

Start with [Make a libretro core](@/tutorials/create-a-libretro-core.md) for a
first build. This page covers packaging, what the frontend controls, and
what to check when a core does not start.

## What Is Different In A Core

| | In a core |
|---|---|
| Frame rate | 60 calls per emulated second, each with the same `dt`. `ctx.time.pacing()` is `Fixed { hz: 60 }`. Fast-forward and slow motion change the number of calls per real second. |
| Controls | The RetroPad only; no keyboard (`ctx.input.capabilities().has_keyboard()` is false). The frontend maps the player's real devices onto it, so hide your own controls screen. |
| Window and scaling | The frontend's. The core draws your game at its game resolution, or with fewer pixels on a smaller screen (see [Output size](#output-size)), and the frontend scales it; fullscreen, cursor, and keep-screen-on requests do nothing. |
| Screen orientation | The frontend's. A core cannot turn a phone's screen; RetroArch for Android follows the way the phone is held (with the phone's auto-rotate on) unless the player sets otherwise. See [Phones and screen orientation](#phones-and-screen-orientation). |
| Saves | `ctx.storage` uses the frontend's save folder, falling back to the content folder when none is supplied. |
| Save states and rewind | Not supported by the core. |

## Packaging And Game Files

Build your game library with a `libretro` Cargo feature forwarding to
`engine/libretro` and `crate-type = ["cdylib", "rlib"]`. The existing
`engine::run!(MyGame)` line provides everything the frontend calls. Build the
library with `--features libretro` only, not together with `native`.

| Launch mode | Asset root |
|---|---|
| Load an `.rge` marker | The marker's parent directory |
| Start without content | `retro-game-engine` inside the frontend's system directory |

The `.rge` file can be empty: it only marks where the game's files are.
`ctx.assets.load_image("images/player.png")` then reads
`images/player.png` next to it. A game started without a content file reads
from the frontend's system folder instead, so it needs its files installed
there. For a game you distribute, ship a folder with the `.rge` file and the
assets beside it.

The core reads files directly from disk. A sandboxed frontend, such as the
Flatpak build of RetroArch, must be allowed to see the game folder (see the
tutorial's Flatpak command). Frontends that only allow file access through
their own virtual file system are not supported yet.

Files load on background threads, as on desktop, so a large file does not
stall a frame.

## Graphics Drivers

| Frontend context | Engine rendering path |
|---|---|
| Desktop OpenGL 2.1 compatibility or newer compatibility context | GLSL 1.20 baseline |
| OpenGL ES 2.0 | GLSL ES 1.00 baseline |
| OpenGL ES 3.x | GLES2-compatible rendering with GLSL ES 1.00 |
| Desktop OpenGL core profile | Unsupported |
| Vulkan or Direct3D | Unsupported |
| None of the above is offered | The CPU renderer, with no graphics context |

In RetroArch, pick the `gl` video driver (Settings > Drivers > Video). The
engine needs only the features of old OpenGL ES 2.0 hardware, so it runs on
low-end handhelds too.

When the frontend offers no OpenGL context the core draws on the processor
instead, and says so on screen, since that is slower. The core option
**Renderer** (Auto, OpenGL, CPU) chooses: see
[The CPU renderer](@/advanced/cpu-renderer.md).

The core hands the frontend a picture of your game's shape. RetroArch
scales it to the screen and adds its own borders; your
[projection setting](@/concepts/viewport-projection.md) and
[render resolution](@/concepts/viewport-projection.md) do not apply. If the
game changes its resolution, the frontend is told.

## Output Size

How many pixels the core draws each frame is the core option **Output
size**, read when content is loaded:

| Value | The frame |
|---|---|
| Auto (default) | No more pixels than the screen shows, and never more than your game resolution |
| Game resolution | Always your game resolution, whatever the screen |
| 1280, 1024, 768, 640, 512, 384 (longest side) | Your game resolution made smaller, keeping its shape, until its longest side is at most that many pixels |

Your game does not notice: its coordinates, its logical viewport and the
pointer stay in game pixels, and sprites and text are drawn at the smaller
size the way they are on a small window elsewhere.

A frontend never tells a core how large the screen is. With OpenGL on Linux
and Android, Auto asks the frontend's EGL surface while the game runs:
a 1280x720 game on a 480x272 handheld is drawn at 480x270. Elsewhere
(desktop frontends drawing through GLX or WGL, macOS, iOS) and on the CPU
renderer, Auto is your game resolution; choose a number there to draw less.
Auto looks again after the frontend recreates its graphics and about once a
second, so turning a phone or resizing a window is followed within a couple
of seconds.

This matters most on slow devices. The frontend allocates its picture for
the largest frame the core announces, and older RetroArch builds round that
up a lot: on a Mali-400 handheld with RetroArch 1.7.4, a 1280x720 game ran
at 15 frames a second drawn whole, and at 60 drawn at the screen's 480x270.
So on ARM devices Auto starts small, and when the screen turns out to be
larger the core asks the frontend once for larger frames, which makes
RetroArch restart its video driver; the game's graphics are rebuilt as in a
[graphics reset](#resets-and-shutdown). A game that later grows its logical
viewport past what was announced asks again the same way. If the frontend
refuses, the core keeps drawing as large as it allowed, says so once in the
log, and does not ask again for that game. A frontend that refuses to be
told a new frame size is told once and not again; each frame still carries
its own size.

### Output Quality

When the frame is smaller than your game resolution, the core option
**Output quality** chooses how finely it is drawn, with OpenGL:

| Value | The scene |
|---|---|
| Fast | Drawn at the frame's size: quickest, and thin lines and letters lose pixels |
| Smooth (default) | Drawn at 1.5 times the frame on each side, then scaled down to it smoothly |
| Sharp | Drawn at twice the frame on each side, then scaled down |

The scene is never drawn larger than your game resolution, and the frontend
gets the same frame whichever you choose. Drawn straight at a smaller size,
pixel art keeps only some of its rows and columns, so strokes break, the
same letter looks different in two places and slow scrolling shimmers;
drawn larger and scaled down, every row and column counts. Smooth draws
about 2.25 times the pixels of Fast and Sharp about 4 times: on a Mali-400
handheld with a 480x272 screen, a 1280x720 game held 60 frames a second
with Smooth nearly all the time, and dropped below it for half of a fight
with Sharp. A change applies at once, without reloading.

It applies whatever chose the frame's size, Auto or a number, so if you
lower Output size to make a slow device faster, set Output quality to Fast
too. The CPU renderer always draws as Fast. If the graphics driver cannot
make the larger picture, the core draws as Fast and says so in the log; a
smaller one, Smooth after Sharp, is still tried.

Text that must stay crisp drawn smaller can use `TextSnap::WhenMinified`:
its letters land on whole pixels only while the game is drawn smaller than
its game resolution (see [Text](@/advanced/advanced-text.md)).

## Phones And Screen Orientation

An Android app built from your game stays in landscape by default (see
[Android](@/advanced/android.md)). A core cannot do the same: libretro gives a
core no way to ask for a screen orientation, and its rotation request turns
only the picture, not the screen. RetroArch for Android follows the way the
phone is held. Held upright, a phone shows a landscape game at the top of the
screen with black below, where RetroArch leaves room for its touch controls;
turned sideways, with the phone's auto-rotate on, the game fills the screen.

A player who wants RetroArch to stay in landscape whenever your core runs:

1. Loads the game.
2. Sets Settings > Video > Output > Screen Orientation to `90 deg`.
3. Saves it for this core only with Quick Menu > Overrides > Save Core
   Overrides. RetroArch writes the setting to
   `RetroArch/config/<core name>/<core name>.cfg` on the device's storage,
   where `<core name>` is the `title` in your `GameConfig`.
4. Closes the game and loads it again. On Android, RetroArch applies this
   setting when it starts a game, not when it is changed in the menu.

From then on the game opens in landscape even with the phone held upright.
Two things to tell players:

- `90 deg` counts from the device's natural orientation. On a phone that means
  landscape. On a tablet or TV that is landscape when upright it would mean
  portrait, going by RetroArch's source (not tried on one): leave those at
  `Normal`.
- After the game is closed, RetroArch's menu stays in portrait, even with the
  phone turned sideways, until RetroArch is restarted or the game is loaded
  again.

## Loading The Game From The Frontend's Menu

After Load Core, RetroArch's Load Content browser hides your `.rge` file.
It shows only files whose extension appears in the description (`.info`)
files of the installed cores, and your core has none; the extension your
core declares itself counts only when "Filter by current core" is on.

A player turns it on once: Load Content > File Browser > Filter by current
core (also under Settings > User Interface > File Browser). RetroArch keeps
the setting, and with your core loaded the browser lists the `.rge` file. If
that does not help, turning off "Filter unknown extensions" on the same page
shows every file. Once the game has been loaded, it also appears in
RetroArch's history list, together with the core it ran with. These steps and
the ones for orientation were checked on RetroArch 1.22.2 for Android.

On Android, core description files live inside RetroArch's own app folder,
where a player cannot add one. On desktop RetroArch, whose info folder can be
written, a file named `<name>_libretro.info` with the line
`supported_extensions = "rge"` makes the browser list the file without the
setting, if the core library is named to match (`<name>_libretro.so`,
`.dylib` on macOS, `.dll` on Windows; Cargo's default output name
does not match). This comes from RetroArch's source and was not tried.

## Resets And Shutdown

**Graphics resets.** A frontend can recreate its graphics (for example when
the player changes video settings) without restarting the game. The engine
rebuilds everything it drew with; your sprites, images, and fonts keep
working, and `Game::on_graphics_reset` runs in case your game made anything
of its own.

**Soft reset** (Restart in RetroArch's menu) starts your game over.
The host drops the old runtime, tries to finish pending storage writes
for up to five seconds, and starts the game again. A failed or timed-out
write can lose recent changes. Check important saves during play.
Saved data uses the frontend's save folder or, without one, the content
folder.

**Save states, rewind, and run-ahead** in RetroArch's menu need a core that
can copy its whole state, which the engine does not do. They will not work
with your game; to offer saving, use [`ctx.storage`](@/concepts/saving-data.md).

**Workers.** [Workers](@/concepts/background-work.md) are threads. Unload
and soft reset wait up to thirty seconds for worker shutdown. A thread
can still process queued messages, so keep requests short and limit how
many you send. A thread still running when the frontend unloads the core
can crash the frontend.

## Input and audio

RetroPad input maps to the engine's portable controller positions:

| RetroPad | Engine control |
|---|---|
| D-pad | Directional input |
| B / A / Y / X | PlayerButton A / B / X / Y (South / East / West / North) |
| L / R | PlayerButton C / Z (left / right shoulder) |
| Select / Start | Select / Start |
| Left analog stick | Directional input through the shared 0.35 deadzone |
| L3 / R3 (stick clicks) | Left / right stick buttons, and also `SystemButton::Back` / `Menu` (the RetroPad has no system keys) |

Each frontend port is one player and keeps its number: if player 2 unplugs,
player 3 stays player 3. Mouse or touch pointer input works when the
frontend provides it. Players map their keyboard or gamepad onto the
RetroPad in the frontend's own menu; the core does not read the keyboard.

`ctx.rumble` goes through the frontend's rumble interface, on the port of the
slot. The interface sets a level and has no duration, so the core turns the
motors off itself when the frame clock passes the end of the rumble. If the
frontend pauses the core in the middle of one, the motors keep their level
until the core runs again; RetroArch stops them when it opens its menu.

The core runs at 60 frames per emulated second and mixes your sounds at the game's
sample rate, mono or stereo, into the frontend's audio.

Sounds use the desktop mixer. WAV files must fit the resident limits of
30 seconds and 8 MiB of decoded samples. Long OGG and MP3 music can
stream. Streaming uses threads, so the core needs
a frontend on an operating system with threads (any PC, phone, or Linux
handheld), not a bare-metal console.

## Building For ARM Handhelds

A core must be built for the CPU and operating system of the device that
runs the frontend: a core built on an x86 PC does not load on an ARM Linux
handheld. Add the Rust target, then build with a cross linker for it:

```sh
rustup target add aarch64-unknown-linux-gnu
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
  cargo build --release --features libretro --lib \
  --target aarch64-unknown-linux-gnu
```

The core is then in `target/aarch64-unknown-linux-gnu/release/`. Older
32-bit devices use `thumbv7neon-unknown-linux-gnueabihf` with a matching
`arm-linux-gnueabihf-gcc` linker:

```sh
rustup target add thumbv7neon-unknown-linux-gnueabihf
CARGO_TARGET_THUMBV7NEON_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc \
  cargo build --release --features libretro --lib \
  --target thumbv7neon-unknown-linux-gnueabihf
```

That target assumes NEON, the ARM vector instructions, and the 32 double
registers that come with them. Arm lets chip makers leave NEON out of most
32-bit cores, but nearly all chips in handhelds and boards include it. A few
older ARMv7 chips do not, such as Nvidia's Tegra 2 and Marvell's Dove and
Armada 370, and they have only 16 double registers. The NEON-free
`armv7-unknown-linux-gnueabihf` target is not known to reach them either:
both the code Rust builds for it and the standard library rustup installs
for it use 32 double registers. No other way to build for those chips has
been tried. The NEON target also compiles to Thumb-2 where
`armv7-unknown-linux-gnueabihf` compiles to ARM mode; what that changes for
speed has not been measured. The first Raspberry Pi and the Pi Zero are not ARMv7 at all but ARMv6, and need
`arm-unknown-linux-gnueabihf`. (`cargo check` with the same `--target`
checks the code without needing the linker.) These targets are Linux
handhelds; Android builds of RetroArch need an Android target instead.

A build that compiles has not yet been seen running: copy it to the device
and play it in the frontend there.

## When A Core Does Not Start

| Symptom | Check |
|---|---|
| The frontend refuses to load the core | The core was built for a different CPU or system than the frontend runs on |
| Black screen or "failed to load" right away | Video driver is `gl`; the frontend log names the OpenGL version it got. If the core option Renderer is set to OpenGL, a video driver without it fails the load: set it to Auto |
| The game loads and nothing is drawn | The frontend accepted an OpenGL request and never created the context. Set the core option Renderer to CPU |
| A message says "drawing on the CPU" and the game is slow | The frontend gave the core no OpenGL context; choose the `gl` video driver |
| The game is slow on a small handheld or TV stick | Set the core option Output quality to Fast, then Output size to a smaller number, such as 640 or 512; Auto can only see the screen with OpenGL on Linux and Android |
| The picture looks softer than the game | Output size is drawing fewer pixels than your game resolution: set it to Game resolution, or Output quality to Sharp |
| Thin lines and letters break up on a small screen | Output quality is Fast: set it to Smooth or Sharp |
| Images or sounds missing | The `.rge` file sits next to the game's files, and a sandboxed frontend can see that folder |
| Buttons do nothing | The frontend's controller settings for port 1 (Settings > Input) |
| The game stops with a message | Your `frame` returned an error; the message and the frontend log say which |

Turn on the frontend's log (Settings > Logging, verbosity on) to see the
engine's messages, including files that failed to load.

See [Portable games](@/advanced/portability.md) for keeping one game working
everywhere.
