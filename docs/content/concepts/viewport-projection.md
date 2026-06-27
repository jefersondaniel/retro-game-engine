+++
title = "Viewport, Projection, And Pointer Mapping"
+++

The renderer owns one logical `Viewport`. `GameConfig::internal_resolution` and
`GameConfig::projection` set the startup logical size and fit policy:
letterbox, integer scale, or stretch.

Game code can change the logical viewport with
`Renderer::set_logical_viewport(ViewportConfig)`. The setter validates non-zero
size and host maximums, and leaves the previous viewport unchanged on failure.

Host runners fit the logical viewport into physical output and map pointer
coordinates back into logical space. Letterbox bars are outside the logical
viewport: pointer position is `None`, `is_inside()` is false, and bar-started
presses do not fire logical pointer actions.

`logical-viewport` demonstrates runtime logical viewport changes, projection,
and pointer mapping.
