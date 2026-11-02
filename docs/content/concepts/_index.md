+++
title = "Concepts"
template = "index.html"
sort_by = "weight"
+++

The concept pages explain how each part of the engine works and when your game
needs it. They are ordered so that each page only uses ideas from the pages
before it: read them top to bottom the first time, then come back to single
pages as your game grows. New words are collected in the
[Glossary](/concepts/glossary/).

## The Basics

1. [How the engine works](/concepts/engine-model/): what your code does, what the engine does, and how one frame runs.
2. [Game lifecycle](/concepts/game-lifecycle/): the three functions every game writes, and when the engine calls them.
3. [The frame context](/concepts/frame-context/): everything your game can use during a frame, from elapsed time to the renderer.
4. [Input](/concepts/input/): read the keyboard, pads, and pointer, let players rebind keys, and detect button combinations.

## Drawing

5. [Sprites and sprite sheets](/concepts/atlases-sprites/): put pictures on screen, flip and rotate them, and animate frames from one sheet.
6. [Sprite sheets and atlases](/concepts/sprite-sheets-atlases/): why pictures that share a texture draw faster, and when to group them in a sheet or an atlas.
7. [Images and palettes](/concepts/images-palettes/): recolor sprites with palettes, for player 2 colors or enemy variants.
8. [Layers and camera](/concepts/layers-transforms/): order the background, world, and HUD, scroll the world with a camera, and what a layer costs.
9. [Changing items](/concepts/typed-mutations-diagnostics/): move, hide, recolor, or replace what is on screen, and what each kind of item can do.
10. [Text and fonts](/concepts/text-fonts/): scores, menus, and dialogue with TrueType or pixel fonts.

## Sound, Files, And Saves

11. [Audio](/concepts/audio/): sound effects, music with intro loops, volume settings, and generated sound.
12. [Assets and loading](/concepts/assets-loading/): load files without freezing the game, loading screens, and files players add.
13. [Saving data](/concepts/saving-data/): keep settings, high scores, and progress between sessions.

## Polish And Special Effects

14. [Screen size and scaling](/concepts/viewport-projection/): pick a game resolution and decide how it fills any window or phone.
15. [Blending, clipping, color effects](/concepts/blending-clipping/): glows, shadows, flashes, and drawing inside a window.
16. [Meshes](/concepts/meshes/): shapes beyond rectangles, such as a light cone or a wavy water strip.

## Bigger Games

17. [Freeing resources](/concepts/resource-lifetime/): unload a level's pictures and sounds when the player moves on.
18. [Background work](/concepts/background-work/): run heavy calculations without dropping frames.
19. [Platforms](/concepts/host-targets/): what is the same and what differs on desktop, browser, phone, and RetroArch.

When your game needs a fixed simulation step, its own file formats,
quick-saves, or more speed, continue with [Advanced Topics](/advanced/).
