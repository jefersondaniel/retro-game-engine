+++
title = "Advanced"
template = "index.html"
sort_by = "weight"
+++

These pages assume you understand the engine model, lifecycle, loading, retained
renderer, and lifetime rules. They explain how to build deeper game systems
without moving game policy into the framework or platform shell.

1. [Time and simulation](/advanced/time-and-simulation/): layer fixed steps, input latching, interpolation, and deterministic rules over `Game::frame`.
2. [Content-driven games](/advanced/content-driven-games/): translate archives and authored metadata into generic assets, retained items, and helper state.
3. [Custom asset pipelines](/advanced/custom-asset-pipelines/): register pure loaders, request dependencies, and construct renderer resources safely.
4. [State snapshots](/advanced/state-snapshots/): separate authoritative game data from reconstructible live resources.
5. [Batching and performance](/advanced/batching-performance/): reason about retained extraction, contiguous batches, uploads, and useful diagnostics.
6. [Advanced audio](/advanced/advanced-audio/): choose readiness policy, resident/streamed playback, loop regions, and helper-owned channel policy.
7. [Advanced text](/advanced/advanced-text/): understand TTF caching, output scale, bitmap fonts, and current typography limits.
8. [Portability](/advanced/portability/): keep one game source honest across host environments.
9. [Host integration](/advanced/host-integration/): separate game source, virtual content roots, host wrappers, and generated artifacts.
10. [Coverage matrix](/advanced/coverage-matrix/): maintainer-facing evidence for public feature coverage.

[Android app support](/advanced/android/) explains APK packaging, the Android
lifecycle, touch, and the Back key.

[iOS app support](/advanced/ios/) explains app bundles, the Simulator, device
signing, and the iOS lifecycle.

[Windows support](/advanced/windows/) explains building on Windows,
cross-building from Linux or macOS, testing under Wine, and release builds
without a console window.

[Libretro platform support](/advanced/libretro/) explains core packaging,
frontend lifecycle, old OpenGL contexts and ARM build requirements.
