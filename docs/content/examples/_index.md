+++
title = "Examples"
template = "index.html"
sort_by = "title"
+++

Runnable examples use the same platform-neutral game crates from the workspace. The gallery pages show expected behavior, controls, local commands, browser notes, and syntax-highlighted source copied from the real example files.

## Suggested Learning Path

1. [`Clear Color`](/examples/clear-color/) - lifecycle, configuration, and the smallest visible result.
2. [`Bouncing Sprite`](/examples/bouncing-sprite/) - loading, a retained sprite, direct input, pointer mapping, and sound.
3. [`Sprite Animation`](/examples/sprite-animation/) - sprite regions and source mutation.
4. [`Palette Sprite`](/examples/palette-sprite/) and [`Text HUD`](/examples/text-hud/) - specialized resources on the retained renderer.
5. [`Logical Viewport`](/examples/logical-viewport/), [`Blend and Clip`](/examples/blend-clip/), and [`Mesh Basics`](/examples/mesh-basics/) - output and advanced draw state.
6. [`Platform Scene`](/examples/platform-scene/) - integrated layers, actions, sprite mutation, text, and audio.
7. [`Custom Loader Sprite Sheet`](/examples/custom-loader-sprite-sheet/) - typed custom data and dependent assets.
8. [`Background Worker`](/examples/background-worker/) - simulation in a worker with message passing.

## Basics

Small examples that introduce one engine concept at a time.

- [`Background Worker`](/examples/background-worker/) - Simulates bouncing balls in a background worker and draws its newest snapshot.
- [`Blend and Clip`](/examples/blend-clip/) - Demonstrates blend modes, clipping, and color effects on items and layers.
- [`Bouncing Sprite`](/examples/bouncing-sprite/) - Loads shared Kenney sprite and audio assets for an interactive bounce demo.
- [`Clear Color`](/examples/clear-color/) - Clears the output to a fixed color.
- [`Custom Loader Sprite Sheet`](/examples/custom-loader-sprite-sheet/) - Loads Kenney TextureAtlas XML through an example-owned custom loader.
- [`Logical Viewport`](/examples/logical-viewport/) - Demonstrates runtime logical viewport changes, projection, and pointer mapping.
- [`Mesh Basics`](/examples/mesh-basics/) - Draws textured meshes from image, sprite-region, and palette-variant sources, and a card turned in perspective.
- [`PCM Stream`](/examples/pcm-stream/) - Synthesizes a tone in game code and plays it through a PCM stream.
- [`Palette Sprite`](/examples/palette-sprite/) - Draws a sprite from in-memory indexed pixels with swappable palettes.
- [`Platform Scene`](/examples/platform-scene/) - Shows layers, resident and streamed audio controls, and a fixed HUD.
- [`Sprite Animation`](/examples/sprite-animation/) - Animates a sprite by cycling hard-coded sprite regions from a Kenney sprite sheet.
- [`Text HUD`](/examples/text-hud/) - Renders and updates HUD text from a Kenney TTF font.
