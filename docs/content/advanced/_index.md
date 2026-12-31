+++
title = "Advanced"
template = "index.html"
sort_by = "weight"
+++

These pages solve problems that appear as a game grows. Read them when you
recognize the problem; none of them is needed for a first game. They assume
you know the [Concepts](@/concepts/_index.md).

## Game Systems

1. [Fixed-step simulation](@/advanced/time-and-simulation.md): your jump height or physics changes with the frame rate, or you want replays.
2. [Data-driven games](@/advanced/content-driven-games.md): levels, characters, or items are described in data files rather than code.
3. [Your own file formats](@/advanced/custom-asset-pipelines.md): load your level files or sprite sheet metadata the same way the engine loads images.
4. [Quick-save and rewind](@/advanced/state-snapshots.md): save the exact game state and restore it later.

## Speed And Quality

5. [Performance](@/advanced/batching-performance.md): the game slows down with many sprites, or you target slow phones.
6. [Advanced audio](@/advanced/advanced-audio.md): which audio formats to use, long music files, and limits on overlapping sounds.
7. [Advanced text](@/advanced/advanced-text.md): large character sets, pixel fonts drawn by an artist, and what text can and cannot do.

## Shipping On More Platforms

8. [Portable games](@/advanced/portability.md): keep one game that behaves well everywhere.
9. [Browser games](@/advanced/web.md): what `cargo rge web` builds, your own web page, and putting the game online.
10. [Android](@/advanced/android.md): app packaging, the phone lifecycle, touch, and the Back button.
11. [iOS](@/advanced/ios.md): app bundles, the Simulator, signing for a device, and the iOS lifecycle.
12. [Windows](@/advanced/windows.md): building on Windows or from Linux and macOS, and release builds without a console window.
13. [Libretro](@/advanced/libretro.md): ship the game as a core for RetroArch and other frontends.
14. [PlayStation Vita](@/advanced/playstation-vita.md): the experimental host, installing the demo on a console or an emulator, and building your own package.
15. [The CPU renderer](@/advanced/cpu-renderer.md): draw without a graphics driver, on machines where OpenGL does not work, and to try a game for a device with no graphics chip.
16. [Project layout](@/advanced/host-integration.md): how a game project is organized, where each platform reads its files, and what to commit.
