# 0104. A game's icon comes with its window or its package

- Status: Accepted
- Date: 2026-12-23

## Context

A game built with the engine showed the system's default icon everywhere: in
the title bar and on the taskbar, and in Android's launcher, where the
manifest of `cargo rge apk` ([0103](0103-rge-cli-builds-and-packages-games.md))
named none. The window opens before the game can load a file, and a launcher
shows an icon for a program that isn't running, so neither can wait for the
game's assets.

Precedent: LÖVE's `conf.lua` takes `t.window.icon`, one image file for the
window (`src/modules/love/boot.lua`, love2d/love@ffdd3f4). Godot takes one
image, `application/config/icon`, and its Android export adds a 192×192 main
icon and 432×432 adaptive layers (`launcher_icons/*` in
`platform/android/export/export_plugin.cpp`, godotengine/godot@1d0a6fe).
miniquad's `Conf::icon` takes raw pixels at 16, 32 and 64
(`src/conf.rs`, not-fl3/miniquad@39c928f).

## Decision

- `GameConfig::icon: Option<WindowIcon>`, `None` by default, is the window's
  icon. `WindowIcon::png(include_bytes!(...))` holds the bytes of one square
  PNG: `GameConfig` is a `Copy` value read before any asset source exists.
  The native host decodes it when it opens the window, and shrinks it to 256
  pixels when it is larger. Bytes that are no
  square PNG are logged, and the window opens without an icon.
- It reaches the title bar and taskbar on Windows and `_NET_WM_ICON` on X11.
  winit has no window icon on Wayland, whose compositors read the desktop
  file, nor on macOS, which reads the app bundle. Web, libretro, Android and
  iOS ignore it.
- `[package.metadata.rge.android]` takes `icon` (a square PNG for the
  launcher), and `icon-foreground` (a square PNG) with `icon-background`
  (`#RRGGBB`) for the adaptive icon of Android 8 and newer. Paths are relative
  to the manifest's folder. `--icon`, `--icon-foreground` and
  `--icon-background` replace the three together, so a build never mixes two
  icons. They are checked before the build. `cargo rge apk` stores each PNG
  once, for the densest screens (`xxxhdpi`, 192 and 432 pixels), and Android
  scales it down.
- The icon of a Windows `.exe` file and a macOS app bundle stay the game's own
  packaging, as `cargo rge` makes neither.

## Consequences

- A game keeps one picture for its window and, for Android, two more: the
  adaptive foreground needs empty space around it, since launchers cut it.
- The window's PNG is part of the program on every host, including those that
  ignore it. At 128×128 it is a few kilobytes.
- An adaptive background can't be a picture, and there is no monochrome layer
  for themed icons. iOS icons stay in `spec/backlog.md` ("iOS App Host
  Follow-ups").
