# 0050. Games choose when the screen stays on

- Status: Superseded by [0068](0068-atlases-reuse-freed-space-and-free-what-nothing-draws.md) (dependency set only; the keep-screen-on decisions stand)
- Date: 2026-11-03
- Supersedes: [0038](0038-log-facade-and-window-effects.md) (dependency set only; its logging and window-effect decisions stand)

## Context

A game had no way to stop the device's idle timeout from covering or turning
off the screen ([#30](https://github.com/jefersondaniel/retro-game-engine/issues/30)).
That hurts anything watched, such as a cutscene or demo loop, and play on a
controller, which many systems do not count as activity.

Precedent, read in the code: Godot (`DisplayServer.screen_set_keep_on`,
godotengine/godot@b251066) and LÖVE (`love.window.setDisplaySleepEnabled`,
love2d/love@ef388d4, over SDL's `SDL_DisableScreenSaver`,
libsdl-org/SDL@d6fbbbe) expose a runtime switch and default to keeping the
screen on. Godot's own editor defaults to off, and a comment in its `os.h` keeps
`true` because "this had been true before godot 2.0". Bevy
(bevyengine/bevy@ae61521) and miniquad (not-fl3/miniquad@39c928f) have no switch
and follow the system. RetroArch (libretro/RetroArch@3662cb4) makes it a frontend
setting. Neither Godot nor SDL uses the browser's wake lock.

## Decision

- `HostEffect::SetKeepScreenOn(bool)`, next to `SetFullscreen`. It stays in force
  until changed, and repeating the current state does nothing, so a game may
  push it every frame.
- **The default is off**: the device's idle timeout applies until a game asks.
  This goes against Godot's and LÖVE's defaults, on purpose. The player pays for
  a held screen in battery and burn-in, and only the game knows when it is worth
  it: an idle title screen should sleep, a match should not. Asking is one line,
  and a default of on would hold every screen for every game that never thought
  about it, including browser pages.
- Each host, all best effort, with a failure logged as a warning once:
  - Android: `FLAG_KEEP_SCREEN_ON` on the window, which needs no permission.
  - iOS: `UIApplication.idleTimerDisabled`.
  - macOS: an IOKit `PreventUserIdleDisplaySleep` assertion.
  - Windows: `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED)`.
  - Linux and the BSDs: `org.freedesktop.ScreenSaver.Inhibit` on the session bus,
    from a host thread because it waits for another process.
  - Browsers: the Screen Wake Lock API, requested again when the page returns,
    and retried on the next key or pointer press after a refusal.
  - Libretro ignores it: the frontend owns the screen.
- libdbus is opened at run time with `libloading`, as Godot and SDL do, so a game
  starts without it and building the engine needs no development package.
- Dependency set, by crate (only `libloading` is new since 0038):
  - `engine-core`: `anyhow`, `thiserror`, `glam` (public, with its `serde`
    feature), `thunderdome`, `fontdue`, `hound`, `image` (PNG/JPEG), `serde`
    (public through `WorkerMessage`), `postcard` (worker message encoding,
    private), `log` (public as `engine::log`), `puremp3` (non-wasm).
  - `engine-audio`: `symphonia` (MP3), `lewton` (OGG).
  - `engine-glow`: `glow`.
  - `engine-native`, desktop, Android, and iOS: `winit`, `raw-window-handle`,
    `ringbuf`.
  - `engine-native`, desktop and iOS: `cpal`.
  - `engine-native`, desktop and Android: `glutin`, `glutin-winit`.
  - `engine-native`, desktop only: `gilrs`.
  - `engine-native`, Linux and the BSDs only: `libloading`.
  - `engine-native`, Android only: winit's `android-native-activity` feature,
    `ndk` 0.9, `libc`, `jni-sys` 0.3; the NDK's `liblog` and `libOpenSLES`
    are linked directly.
  - `engine-native`, iOS only: `objc2` 0.5 and `libc`; the OpenGLES and
    QuartzCore system frameworks are linked directly.
  - `engine-native`, macOS only: the IOKit and CoreFoundation system frameworks
    are linked directly.
  - `engine-wasm`: `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`,
    `web-sys`.
  - `engine-libretro`: `libretro-core` 1.0 from crates.io.
  - Examples and doc snippets: `serde` with `derive`; `quick-xml`.
  - Never: `macroquad` or `miniquad` as hard dependencies.
- The dependency policy is unchanged from 0018.

## Consequences

- A game played only on a controller sleeps on desktop until it asks, unlike in
  LÖVE or Godot. The docs say so where the effect is taught.
- Desktop holds the screen while the window is minimized or in the background,
  as Godot and SDL do. A game that cares checks `ctx.focused`.
- A game cannot learn whether the request worked; the log says so. Sessions
  without the screen saver service (a bare window manager or compositor) and
  sandboxed apps get no effect, and a classic Windows screen saver may still
  start; see "Keep the Screen On in More Sessions" in `spec/backlog.md`.
- `libloading` adds no build cost on Linux: `glutin` already pulls it in.
- Keep this ADR in sync with the `Cargo.toml` files whenever it is superseded.
