+++
title = "Make a game"
template = "index.html"
sort_by = "weight"
+++

Walk into a gold coin. The score goes up, you hear a sound and the
next coin appears behind you. Turn around and follow it.

![The character walks left toward a gold coin. The score reads Coins 1/3 LEFT.](../course/04-playing.png)

You will build this game in Rust. You start with a single picture.
By the fourth lesson you can start a round from a title screen,
collect all three coins and play again.

## Build The Game

| Step | What you will have when you finish |
| --- | --- |
| 00. [Your first game window](@/quick-start/_index.md) | A character on desktop and in a browser. |
| 01. [Move a character](@/tutorials/move-a-sprite.md) | A character you control with the arrow keys or a controller. |
| 02. [Animate the walk](@/tutorials/animate-a-spritesheet.md) | Moving legs, a turn on the spot and a standing pose. |
| 03. [Collect coins](@/tutorials/add-text-and-sound.md) | Three coins to find, a score, a direction to follow and a sound. |
| 04. [Change screens](@/tutorials/release-a-scene.md) | A title, music while you play, a result and another round. |

Use the same folder throughout. Each lesson starts with the previous
one's `src/lib.rs`. Follow the changes or take the complete file at
the end of a lesson. The one-line `src/main.rs` stays the same.

Starting halfway through? Follow the
[Quick Start](@/quick-start/_index.md) to get the tools, package and
[asset pack](https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip).
Then take the complete file from the lesson just before the one you
want.

You can also try [a level six screens wide](@/tutorials/scroll-a-level.md).
That example has its own listing and launcher. Keep a copy of your
coin game before switching to it.

## Play Together

[Play with a friend](@/tutorials/play-with-a-friend.md) is a separate
desktop lesson. After learning to move a character, open two windows
and make the players walk and wave to each other.

Networking is in beta. The lesson has been tried on one computer.
Using two computers at home is still an experiment.

## Ship It To A Platform

- [Build a browser version](@/advanced/web.md).
- [Install on an Android phone](@/tutorials/run-on-android.md).
- [Open a game in RetroArch](@/tutorials/create-a-libretro-core.md).
- [Compare platforms and their current limits](@/concepts/host-targets.md).
