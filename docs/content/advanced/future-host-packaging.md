+++
title = "Future Host Packaging Boundaries"
+++

Host packaging is intentionally thin. Native `main.rs`, wasm start glue, mobile
entry points, and libretro exports should all route into the same shared `Game`
implementation through `engine::run!`.

Future mobile and libretro runtime plans should add packaging, manifests,
frontend metadata, and host-loop behavior around existing examples rather than
forking game logic. Gallery pages can add host badges or package links only
after visible runtime verification exists.

Generated wasm-bindgen output, optimized `.wasm` blobs, screenshots, and
temporary gallery bundles remain deployment artifacts and must not be committed.
