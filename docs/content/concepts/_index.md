+++
title = "Concepts"
template = "index.html"
sort_by = "weight"
+++

The concepts form a curriculum rather than an API-name index. Begin with the
ownership model, then follow one game from lifecycle and input through loading,
retained rendering, audio, and explicit cleanup.

## Foundation

1. [Engine model](/concepts/engine-model/): separate game state, framework resources, and host services.
2. [Game lifecycle](/concepts/game-lifecycle/): startup, the one frame callback, and shared host entry.
3. [FrameContext](/concepts/frame-context/): timing, input, services, diagnostics, and host requests.
4. [Host contract](/concepts/host-targets/): understand one-source portability without platform branches.
5. [Input](/concepts/input/): declare portable controls and read immutable snapshots.

## Assets And Retained Rendering

6. [Assets and loading](/concepts/assets-loading/): submit work without blocking the frame.
7. [Resource lifetime](/concepts/resource-lifetime/): distinguish handles, retained IDs, unload, and stale access.
8. [Layers and transforms](/concepts/layers-transforms/): understand the retained scene and draw order.
9. [Images, indexed images, and palettes](/concepts/images-palettes/): create drawable image resources.
10. [Atlases and sprites](/concepts/atlases-sprites/): create and animate the main 2D item type.
11. [Typed mutations and diagnostics](/concepts/typed-mutations-diagnostics/): change retained items and observe rendering.

## Output And Specialized Features

12. [Viewport and projection](/concepts/viewport-projection/)
13. [Blending and clipping](/concepts/blending-clipping/)
14. [Meshes](/concepts/meshes/)
15. [Text and fonts](/concepts/text-fonts/)
16. [Audio](/concepts/audio/)
17. [Saving data](/concepts/saving-data/): keep settings and progress between sessions.
18. [Background work](/concepts/background-work/): run physics, parsing, and other heavy logic off the game thread.

Each page starts from intent, shows ordinary game-facing calls, then explains
ownership, failure behavior, performance implications, and a real example to
study next. Continue into [Advanced Topics](/advanced/) when your game needs
fixed-step simulation, custom archive formats, snapshots, or custom host shells.
