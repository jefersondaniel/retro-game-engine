+++
title = "Concepts"
template = "index.html"
sort_by = "weight"
+++

The concepts form a curriculum rather than an API-name index. Start with how a
game enters the engine and what arrives each frame. Then learn portable input,
loading and ownership, retained rendering, and the specialized draw/audio APIs.

## Foundation

1. [Game lifecycle](/concepts/game-lifecycle/): startup, the one frame callback, and shared host entry.
2. [FrameContext](/concepts/frame-context/): timing, input, services, diagnostics, and host requests.
3. [Host targets](/concepts/host-targets/): what one-source portability means today.
4. [Input](/concepts/input/): declare portable controls and read immutable snapshots.

## Assets And Retained Rendering

5. [Assets and loading](/concepts/assets-loading/): submit work without blocking the frame.
6. [Resource lifetime](/concepts/resource-lifetime/): distinguish handles, retained IDs, unload, and stale access.
7. [Layers and transforms](/concepts/layers-transforms/): understand the retained scene and draw order.
8. [Images, indexed images, and palettes](/concepts/images-palettes/): create drawable image resources.
9. [Atlases and sprites](/concepts/atlases-sprites/): create and animate the main 2D item type.
10. [Typed mutations and diagnostics](/concepts/typed-mutations-diagnostics/): change retained items and observe rendering.

## Output And Specialized Features

11. [Viewport and projection](/concepts/viewport-projection/)
12. [Blending and clipping](/concepts/blending-clipping/)
13. [Meshes](/concepts/meshes/)
14. [Text and fonts](/concepts/text-fonts/)
15. [Audio](/concepts/audio/)

Each page includes a mental model, ordinary game-facing calls, important
defaults/failure behavior, and a real example to study next.
