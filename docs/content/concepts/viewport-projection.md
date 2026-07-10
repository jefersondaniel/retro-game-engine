+++
title = "Viewport, Projection, And Pointer Mapping"
weight = 110
+++

## Keep Four Spaces Separate

The output model is easiest to understand with explicit vocabulary:

- **logical space** is where game positions, sizes, clips, and font sizes live;
- **presentation space** is the host window/canvas area;
- **physical output** is the backing-store/device-pixel surface;
- **projected content** is the physical rectangle where the logical scene fits.

Game code normally works only in logical space. The host owns presentation size,
device-pixel ratio, backing-store scale, and final projection.

## Choose A Projection

`GameConfig::internal_resolution` and `projection` establish the startup
`ViewportConfig`.

| Projection | Behavior |
|---|---|
| `Letterbox` | Preserve aspect ratio, center content, leave bars as needed |
| `IntegerScale` | Use the largest whole-number scale; below 1x, fall back to fractional letterbox |
| `Stretch` | Fill output with independent X/Y scale, allowing distortion |

```rust
fn config() -> GameConfig {
    GameConfig {
        internal_resolution: uvec2(320, 180),
        projection: Projection::IntegerScale,
        ..GameConfig::default()
    }
}
```

Do not multiply game coordinates or font sizes by browser DPR. The wasm host
uses DPR privately to improve output quality while preserving logical layout.

## Change Logical Size At Runtime

```rust
let next = ViewportConfig::letterbox(uvec2(640, 360));
ctx.renderer.set_logical_viewport(next)?;
```

The setter rejects zero axes and sizes above
`renderer.max_logical_viewport_size()`. On error, the previous viewport remains
active. The concrete `InvalidLogicalViewport` error can be downcast from
`anyhow::Error` when a settings UI needs to distinguish bad input.

Rendering/layout queries see the new viewport immediately. Input was sampled by
the host before `frame`, so pointer coordinates use the new viewport on the next
sampled frame. This one-frame boundary is intentional.

`HostEffect::RequestOutputSize` asks a host to resize its output; it is separate
from changing the renderer's logical size and may not be supported everywhere.

## Pointer Mapping

Hosts project presentation coordinates through the same fit used for rendering.
Inside content, `ctx.input.pointer().position()` returns logical coordinates.
In bars or outside the surface:

- `position()` is `None`;
- `is_inside()` is false;
- pointer delta is zero;
- a bar-started press does not become a logical pointer action.

This keeps game hit testing independent of window size, browser zoom, and DPR.

**Next:** [Blending and Clipping](/concepts/blending-clipping/) uses logical and
screen-space rectangles. [Logical Viewport](/examples/logical-viewport/) lets
you toggle modes with `V` and observe next-frame pointer remapping.
