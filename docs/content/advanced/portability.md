+++
title = "Portability Guidance"
+++

Portable game code imports `engine::prelude::*`, implements `Game`, declares
input bindings in `GameConfig`, requests assets through `Assets`, and submits
render/audio commands through `FrameContext`.

Keep platform differences in host wrappers and scripts. Do not branch inside
example game logic for wasm/native/mobile/libretro. Do not load files through
platform APIs in game code; use the asset path model so host runners can provide
the right filesystem or virtual filesystem.

When documenting examples, distinguish compile support from visible runtime
support. Native and wasm examples are runnable today. Mobile and libretro are
compile seams until their runtime plans land.
