+++
title = "Where can my game run?"
weight = 180
+++

## One Game, Five Platforms

You write the rules in Rust. A **host** opens a window or uses a page,
reads input and calls your game once per frame. Start with the row that
matters most to your players. A working host and a working installer
need separate tests. These results come from earlier builds. They tell
you which combinations have worked before. Check your own build on
the hardware you plan to support.

| Host | What has been tried | What still needs a check |
| --- | --- | --- |
| Desktop | Games ran on Linux and macOS. Tests on M1 captured frames and checked the audio callback. A Windows build ran under Wine and unit tests passed on Windows. | Windows graphics drivers on hardware |
| Browser | A game ran and performance was measured on 32-bit ARM with Mali-G52 and in a WebGL 1 web view on Mali-450. A separate headless test forced loss and recovery of the graphics context. | Touch controls and the corrected gamepad mapping on a phone. The phone test only recorded what the browser reported for a controller. |
| Android app | Installation, drawing, audio, pause and resume worked on Cortex-A7 with Mali-450, on Adreno 308 and on Mali-T720. Touch coordinates were checked on Mali-T720. On Adreno 506, the CLI installed and started the game. Injected touch and save recovery worked. [Sending a `MAIN/LAUNCHER` request with adb after a CLI start and an injected Home key lost the round](@/advanced/android.md#when-returning-starts-a-new-game). | Physical controllers (earlier tests used virtual pads), finger input, tapping the app icon and audible sound with this APK. |
| iOS | The CLI app launched in the Simulator. An earlier packaging tool produced an app that ran on A11 hardware. | Device signing and installation with this CLI, touch and audio on hardware. Controller support was only type-checked. |
| Libretro | Games ran on Cortex-A53 with Mali-450 at 1280 × 720 and 960 × 540, and on Cortex-A7 with Mali-400 MP2 on a 480 × 272 screen. Cores also drew on Cortex-A7 with Mali-450, Mali-T720 and Adreno 308. | Other frontends and combinations of CPU, GPU and video settings. Measure your game's speed at the resolution you plan to use. |

For libretro, the Cortex-A53 and Mali-450 tests measured speed and
memory use with OpenGL ES 2.0. Separate graphics tests covered GLES2
and GLES3. Testers heard audio on Cortex-A7 and Cortex-A53 and checked
screen orientation and loading from the frontend menu on Android.

## Is this engine right for me?

It's a good fit if you want to describe a 2D scene in code and keep one
set of rules across these hosts. For example, in the
[Quick Start](@/quick-start/_index.md) you choose a size for the game in
pixels. Here's the setting inside the game's `impl Game` in `src/lib.rs`.

<!-- BEGIN COMPILED: platform-config -->

```rust
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }
```
<!-- END COMPILED: platform-config -->

You can place a character at the same point in that 640 × 360 world on
two different screens. You create a sprite once and keep its ID to move it.
The engine remembers what to draw. You decide how the camera follows the
character and what should happen when the screen has a different shape.
See [how a frame works](@/concepts/engine-model.md) and
[how a game fits the screen](@/concepts/viewport-projection.md).

Try a small scene first if any of these choices matter to you.

- **How you build levels.** The course uses Rust files and a folder of
  art and sound. If you want to paint levels in an editor, plan how to
  [read the editor's data](@/advanced/content-driven-games.md). The
  packaging commands won't turn that data into a playable level for you.
- **How players get started.** Try getting from the title screen into a
  round and back using just a finger or just a controller. The host can
  report a tap. You supply the button to tap and decide what it means.
- **What happens on slower hardware.** Try your busiest scene with the
  [CPU renderer](@/advanced/cpu-renderer.md) if you rely on desktop or
  libretro fallback. Check frame time and look at scaled text and sprites.
  Nearest sampling can change the look of edges.
- **How you deliver updates.** Browser players can open a link. For a
  phone store release, budget for signing and distribution outside the
  commands below. If you need online play, read the
  [networking test limits](@/concepts/networking.md) separately.

## What will I give players?

Run these commands in the [game folder](@/advanced/host-integration.md).
For `cargo rge`, install the [command-line tool](@/advanced/cli.md).

| Destination | First build | What to take from the build |
| --- | --- | --- |
| [Desktop](@/advanced/desktop.md) including [Windows](@/advanced/windows.md) | `cargo build --features native` | Executable plus a separate copy of the content it loads |
| [Browser](@/advanced/web.md) | `cargo rge web` | Serve the entire export folder, including the page, scripts, WebAssembly and assets |
| [Android](@/tutorials/run-on-android.md) | `cargo rge apk` | Development-signed APK with assets, for testing |
| [iOS](@/advanced/ios.md) | `cargo rge ios` on macOS | Simulator app bundle by default. A device needs a separate build and signing. |
| [Libretro](@/tutorials/create-a-libretro-core.md) | `cargo build --features libretro --lib` | Shared library for the player's frontend, plus the `.rge` file and its content folder for a content launch |

Two other hosts have no `cargo rge` packaging command.

| Host | What has been tried | What still needs a check |
| --- | --- | --- |
| [Experimental Vita host](@/advanced/playstation-vita.md) | Games ran in an emulator. | A run on physical hardware |
| [Allwinner](@/advanced/allwinner.md) | Two Cortex-A7 systems without a GPU ran games with CPU rendering. One test covered two gamepads and returning to the system menu. The other covered built-in controls and a rotated screen. | Display, controls and audio on other systems, even if they use the same CPU |

## What Behaves Differently

The engine hides most differences, but some come from the platforms
themselves. Each has an API that lets the same code handle all of them:

| Situation | Where | What your game does |
|---|---|---|
| Sound may wait for a click, tap or key press | Browser | Show "Click to enable sound" while `ctx.audio.is_unlocked()` is false ([Audio](@/concepts/audio.md#sounds-that-are-still-loading)) |
| Fullscreen and file pickers open only on a click, tap or key press | Browser | Prompt for a press and check the result ([The frame context](@/concepts/frame-context.md#requesting-host-actions)). `GameConfig::fullscreen = FullscreenPolicy::WHEN_ASKED.on_touchscreens()` requests it on taps, and `.on_televisions()` on presses on a TV ([HostEffect](@/reference/host-effect.md)) |
| The host supplies no keyboard input | Libretro | Read player buttons, not keys; hide keyboard hints when `ctx.input.capabilities().has_keyboard()` is false ([Input](@/concepts/input.md)) |
| The player remaps controls in the frontend | Libretro | Hide your own controls screen when `ctx.input.capabilities().host_remaps_controls()` is true |
| 60 frames per emulated second | Libretro | `ctx.time.pacing()` is `Fixed`. Run one simulation step per frame, even during fast-forward ([The frame context](@/concepts/frame-context.md#time-dates-and-frame-pacing)) |
| A Back button | [Android when it delivers the key](@/advanced/android.md#policies-your-game-owns), L3 in a libretro frontend, or a key bound to `SystemButton::Back` | Read `ctx.input.system().back()`. Your game decides what to do. |
| Touch instead of a mouse | Android, iOS | The first finger is the pointer: `ctx.input.pointer()` |
| Extended-profile controller input has only been type-checked | iOS | Offer touch controls. Check the controller on a device before depending on it. |
| Apps should not quit themselves | iOS | Do not show a Quit option there |
| The host controls fullscreen | Android, iOS, Libretro | Fullscreen requests are ignored. The frontend can run in a window. |
| OpenGL cannot be started | Desktop, Libretro | Automatic renderer selection can fall back to the CPU. Forcing OpenGL can fail. CPU drawing uses nearest sampling ([The CPU renderer](@/advanced/cpu-renderer.md)). |
| A game needs diagnostic messages | All hosts | Use `engine::log` and check the [destination for your host](@/concepts/errors-logging.md#where-to-look) |
| `std::time::Instant` and `SystemTime` crash | Browser | Use `ctx.time` instead |
| Reading part of a file can fetch all of it | A web server that ignores `Range`; slow for compressed Android assets | Keep what `take_binary_range` returns; store those files uncompressed on Android ([Assets and loading](@/concepts/assets-loading.md#reading-part-of-a-big-file)) |
| File names are case-sensitive | Linux, Android, browser servers | Match the case exactly, or set `AssetPathCase::Insensitive` ([Writing paths](@/concepts/asset-paths.md#writing-paths)) |

Ask what the game can do on the current host. Keyboard support means
the host can report keys. It doesn't tell you a keyboard is attached.
Use the player's actual input to choose which hints to show.

## Where Files Live

| Platform | Your game's files | Saves (`ctx.storage`) | Player content (`user://`) |
|---|---|---|---|
| Desktop | Working folder unless you set a content root | The user's data folder | `user-content/` in the working folder |
| Browser | Beside the page, as `cargo rge web` lays them out | The browser's storage for the site | The browser's private storage, filled by imports |
| Android | Inside the APK | The app's private storage | `Android/data/<package>/files` |
| iOS | Inside the app bundle | The app's private storage | The app's Documents folder |
| Libretro | Next to the `.rge` file, or the core's content folder for a no-content launch | Frontend save folder, falling back to the content folder | `<system folder>/<storage id>/` when both are available |
| PlayStation Vita (experimental) | Inside the package, or a folder on the memory card | `ux0:data/rge/` | Not available |

[Saving data](@/concepts/saving-data.md#where-each-host-keeps-it) and
[Assets and loading](@/concepts/assets-loading.md#player-content-user) give the
exact paths.

## Running On A New Platform

The five hosts above come with the engine. Making the engine run somewhere
else, such as a game console SDK, means writing a new host, not changing
games: it is work on the engine itself
([Project layout](@/advanced/host-integration.md#the-engine-s-host-types)).

**Next:** for deeper platform topics, see [Portable games](@/advanced/portability.md)
and the platform guides under [Advanced](@/advanced/_index.md).
