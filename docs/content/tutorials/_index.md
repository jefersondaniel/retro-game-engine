+++
title = "Tutorials"
template = "index.html"
sort_by = "weight"
+++

The tutorials build one small game step by step: a character that walks and
animates, then coins to collect with a score and a sound, then a title screen
and a level you can switch between, and finally a level wider than the
screen with a camera. Each tutorial shows the code in small
pieces, explains every piece, ends with the complete game, and gives you the
command to run it.

Complete the [Quick Start](@/quick-start/_index.md) first: it installs what you need
and makes the `my-game` folder the tutorials build in. Their pictures, sounds
and font come from the tutorial asset pack you unzipped there; if you skipped
that step, download the
[pack](https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip)
and unzip it in your game's folder, next to `Cargo.toml`.

## Build The Game

| Tutorial | What you will build | What you will learn |
| --- | --- | --- |
| [Move a character](@/tutorials/move-a-sprite.md) | A character you walk around with the arrow keys | Loading a picture, putting it on screen, reading the keyboard, moving at the same speed on any computer |
| [Animate it](@/tutorials/animate-a-spritesheet.md) | The character plays a walk animation and faces the way it moves | Sprite sheets, animation timing, flipping a sprite |
| [Score and sound](@/tutorials/add-text-and-sound.md) | A score that goes up when you collect a coin, with a sound on pickup | Drawing and changing text, playing sounds |
| [Change screens](@/tutorials/release-a-scene.md) | A title screen and a level, switching with a key | Organizing a game into screens, freeing a level's files when you leave it |
| [Scroll a bigger level](@/tutorials/scroll-a-level.md) | A level six screens wide with a camera that follows the character | Cameras, grouping pictures in an atlas, keeping big scenes cheap, reading what a frame costs |

## Play Together

[Play with a friend](@/tutorials/play-with-a-friend.md) adds a second
player to a walking game. Start two desktop windows and a little lobby.
Walk, wave and agree to play another round.

Networking is in beta. Trying the game on two computers in your home
is still an experiment.

## Ship It To A Platform

| Tutorial | What you will build |
| --- | --- |
| [Run on Android](@/tutorials/run-on-android.md) | Your game installed on a phone as an app |
| [Make a libretro core](@/tutorials/create-a-libretro-core.md) | Your game running inside RetroArch, the emulator frontend |

Desktop and the browser need no tutorial: the [Quick Start](@/quick-start/_index.md)
covers both.

When you want the reasons behind what you built, read the
[Concepts](@/concepts/_index.md). To try finished features, browse the
[Examples](@/examples/_index.md). To look up a type or method, use the
[Reference](@/reference/_index.md).
