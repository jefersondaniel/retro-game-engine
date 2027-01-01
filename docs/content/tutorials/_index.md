+++
title = "Make a game"
template = "index.html"
sort_by = "weight"
+++

Learn to make a character walk, collect coins, change screens and explore
a level wider than the window.

Start with the [Quick Start](@/quick-start/_index.md). It gives you a
working Rust package and shows how to open it on desktop and in a browser.

The lessons use the same
[pack of pictures, sounds and a font](https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip).
Unzip it beside `Cargo.toml`. You should have a folder called `assets`
with `characters`, `tiles`, `fonts`, `sounds` and `music` inside.

## Build The Game

| Step | What to try | What you learn |
| --- | --- | --- |
| 1. [Move a character](@/tutorials/move-a-sprite.md) | Walk to both edges of the window. | Load a picture, read input and move in pixels per second. |
| 2. [Animate the walk](@/tutorials/animate-a-spritesheet.md) | Turn around and stop. | Choose pictures from a sheet and control their timing. |
| 3. [Collect coins](@/tutorials/add-text-and-sound.md) | Walk into a coin. Watch the score change and listen for the sound. | Detect a collision, change text and play a sound. |
| 4. [Change screens](@/tutorials/release-a-scene.md) | Start from a title and return to it. | Decide what each screen owns and free it when you leave. |
| 5. [Scroll a larger level](@/tutorials/scroll-a-level.md) | Walk beyond the first screen. | Move a camera, group pictures and keep the score in place. |

Each lesson has a complete listing. Use the game type and launcher shown
in that lesson. The scrolling example concentrates on the camera and
uses its own version of the level.

## Play Together

[Play with a friend](@/tutorials/play-with-a-friend.md) is an optional
branch from the movement lesson. It introduces two players, a lobby and
two desktop windows.

Networking is in beta. Trying the game on two computers at home is still
an experiment.

## Ship It To A Platform

- [Install a game on Android](@/tutorials/run-on-android.md).
- [Open a game in RetroArch](@/tutorials/create-a-libretro-core.md).
- [Make a browser build](@/advanced/web.md).
- [Find another platform](@/advanced/_index.md#run-and-ship).
