+++
title = "Configure and troubleshoot a core"
weight = 120
+++

Start with [a core and its content folder](@/tutorials/create-a-libretro-core.md).
Use this guide to choose a renderer, fit a small screen and check controls
and saves. If RetroArch cannot load the library itself,
[check the build target](@/advanced/libretro-targets.md) first.

| Evidence | What was checked |
|---|---|
| Feature observed | RetroArch 1.22.2 (Flatpak) drew the timed lesson's opening menu on a virtual Linux display using Mesa OpenGL 4.6. |
| Feature observed | A Linux test frontend using Mesa OpenGL ES 2 and 3 checked rendered pixels, RetroPad input, audio samples, graphics loss and Restart. |
| Feature observed | A separate CPU test with the timed lesson wrote a best time beside the content. The menu frames matched after reset and reload. |
| Run on hardware | Earlier RetroArch runs measured 1280×720 and 960×540 games on Cortex-A53 with Mali-450. Audio was heard on Cortex-A7 and Cortex-A53. |
| Unsupported | Frontend save states, rewind and run-ahead. |

The test frontend calls the library directly. It cannot tell you which
driver RetroArch will pick or whether sound reaches the speakers.

## What Is Different In A Core

| | In a core |
|---|---|
| Frame rate | 60 calls per emulated second, each with the same `dt`. `ctx.time.pacing()` is `Fixed { hz: 60 }`. Fast-forward and slow motion change the number of calls per real second. |
| Controls | RetroPad and frontend pointer input, no keyboard (`ctx.input.capabilities().has_keyboard()` is false). The frontend maps the player's real devices onto it, so hide your own controls screen. |
| Window and scaling | The frontend's. The core draws your game at its game resolution, or with fewer pixels on a smaller screen (see [Output size](#output-size)), and the frontend scales it; fullscreen, cursor, and keep-screen-on requests do nothing. |
| Screen orientation | The frontend's. A core cannot turn a phone's screen; RetroArch for Android follows the way the phone is held (with the phone's auto-rotate on) unless the player sets otherwise. See [Phones and screen orientation](#phones-and-screen-orientation). |
| Saves | By default, `ctx.storage` uses the frontend's save folder, falling back to the content folder when none is supplied. |
| Save states and rewind | Not supported by the core. |

## Packaging And Game Files

If the same core works from a terminal and loses its images from a menu,
check what the frontend opened.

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

The core resolves the marker to its real path before taking its parent.
A link to a marker in another folder therefore uses the original marker's
folder. Keep a real marker with each copy of the assets.

## Graphics Drivers

In RetroArch, set Settings > Drivers > Video to `gl` for OpenGL and
restart the frontend. Then load the game and open Quick Menu > Core
Options. These settings belong to the core.

| Option | When a change takes effect |
|---|---|
| Renderer | Close content and load it again. Restart alone keeps the current renderer. |
| Output size | Close content and reload. |
| Output quality | While playing, on the OpenGL path. |

For a comparison, choose **OpenGL**, reload and check the verbose log
for `retro-game-engine GL context:`. Then choose **CPU** and reload the
same scene. The core now sends pixels from memory without asking for
a graphics context. Both paths require the frontend to accept the
32-bit XRGB8888 pixel format. See [CPU rendering](@/advanced/cpu-renderer.md)
for differences in texture filtering and speed.

| Frontend context | Engine rendering path |
|---|---|
| Desktop OpenGL 2.1 compatibility or newer compatibility context | GLSL 1.20 baseline |
| OpenGL ES 2.0 | GLSL ES 1.00 baseline |
| OpenGL ES 3.x | GLES2-compatible rendering with GLSL ES 1.00 |
| Desktop OpenGL core profile | Unsupported |
| Vulkan or Direct3D | Unsupported |

**Auto** requests OpenGL. If the frontend rejects every request, the
core asks it to show a “drawing on the CPU” message and continues on
the CPU. Forced OpenGL fails in that case. If the frontend accepts a
request but never creates the context, Auto can wait without drawing.
Choose CPU explicitly to bypass that request.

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
| Auto (default) | Fit the reported screen where available, up to game resolution. Otherwise use game resolution |
| Game resolution | Always your game resolution, whatever the screen |
| 1280, 1024, 768, 640, 512, 384 (longest side) | Your game resolution made smaller, keeping its shape, until its longest side is at most that many pixels |

Your game does not notice: its coordinates, its logical viewport and the
pointer stay in game pixels, and sprites and text are drawn at the smaller
size the way they are on a small window elsewhere.

The core gets no screen dimensions from libretro. With OpenGL on Linux
and Android, Auto asks the frontend's EGL surface while the game runs:
a 1280x720 game on a 480x272 handheld is drawn at 480x270. Elsewhere
(desktop frontends drawing through GLX or WGL, macOS, iOS) and on the CPU
renderer, Auto is your game resolution; choose a number there to draw less.
Auto looks again after the frontend recreates its graphics and about once a
second, so turning a phone or resizing a window is followed within a couple
of seconds.

The window size can differ from the frame size. In the Flatpak trial,
RetroArch opened a 1280×720 window. The core logged `the screen's size
is unknown, drawing at the game's resolution`. It drew the scene at
640×360 even with Smooth selected. The frame already matched the game's
resolution, so there was no larger scene to draw.

On Cortex-A7 with Mali-400 MP2, a 1280×720 game ran at 15 frames a
second at full size in RetroArch 1.7.4. Drawing at 480×270 on the
480×272 screen brought that to 60. Older frontends can round the
largest frame size up substantially when reserving memory.

Auto starts small only with OpenGL on ARM devices running Linux or
Android. On the CPU, Auto starts at game resolution, so allow memory
for a full frame even on a small screen.

If the initial OpenGL frame is too small for the screen, the core
requests a larger maximum. RetroArch can restart its video driver at
that point, triggering a [graphics reset](#resets-and-shutdown).
Growing the game's logical viewport can also trigger a request.
If the frontend refuses, the core logs the refusal once and keeps
drawing within the agreed limit. It stops asking for more space for
that game. Even if the frontend refuses updates to the picture's shape,
each frame carries its own dimensions.

### Output Quality

When the frame is smaller than your game resolution, the core option
**Output quality** chooses how finely it is drawn, with OpenGL:

| Value | The scene |
|---|---|
| Fast | Drawn at the frame's size: quickest, and thin lines and letters lose pixels |
| Smooth (default) | Drawn at 1.5 times the frame on each side, then scaled down to it smoothly |
| Sharp | Drawn at twice the frame on each side, then scaled down |

The scene never exceeds the game's resolution. Compare the same small
letter in several places or watch a thin line as you scroll. At Fast,
missing rows and columns can break up strokes. Smooth and Sharp sample
more of the original picture while sending the same size frame to the
frontend.

That extra work costs up to 2.25 times as many scene pixels for Smooth
and four times as many for Sharp. On the same Cortex-A7 and Mali-400 MP2
setup, Smooth held 60 frames a second almost all the time. Sharp dropped
below 60 for half of a fight.

For speed, try Fast before reducing Output size. The CPU renderer always
uses Fast. If the graphics driver cannot allocate the larger image, the
core logs the failure and draws at Fast. You can still try Smooth if
Sharp failed.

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

To keep a game in landscape on a portrait phone, follow these steps.

1. Load the game.
2. Set Settings > Video > Output > Screen Orientation to `90 deg`.
3. Save it for this core only with Quick Menu > Overrides > Save Core
   Overrides. RetroArch writes the setting to
   `RetroArch/config/<core name>/<core name>.cfg` on the device's storage,
   where `<core name>` is the `title` in your `GameConfig`.
4. Close the game and load it again. On Android, RetroArch applies this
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

After Load Core, RetroArch's Load Content browser can hide your `.rge` file.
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
The host first tries to finish pending storage writes for up to five
seconds. It then creates the new session before dropping the old one.
When `Game::new` runs, the old game's workers may still be running and
the old game may still hold resources that only one session can use.
A failed or timed-out write can lose recent changes. Check important
saves during play.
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

### Test a save across two kinds of restart

Use the [finished timed lesson](@/tutorials/finish-the-game.md) for this
check. The Quick Start game has no progress to save.

1. Use a fresh save folder. Press RetroPad Start and follow the directions
   to collect all eight coins. Wait for `Saved` and note the best time.
2. Start another round and choose Quick Menu > Restart partway through.
   Look for the opening menu with the same best time. The unfinished
   round should be gone.
3. Close content, then load the same marker with the same core. Compare
   the record again. This checks a new session.

If the record disappears, check the frontend's save directory and the
game's `storage_id`. Changing the ID selects a different set of files.
With no save directory, a read-only content folder leaves the default
store nowhere to write. Give the frontend a writable save folder.
Renaming a marker alone doesn't give the game a new storage ID.

## Input and audio

These are the default RetroPad positions.

| RetroPad | Engine control |
|---|---|
| D-pad | Directional input |
| B / A / Y / X | PlayerButton A / B / X / Y (South / East / West / North) |
| L / R | PlayerButton C / Z (left / right shoulder) |
| L2 / R2 | Left / right trigger buttons |
| Right analog stick | Right stick X and Y axes |
| Select / Start | Select / Start |
| Left analog stick | Directional input through the shared 0.35 deadzone |
| L3 / R3 (stick clicks) | Left / right stick buttons, and also `SystemButton::Back` / `Menu` (the RetroPad has no system keys) |

The core polls enabled ports up to the game's player count. Each port
keeps its number. Unplugging player 2 leaves player 3 in place.
Only the first pointer on port 1 is read, even if the frontend reports
several touches. Players map their keyboard or gamepad onto the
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

[Build a core for another device](@/advanced/libretro-targets.md) covers
32-bit and 64-bit ARM, Linux linkers, Android builds and package checks.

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
