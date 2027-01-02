+++
title = "Where can my game run?"
weight = 180
+++

## One Game, Five Platforms

You write the rules in Rust. A **host** opens a window or uses a page,
reads input and calls your game once per frame. Start with the row that
matters most to your players. A working host and a working installer
need separate tests.

| Host | What has been tried | What still needs a check |
| --- | --- | --- |
| Desktop | Games ran on Linux and macOS. A Windows build ran under Wine and unit tests passed on Windows. | Windows graphics drivers on hardware |
| Browser | Games ran in a browser. A headless test forced loss and recovery of the graphics context. | Your browser, mobile controls and physical gamepads |
| Android | Rendering, touch and resume on Mali-T720, audio on Adreno 308. The CLI's APK contents and signature were checked. | Launch of that CLI package on hardware and physical controller input |
| iOS | The CLI app launched in the Simulator. An earlier packaging tool produced an app that ran on A11 hardware. | Device signing and installation with this CLI. Controller support was only type-checked. |
| Libretro | Games ran in a frontend and graphics tests exercised GLES2 and GLES3. File selection was checked in an Android frontend. | Other frontends, target CPUs and video setups |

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
| [Desktop](@/quick-start/_index.md) including [Windows](@/advanced/windows.md) | `cargo build --features native` | Executable plus a separate copy of the content it loads |
| [Browser](@/advanced/web.md) | `cargo rge web` | Serve the entire export folder, including the page, scripts, WebAssembly and assets |
| [Android](@/tutorials/run-on-android.md) | `cargo rge apk` | Development-signed APK with assets, for testing |
| [iOS](@/advanced/ios.md) | `cargo rge ios` on macOS | Simulator app bundle by default. A device needs a separate build and signing. |
| [Libretro](@/tutorials/create-a-libretro-core.md) | `cargo build --features libretro --lib` | Shared library for the player's frontend, plus the `.rge` file and its content folder for a content launch |

Two other hosts have narrower evidence. The experimental
[Vita package](@/advanced/playstation-vita.md) has run only in an emulator.
The Allwinner host was tested on one system without a GPU and relies on
specific display and audio hardware. Neither has a `cargo rge` packaging
command.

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
| A Back button | Android, L3 in a libretro frontend, or a key bound to `SystemButton::Back` | Read `ctx.input.system().back()`. Your game decides what to do. |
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
