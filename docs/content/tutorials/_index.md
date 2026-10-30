+++
title = "Tutorials"
template = "index.html"
sort_by = "weight"
+++

Build a small feature at a time using real, compiled game code. Each walkthrough explains the ownership and frame-loop decisions, includes the complete game, and provides a command that runs that exact source.

Complete [Quick Start](/quick-start/) first. You need the repository checkout and native prerequisites described there. All commands run from the repository root and use committed example assets.

| Walkthrough | What you will build | Concepts practiced |
| --- | --- | --- |
| [Move a sprite](/tutorials/move-a-sprite/) | A flag controlled with arrow keys | Retained items, input snapshots, delta time |
| [Animate a spritesheet](/tutorials/animate-a-spritesheet/) | A cycling character | Atlas regions, game-owned animation state |
| [Text and sound](/tutorials/add-text-and-sound/) | A score counter with coin feedback | Press edges, text mutations, playback |
| [Create a libretro core](/tutorials/create-a-libretro-core/) | A shared game loaded by RetroArch | cdylib packaging, content roots, frontend controls |
| [Run a game on Android](/tutorials/run-on-android/) | An example installed as a phone app | APK packaging, touch as pointer, Back key policy |
| [Release a scene](/tutorials/release-a-scene/) | A scene you replace with Space | Explicit cleanup, shared versus local resources |

Use [Concepts](/concepts/) when you want the broader model, [Examples](/examples/) to explore working combinations, and [Reference](/reference/) to look up complete API operations and enum choices.
