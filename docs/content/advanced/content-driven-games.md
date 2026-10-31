+++
title = "Content-Driven Games"
weight = 20
+++

## Keep Content Meaning Above The Framework

Large games often describe characters, scenes, animation, audio banks, UI, and
rules through authored files rather than Rust constructors. The framework should
not learn each format. A helper layer parses domain content and translates it
into generic engine resources.

```text
mounted content
  -> custom Loader outputs (pure Rust)
  -> game/helper state and dependency handles
  -> indexed images, palettes, fonts, sounds, atlases
  -> retained sprites, meshes, text, layers, playback
```

This architecture keeps parsers reusable and testable while allowing unrelated
games to use completely different formats over the same engine API.

## Archives And Dependency Graphs

An archive loader can decode tables, compressed records, and metadata into a
typed `Asset`. Store child handles for external images, sounds, fonts, or nested
metadata through `LoadDeps`; do not perform filesystem access from the parser.
Completions may arrive out of order, so screen preparation should be a state
machine over readiness rather than a blocking sequence.

Use a host-mounted virtual root and normalized paths. Domain-specific search
order belongs in the helper, but each candidate must remain inside the mounted
root. This makes the same content graph usable with directories, URLs, packaged
assets, or frontend-provided bytes.

## Indexed Art And Palette Policy

Decode indexed frames once into `IndexedImageData`, then build independent
`PaletteVariant` resources for each visible palette/mask combination. Cache
domain keys such as `(archive, frame, palette)` in helper code while the renderer
continues to receive ordinary sprite or mesh sources.

Palette variants copy no pixels: the indices upload once, and each distinct
palette and mask policy takes one shared palette row. A variant per frame per
palette is therefore cheap. Still create variants on screen/load transitions
and unload by ownership scope, rather than rebuilding palettes every frame.

## Animation And Collision Metadata

The renderer owns a retained item, not an animation timeline. A helper can store
frame duration, loop points, offsets, flips, blend, collision rectangles, and
events in pure data. Each simulation tick advances the helper and applies typed
sprite mutations only when visible state changes.

Collision and gameplay semantics remain game-owned. The framework provides
logical coordinates, transforms, and geometry primitives; it does not decide
what a hitbox, trigger, entity, state transition, or physics rule means.

## Audio Banks And Channel Policy

A custom asset can map authored sound keys to `Sound` handles. Use
`PlaybackHandle` and `AudioGroupId` for engine lifetime/transport, while a helper
implements channel numbers, priorities, replacement rules, ownership, and cue
meaning. Decode and install before timing-critical use; never decode compressed
audio in a simulation step.

## Screen-Scoped Resources

Track each screen or scene's layers, items, parsed handles, palette variants,
fonts, sounds, and groups in one owner structure. On transition, destroy retained
items before unloading their source assets. Keep authoritative game state
separate from live handles so presentation can be reconstructed after reset or
snapshot restore.

Study [Custom Loader Atlas](/examples/custom-loader-atlas/) for a small typed
dependency graph, [Palette Sprite](/examples/palette-sprite/) for indexed source
translation, and [Platform Scene](/examples/platform-scene/) for layered world,
HUD, input, and audio ownership.
