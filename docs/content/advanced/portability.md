+++
title = "Portable Games"
weight = 80
+++

## One Game Everywhere

The engine runs the same game code on desktop, in browsers, on Android and
iOS, and in RetroArch. That only holds if the game itself stays portable:
it uses the engine for everything that touches the platform, and contains no
platform-specific code. This page lists the habits that keep it that way and
the platform differences a portable game still has to handle well.
[Platforms](@/concepts/host-targets.md) has the table of what differs where.

## Do And Avoid

| Do | Avoid | Why |
|---|---|---|
| Load files with `ctx.assets` | `std::fs` | Browsers have no file system; phones package files differently |
| Bind keys in `config`, read player buttons | Reading keys directly for gameplay | RetroArch has no keyboard; phones have touch |
| Use `ctx.time` | `std::time::Instant`, `SystemTime` | They crash in browsers |
| Log with `engine::log` | `println!`, `eprintln!` | Use [the host logger](@/concepts/errors-logging.md#where-to-look) for browser console output and Android log priorities |
| Positions in game pixels | Multiplying by the window size | The engine scales; the window size varies |
| `ctx.host_effects` for fullscreen, quitting, the title | Window or browser crates | The host owns the window |
| Heavy work in [workers](@/concepts/background-work.md) | `std::thread::spawn` | Browsers have no threads |
| One code path for every platform | `#[cfg(target_os = ...)]` in game code | One path is one thing to test, and the engine already handles the differences |

## Differences A Portable Game Still Handles

Some differences come from the platforms themselves. Handle them by asking
the engine a question, never by checking which platform it is:

- **Sound starts after the first click in a browser.** Check
  `ctx.audio.is_unlocked()` and show "click to enable sound" while it is
  false.
- **Some hosts provide no keyboard input.** Hide keyboard hints when
  `ctx.input.capabilities().has_keyboard()` is false. A true result
  does not mean a keyboard is attached. Keep touch or pad controls
  usable without one.
- **RetroArch has its own controls menu.** Hide yours when
  `ctx.input.capabilities().host_remaps_controls()` is true.
- **RetroArch runs 60 frames per emulated second.** Check
  `ctx.time.pacing()` if your game runs fixed steps
  ([Fixed-step simulation](@/advanced/time-and-simulation.md#on-retroarch-one-step-per-frame)).
- **Players switch away.** `ctx.focused` turns false when the window or
  app goes to the background; pause there. Held keys are released for you.
- **The graphics device can be lost.** A browser can reclaim it, and a
  RetroArch frontend can recreate it when the player changes video settings.
  The game keeps running and pictures reappear on their own after a few
  frames; nothing to do unless you drew outside the engine. On Android and
  iOS the engine keeps the graphics device while the app is in the
  background. A phone that destroys it anyway is not handled yet: the game
  stops with an error on resume ([Android](@/advanced/android.md)).
- **Requests may be ignored.** Fullscreen on a phone, a cursor on a
  touchscreen: each platform does what it can.

A phone reports keyboard support with or without a keyboard attached.
Use observed input to choose which control hints to show.

## Threads

Your game's functions run on one thread, and the engine's renderer and audio
are only usable there. Background work goes through
[workers](@/concepts/background-work.md), which use threads on desktop and
phones and normally use Web Workers in browsers. Check
`ctx.workers.run_in_background()` if a main-thread fallback would be too slow.

Browser image decoding can also fall back to the main thread. A custom
loader can hold up a frame while it parses a large file. Split the file
or move the expensive work to a worker.

## Before You Ship

1. Keep the game in one crate, with a thin `main.rs` (one `engine::run!`
   line) for desktop.
2. Depend only on the `engine` crate, not on its internal crates.
3. Run the game on every platform you ship to: compiling for a platform does
   not show that sound plays or touch works there.
4. Do not commit build output (`.wasm`, generated JavaScript, APKs).

Platform guides: [Android](@/advanced/android.md), [iOS](@/advanced/ios.md),
[Windows](@/advanced/windows.md), [Libretro](@/advanced/libretro.md).
