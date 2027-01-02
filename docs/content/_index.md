+++
title = "Make a 2D game in Rust"
template = "index.html"
+++

Retro Game Engine is a library for making 2D games in Rust. You write the
rules. The engine puts pictures on screen, plays sound, reads input and
helps you run the same game on different platforms.

- **Making your first game?** [Open a window and put a character in it](@/quick-start/_index.md).
- **Already working on a game?** [Find the task you need](@/concepts/_index.md).
- **Deciding whether to use the engine?** [See what it provides](#what-the-engine-gives-you) and [where it runs](@/concepts/host-targets.md).
- **Writing a loader, tool or host?** [Start with the extension points](@/advanced/_index.md#extend-the-engine).

## What The Engine Gives You

- Sprites, sprite sheets, layers, cameras, text and color effects.
- Sound effects, music, volume controls and audio your game supplies.
- Keyboard, controller, mouse and touch input.
- File loading and saved data.
- A choice of picture sizes and ways to fit the picture to a screen.

[Try the examples](@/examples/_index.md) to see these features in a browser
and read the Rust that uses them.

## What You Write Yourself

You decide how a character moves, what counts as a collision, when a player
wins and what a save contains.

There is no built-in level editor, physics engine, entity system or set of
menu widgets. A small game can use ordinary Rust structs and functions.
You can bring in other libraries when you need them.

## How You Build A Game

Your game is a Rust type that implements `Game`. The engine calls `new`
to set it up and `frame` to advance it. You can keep a sprite on screen
and change its position as the player moves.

[See how a frame works](@/concepts/engine-model.md) or
[look up an API](@/reference/_index.md).

## Start Here

The [Quick Start](@/quick-start/_index.md) makes a game in its own folder.
You need a little Rust. The instructions cover the development tools and
include a pack of pictures, sounds and a font.

Then [make a game you can give to a friend](@/tutorials/_index.md).
Collect eight coins in 25 seconds. Follow the character through a
scrolling level and try to beat your best time.

![A character walking across grass toward a gold coin. The score stays at the top as the level scrolls.](course/05-middle.png)

You will add walking, sound, a title and a result, then a clock,
saved records and touch controls. The last lesson shows how to
[make a browser release and a desktop copy](@/tutorials/share-your-game.md).

Already know some Rust?
[Read the finished game](@/tutorials/touch-controls.md#the-complete-game).

## Find A Task

- [Put a score on screen](@/concepts/text-fonts.md).
- [Play a sound](@/concepts/audio.md).
- [Read a controller or a finger on the screen](@/concepts/input.md).
- [Keep a score between visits](@/concepts/saving-data.md).
- [Find out why a file did not load](@/concepts/assets-loading.md).
- [Improve a slow scene](@/advanced/diagnose-performance.md).
- [Connect two players](@/concepts/networking.md). Networking is in beta.

[Browse all tasks](@/concepts/_index.md) or
[go further](@/advanced/_index.md).

## Where It Runs

There are hosts for desktop computers, web browsers, Android, iOS and
libretro frontends such as RetroArch. There is also an experimental
PlayStation Vita host.

The tools you need, the available features and the checks made on each
platform differ. Read the [platform guide](@/concepts/host-targets.md)
before choosing a target.

[Run and ship your game](@/advanced/_index.md#run-and-ship).
