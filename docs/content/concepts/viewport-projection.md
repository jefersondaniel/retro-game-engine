+++
title = "Fit the game to the screen"
weight = 130
+++

Use the same scene in a wide window and a tall one. Decide how much space
to leave around the picture, whether a square must stay square and how
sharp its edges should be.

## A fixed-size game screen

Run the [Paint program](@/concepts/frame-images.md#complete-program) in
the [Quick Start](@/quick-start/_index.md) project. Replace `src/lib.rs`,
keep the desktop launcher and run `cargo run --features native`. No art
files are needed. Here is the display setup from `impl Game for Course`.
Keep `KEYS` from the listing for the keyboard controls.

<!-- BEGIN COMPILED: paint-config -->

```rust
    fn config() -> GameConfig {
        GameConfig {
            title: "Paint",
            internal_resolution: uvec2(320, 180),
            projection: Projection::IntegerScale,
            render_resolution: RenderResolution::Logical,
            present_filter: PresentFilter::Nearest,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }
```
<!-- END COMPILED: paint-config -->

## Choosing the resolution

The **logical screen** is the grid you draw on. Paint gives you 320 × 180
units. The white stamp is 24 units wide, about a thirteenth of the screen.
Double both dimensions to 640 × 360 and leave the drawing code alone.
The stamp now takes up half as much of the width. You have room for more
level, and you may need to move your score or health bar.

Restore 320 × 180 for the next experiment. Changing the size of the output
window lets you try different fits while keeping the same game coordinates.

## Choosing how it fills the window

Start with a window wider than it is tall, but squarer than the game.
Tap Up to cycle through the rows. Use the four squares as a ruler.
For an output of **800 × 600 physical pixels**, these are the calculated
sizes and margins.

| Projection | Picture | Left and right, each | Top and bottom, each |
| --- | --- | --- | --- |
| `IntegerScale` | 640 × 360 | 80 | 120 |
| `Letterbox` | 800 × 450 | 0 | 75 |
| `Stretch` | 800 × 600 | 0 | 0 |

The width allows 800 ÷ 320 = 2.5 times the original size. The height allows
600 ÷ 180, a little over 3. **Letterbox** takes the smaller factor to keep
the shape. **IntegerScale** rounds that factor down to 2, so each game
pixel can cover a 2 × 2 block. Below 1 it falls back to the letterbox fit.
**Stretch** uses both factors independently. Expect taller rectangles here.

The clear color fills the margins, so in Paint the gray background can hide
the boundary. Compare the spacing and shape of the squares. If Up seems
to do nothing, check the output size. At 960 × 540 all three fits agree.

## Choose a render resolution

Projection places the picture. **Render resolution** determines how many
pixels the renderer draws before presenting it.

- `Output` is the default. Try it for rotated sprites and text that can use
  extra detail on a large display.
- `Logical` draws at the game size first. Pair it with whole-number scaling
  for evenly sized blocks of color.
- `LogicalCapped` limits that intermediate image to what the output can
  show. Try it when the output can be smaller than the game.

For a logical image, compare `PresentFilter::Nearest` with
`PresentFilter::Linear` at a fractional fit. Nearest picks one pixel.
At 2.5× some columns can be two pixels wide and others three. Linear mixes
neighbors to soften the transitions. The CPU renderer uses nearest for
both settings. When the browser scales the canvas it receives the filter
choice. Libretro has its own [output settings](@/advanced/libretro.md#output-size).

## Changing the game screen while running

Here is the Up handler in `frame`, after reading player one. It preserves
the logical size. A settings menu can use the same call with
`view.with_size(uvec2(640, 360))` to change the grid instead.

<!-- BEGIN COMPILED: paint-switch -->

```rust
        if player.up().pressed() {
            let view = ctx.renderer.viewport();
            let next = match view.projection {
                Projection::IntegerScale => Projection::Letterbox,
                Projection::Letterbox => Projection::Stretch,
                Projection::Stretch => Projection::IntegerScale,
            };
            ctx.renderer
                .set_logical_viewport(view.with_projection(next))?;
        }
```
<!-- END COMPILED: paint-switch -->

A zero dimension or a size beyond `max_logical_viewport_size()` returns
an error and leaves the old viewport in place. To change drawing detail
alone, use `set_render_resolution`. It takes effect on the next render.

## Mouse and touch positions

[Pointer positions](@/concepts/pointer-touch.md) already use logical
coordinates. A point in a margin has no game position. Check for `None`
before testing a hit and avoid dividing by the scale a second time.

## Drawing over the last frame

Next, [keep and repeat frames](@/concepts/frame-images.md) to leave a trail
and dim the game picture while the bars keep their clear color.
