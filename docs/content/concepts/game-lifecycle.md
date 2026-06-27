+++
title = "Game Lifecycle"
+++

Game code implements `Game` and uses `engine::run!(MyGame)` as the entry point.
The same game module is compiled for native desktop, wasm, mobile, and libretro;
host-specific files are thin packaging wrappers.

`Game::config()` returns startup configuration such as title, logical
resolution, projection, audio config, and input config. `Game::loaders()`
registers game-specific asset loaders once. `Game::new(ctx)` builds initial
state after loaders are registered. `Game::frame(ctx)` is the only per-frame
callback and receives all services through `FrameContext`.

`Game::on_graphics_reset(ctx)` is optional. Host runners call it after the
renderer rebuilds GPU objects from CPU mirrors. Most games leave it empty.

The framework does not impose a fixed tick and does not provide save-state
hooks. Determinism, replays, rollback, or save-state behavior are game/helper
responsibilities.
