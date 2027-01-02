+++
title = "Go further"
template = "index.html"
sort_by = "weight"
+++

Use these guides when you have a particular problem to solve.

- [Organize a larger game](#game-systems).
- [Improve speed or change how a game looks and sounds](#speed-and-quality).
- [Run and ship on another platform](#run-and-ship).
- [Extend the engine](#extend-the-engine).

For everyday tasks, start with [How do I…](@/concepts/_index.md).

## Game Systems

| Problem | Guide |
| --- | --- |
| My frame function handles rules, menus and drawing | [Organize a growing game](@/advanced/organizing-a-game.md) |
| Movement or simulation changes with the frame rate | [Fixed simulation steps](@/advanced/time-and-simulation.md) |
| Build a room from a level file | [Data-driven games](@/advanced/content-driven-games.md) |
| Find the first level in a content folder | [Index and load levels](@/advanced/content-tools.md) |
| An older save needs to load in a newer build | [Keep old saves working](@/advanced/save-formats.md) |
| I need to restore a game to an earlier state | [Quick-save and rewind](@/advanced/state-snapshots.md) |
| A calculation takes too long for one frame | [Background work](@/concepts/background-work.md) |
| A reply arrives after the player changes selection | [Jobs and workers](@/advanced/jobs-and-workers.md) |
| Two players need to see the same world | [Keeping two games in step](@/advanced/networked-games.md) |

For a first connection, read [Networking](@/concepts/networking.md).
For servers and connection failures, see
[Playing over the Internet](@/concepts/network-internet.md) and
[Connection problems](@/concepts/network-trouble.md).
Networking is in beta.

## Speed And Quality

- [Find a slow frame](@/advanced/diagnose-performance.md) shows how to record and compare two runs.
- [Fit a game into limited memory](@/advanced/memory.md) covers loading peaks and atlas limits.
- [Read a large file](@/advanced/large-files.md) compares ranges, streams and memory mapping.
- [Mount an archive](@/advanced/archive-source.md) gives files inside a pack their own paths.
- [Draw more with less work](@/advanced/batching-performance.md) covers drawing work,
  grouping pictures and finding expensive changes.
- [CPU rendering](@/advanced/cpu-renderer.md) explains the software
  renderer and where you can use it.
- [Advanced audio](@/advanced/advanced-audio.md) covers audio formats,
  longer sounds and limits on simultaneous playback.
- [Fill a PCM stream](@/advanced/pcm-streams.md) shows how to size and test a buffer.
- [Advanced text](@/advanced/advanced-text.md) covers bitmap fonts,
  character coverage and text limitations.

## Run And Ship

Begin with [the platform comparison](@/concepts/host-targets.md).
Check the tools you need and which parts have been tried on your target.

[Your game's files and folders](@/advanced/host-integration.md) explains
what belongs in the package. [Portable games](@/advanced/portability.md)
covers choices that affect more than one host.
Look up [cargo rge options and output folders](@/advanced/cli.md).

### Shipping On More Platforms

| Target | First step | More detail |
| --- | --- | --- |
| Desktop | [Distribute a desktop game](@/advanced/desktop.md) | [Windows builds](@/advanced/windows.md) |
| Web | [Make and test a release](@/tutorials/share-your-game.md#make-a-web-release) | [Export and hosting](@/advanced/web.md) · [Check a web release](@/advanced/web-checks.md) |
| Android | [Install on a phone](@/tutorials/run-on-android.md) | [Packaging and lifecycle](@/advanced/android.md) |
| iOS | [Build for iOS](@/advanced/ios.md) | [Platform differences](@/concepts/host-targets.md) |
| RetroArch | [Open a game as a core](@/tutorials/create-a-libretro-core.md) | [Core settings and behavior](@/advanced/libretro.md) · [Other devices](@/advanced/libretro-targets.md) |
| PlayStation Vita | [Experimental host](@/advanced/playstation-vita.md) | [Package your Vita game](@/advanced/vita-package.md) |
| Allwinner | [Systems without a GPU](@/advanced/allwinner.md) | [CPU rendering](@/advanced/cpu-renderer.md) |

A successful build establishes that the code compiled. Check the guide
for what has run on a device, in a simulator or in an emulator.

## Extend The Engine

[Choose where to extend the engine](@/advanced/extend.md) before changing
a launcher. A [loader](@/advanced/custom-asset-pipelines.md) may be enough.
For a custom save destination, [write a save backend](@/advanced/storage-backend.md).

For a new platform, [drive a game in a test](@/advanced/writing-a-host.md),
[present a frame and recover graphics](@/advanced/host-rendering.md),
then [connect input, loading, audio and workers](@/advanced/host-services.md).
Finally, [check the host on its target](@/advanced/host-verification.md).
