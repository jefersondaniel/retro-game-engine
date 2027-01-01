+++
title = "Platforms"
weight = 180
+++

## One Game, Five Platforms

Your game runs as a desktop program (Linux, Windows, macOS), in a web
browser, as an Android or iOS app, and as a core for RetroArch. The game code
is identical on all of them: the engine has a piece of code for each
platform, called the **host**, that opens the window, reads the devices,
plays the sound, and calls your `Game`.

So your game never needs `#[cfg(target_os = ...)]` or platform crates. What
changes per platform is how you build and package it. Every command runs in
your game's folder; the `cargo rge` ones come from
[`rge-cli`](https://crates.io/crates/rge-cli) (`cargo install rge-cli --locked`):

| Platform | How you build it | What you get | Guide |
|---|---|---|---|
| Desktop | `cargo run --features native` | A program | [Quick Start](@/quick-start/_index.md), [Windows](@/advanced/windows.md) |
| Browser | `cargo rge web` | A folder with a web page, the game as WebAssembly, and its files | [Quick Start](@/quick-start/_index.md#3-run-your-game-in-a-browser), [Browser games](@/advanced/web.md) |
| Android | `cargo rge apk` | An APK app for 32- and 64-bit ARM phones, Android 5.1 or newer | [Run on Android](@/tutorials/run-on-android.md), [Android](@/advanced/android.md) |
| iOS | `cargo rge ios` (on a Mac) | An app for the Simulator or an iPhone | [iOS](@/advanced/ios.md) |
| RetroArch | `cargo build --features libretro --lib` | A libretro core | [Make a libretro core](@/tutorials/create-a-libretro-core.md), [Libretro](@/advanced/libretro.md) |

The engine also has an **experimental** host for the PlayStation Vita. It has
been tested in an emulator only, and a script in the engine's repository
packages for it, not `cargo rge`: see [PlayStation Vita](@/advanced/playstation-vita.md).

The browser, Android and iOS builds take your game's `assets` folder along,
at the same paths, so a file loads by the same path everywhere.

## What Behaves Differently

The engine hides most differences, but some come from the platforms
themselves. Each has an API that lets the same code handle all of them:

| Situation | Where | What your game does |
|---|---|---|
| Sound starts only after the first click, tap or key press | Browser | Show "Click to enable sound" while `ctx.audio.is_unlocked()` is false ([Audio](@/concepts/audio.md#sounds-that-are-still-loading)) |
| Fullscreen and file pickers open only on a click, tap or key press | Browser | Show a prompt; the request completes on the player's next press ([The frame context](@/concepts/frame-context.md#requesting-host-actions)). `GameConfig::fullscreen = FullscreenPolicy::WHEN_ASKED.on_touchscreens()` enters it at every tap, and `.on_televisions()` at every press on a TV ([HostEffect](@/reference/host-effect.md)) |
| There is no keyboard | RetroArch | Read player buttons, not keys; hide keyboard hints when `ctx.input.capabilities().has_keyboard()` is false ([Input](@/concepts/input.md)) |
| The player remaps controls in the frontend | RetroArch | Hide your own controls screen when `ctx.input.capabilities().host_remaps_controls()` is true |
| 60 frames per emulated second | RetroArch | `ctx.time.pacing()` is `Fixed`. Run one simulation step per frame, even during fast-forward ([The frame context](@/concepts/frame-context.md#time-dates-and-frame-pacing)) |
| A Back button | Android, RetroArch's L3, or a key bound to `SystemButton::Back` | Read `ctx.input.system().back()`. Your game decides what to do. |
| Touch instead of a mouse | Android, iOS | The first finger is the pointer: `ctx.input.pointer()` |
| Extended-profile controller input has only been type-checked | iOS | Offer touch controls. Check the controller on a device before depending on it. |
| Apps should not quit themselves | iOS | Do not show a Quit option there |
| The host controls fullscreen | Android, iOS, RetroArch | Fullscreen requests are ignored. RetroArch can run in a window. |
| OpenGL cannot be started | Desktop, RetroArch | Automatic renderer selection can fall back to the CPU. Forcing OpenGL can fail. CPU drawing uses nearest sampling ([The CPU renderer](@/advanced/cpu-renderer.md)). |
| A game needs diagnostic messages | All hosts | Use `engine::log` and check the [destination for your host](@/concepts/errors-logging.md#where-to-look) |
| `std::time::Instant` and `SystemTime` crash | Browser | Use `ctx.time` instead |
| Reading part of a file can fetch all of it | A web server that ignores `Range`; slow for compressed Android assets | Keep what `take_binary_range` returns; store those files uncompressed on Android ([Assets and loading](@/concepts/assets-loading.md#reading-part-of-a-big-file)) |
| File names are case-sensitive | Linux, Android, browser servers | Match the case exactly, or set `AssetPathCase::Insensitive` ([Assets and loading](@/concepts/assets-loading.md#writing-paths)) |

To find out whether a game is running on, say, a phone, prefer these
specific questions (is there a keyboard? is sound unlocked?) over asking for
the platform's name: they keep working when a phone has a keyboard plugged
in.

## Where Files Live

| Platform | Your game's files | Saves (`ctx.storage`) | Player content (`user://`) |
|---|---|---|---|
| Desktop | The folder you run the game from | The user's data folder (`~/.local/share`, `%APPDATA%`, `~/Library/Application Support`) | `user-content/` next to the game |
| Browser | Beside the page, as `cargo rge web` lays them out | The browser's storage for the site | The browser's private storage, filled by imports |
| Android | Inside the APK | The app's private storage | `Android/data/<package>/files` |
| iOS | Inside the app bundle | The app's private storage | The app's Documents folder |
| RetroArch | Next to the `.rge` file, or the core's content folder for a no-content launch | Frontend save folder, falling back to the content folder | `<system folder>/<storage id>/` when both are available |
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
