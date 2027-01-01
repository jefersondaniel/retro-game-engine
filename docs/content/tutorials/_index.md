+++
title = "Make a game"
template = "index.html"
sort_by = "weight"
+++

Can you collect eight coins in 25 seconds?

Walk into the first coin. Listen for the sound and follow the
direction beside the score. The next coin might be behind you or
a whole screen away.

![The character walks across a grassy level. The score shows two of eight coins and points right toward the next one.](../course/05-middle.png)

You will build this game in Rust, starting with a single picture.
By the end you can play with keys, a controller or one finger,
keep your best time and give someone a copy.

## Build The Game

| Step | What you will have when you finish |
| --- | --- |
| 00. [Your first game window](@/quick-start/_index.md) | A character on desktop and in a browser. |
| 01. [Move a character](@/tutorials/move-a-sprite.md) | A character you control with the arrow keys or a controller. |
| 02. [Animate the walk](@/tutorials/animate-a-spritesheet.md) | Moving legs, a turn on the spot and a standing pose. |
| 03. [Collect coins](@/tutorials/add-text-and-sound.md) | Three coins to find, a score, a direction to follow and a sound. |
| 04. [Change screens](@/tutorials/release-a-scene.md) | A title, music while you play, a result and another round. |
| 05. [Scroll a larger level](@/tutorials/scroll-a-level.md) | A camera that follows you through six screens of grass and bushes. |
| 06. [Finish the game](@/tutorials/finish-the-game.md) | A countdown, a win or a loss and a best time that survives a restart. |
| 07. [Add touch controls](@/tutorials/touch-controls.md) | A whole round you can play with one finger or a mouse. |
| 08. [Share your game](@/tutorials/share-your-game.md) | A browser release and a desktop copy to try away from your development folder. |

Use the same folder throughout. Each lesson starts with the previous
one's `src/lib.rs`. Follow the changes or take the complete file at
the end of a lesson. The one-line `src/main.rs` stays the same.

Lessons 03 and 06 have a place to stop and play halfway through.
The last lesson uses the finished game from 07.

Starting halfway through? Follow the
[Quick Start](@/quick-start/_index.md) to get the tools, package and
[asset pack](https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip).
Then take the complete file from the lesson just before the one you
want.

Want to see the finished code first? Take the
[complete game from lesson 07](@/tutorials/touch-controls.md#the-complete-game).
The [last lesson](@/tutorials/share-your-game.md) shows how to make
a copy you can give away.

## Play Together

[Play with a friend](@/tutorials/play-with-a-friend.md) is a separate
desktop lesson. After learning to move a character, open two windows
and make the players walk and wave to each other.

Networking is in beta. The lesson has been tried on one computer.
Using two computers at home is still an experiment.

## Ship It To A Platform

- [Make and test a browser release](@/tutorials/share-your-game.md).
- [Use your own web page or change the hosting settings](@/advanced/web.md).
- [Install on an Android phone](@/tutorials/run-on-android.md).
- [Open a game in RetroArch](@/tutorials/create-a-libretro-core.md).
- [Compare platforms and their current limits](@/concepts/host-targets.md).
