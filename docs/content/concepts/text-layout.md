+++
title = "Center and wrap text"
weight = 95
+++

A short word like **Reset** and a longer phrase like **Add a point**
can share the same center. Let the renderer center each line across
the screen. Measure the height of both lines together to center
the menu from top to bottom.

Start with the [score menu](@/concepts/text-fonts.md#showing-text)
in `src/lib.rs`. First find the lines that center the menu. Then
you'll change the instructions at the bottom so they wrap onto two
lines, with the last baseline at y = 336.

## Center Each Row

![Score 2 at the upper left. The short Reset row has brackets around it and sits directly under the middle of Add a point.](../../course/text-reset.png)

*Tap Space twice, then Down. The brackets move to the shorter
row. Both rows still center on x = 320.*

Here is the menu from `Course::new`. The string `ADD` has a newline
(`\n`) between the two choices.

<!-- BEGIN COMPILED: menu-label -->

```rust
        let centered = TextOptions::default().align(TextAlign::Center);
        let menu = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text(ADD)
                .font_size_px(48)
                .options(centered)
                .visible(false),
        )?;
```
<!-- END COMPILED: menu-label -->

The x coordinate is a point on **each line**. At x = 320 in the
640-pixel game, a line 100 pixels wide would run from 320 to 420
with `Left`, from 270 to 370 with `Center`, or from 220 to 320 with
`Right`. Use `Right` for numbers that should grow to the left as
you add digits.

Y always marks the top of the first line. Here is the whole helper
from the menu. It runs once the font is ready.

<!-- BEGIN COMPILED: center-menu -->

```rust
fn center_menu(ctx: &mut FrameContext<'_>, menu: ItemId) -> engine::Result<()> {
    let screen = ctx.renderer.viewport().size.as_vec2();
    let Some(size) = ctx.renderer.text_size(menu)? else {
        anyhow::bail!("No menu size after the font was ready");
    };
    let top = (screen.y - size.y) / 2.0;
    ctx.renderer.update_text(
        menu,
        TextMutation::new()
            .position(vec2(screen.x / 2.0, top))
            .visible(true),
    )
}
```
<!-- END COMPILED: center-menu -->

Subtract the height of the block from the height of the game and
split the remaining space equally above and below. You can measure
a hidden item, so the menu gets its position before you show it.
Don't subtract half the width too. `Center` already did that for
each line.

Both selections use two lines at the same size, so changing the
brackets leaves the height alone. If a translation adds a line,
call `center_menu` again after changing the text.

## Which Measurement Do I Need?

These three [renderer](@/reference/renderer.md) calls use logical
game pixels. A larger window alone doesn't change the answers.

| Question | Call | Result inside `Some` |
| --- | --- | --- |
| How much space would this string take? | `measure_text(font, px, words)?` | Width of the widest line and total height. Only `\n` starts a new line. |
| How much space does my label take? | `text_size(item)?` | Width and height after wrapping and stretching, before moving or scaling the layer. |
| Where do the letters stand? | `font_metrics(font, px)?` | Ascent, descent and line height at that font size. |

The width counts the space the font allows for each letter, including
adjustments between pairs. The height counts full lines. Even an empty
string measures one line high with zero width. Leave some padding if
you draw a box around a label. The measurements describe the layout,
and the visible strokes may stop short of its edges or extend past them.

All three calls can give `None` while loading **or after failure**.
Check [the load result](@/concepts/text-fonts.md#fonts-that-load-or-fail)
before trying again. Measurements are available during installation.
A stale handle or a zero size passed to a query gives an error.

## Place The Last Line By Its Baseline

![Two lines share a wrap width. Ascent runs from the first line top to its baseline. Line height separates the two baselines. The tail of a p dips below the second baseline.](../../course/text-baseline.svg)

*Layout sketch. The space above the letters belongs to the line.
Use the baseline, the line most letters stand on, to line up text
of different sizes.*

Game y coordinates increase down the screen. For unscaled text,
add `ascent` to the line top to find the baseline. To work backwards
from a baseline at y = 336, subtract `ascent` from 336. The font's
`descent` is negative below the baseline. Leave room there for
letters like **p**.

`line_height` is the step from one baseline to the next. If the
hint takes two lines, move the first line up one step. For any
number of lines the distance to move up is the block height minus
one line height.

## Wrap The Instructions

In the score menu, make these edits to `src/lib.rs`.

1. Add `hint: ItemId,` beside `menu: ItemId,` in `Course`.
2. In `new`, find the last `ctx.renderer.create_text(`, the one
   for the instructions. Start that line with
   `let hint = ctx.renderer.create_text(`. Add `hint,` beside `menu,`
   in `Ok(Self { … })`.
3. Add this function after `center_menu`.

<!-- BEGIN COMPILED: wrap-hint -->

```rust
pub fn wrap_hint(renderer: &mut engine::Renderer, font: Font, hint: ItemId) -> engine::Result<()> {
    let Some(row) = renderer.measure_text(font, 24, "Up / Down to choose")? else {
        anyhow::bail!("Cannot measure the hint");
    };
    let options = TextOptions::default()
        .align(TextAlign::Center)
        .max_width(row.x);
    renderer.update_text(hint, TextMutation::new().options(options))?;

    let Some(size) = renderer.text_size(hint)? else {
        anyhow::bail!("Cannot measure the wrapped hint");
    };
    let Some(metrics) = renderer.font_metrics(font, 24)? else {
        anyhow::bail!("Cannot read the hint's font metrics");
    };
    let last_line_top = 336.0 - metrics.ascent;
    let top = last_line_top - (size.y - metrics.line_height);
    renderer.update_text(hint, TextMutation::new().position(vec2(320.0, top)))
}
```
<!-- END COMPILED: wrap-hint -->

Finally, in `frame`, immediately after `center_menu(ctx, self.menu)?;`,
add `wrap_hint(ctx.renderer, font, self.hint)?;`. Keep it inside
the `Ready` branch. The helper expects the same font and size
as the hint, and treats a missing measurement as an error.

Run `cargo run --features native`. Check for **Up / Down to choose**
on the first line and **Space to confirm** on the second. Look for
the same center as the menu. Now try `.max_width(row.x * 2.0)`.
The instructions should fit on one line with the same last baseline.

A positive `max_width` breaks lines between words. The engine drops
leading and trailing whitespace and replaces runs of whitespace
inside a line with one space. That's why the extra spaces in the
original hint disappear. A long word can stick out past the limit.
Use `\n` to force a break or `no_max_width()` to turn off automatic
wrapping. If the hint jumps left, check that the new
[options](@/reference/text-options.md) still include `Center`.

## Size And Scale

`font_size_px` asks for letter shapes at a size. `scale` stretches
the result around the item's position after line breaks are chosen.
For example, doubling the x scale can turn a 120-pixel line into a
240-pixel line without moving a word to the next line. A negative
scale mirrors that axis. The measured width and height stay nonnegative.

For a larger TrueType heading, raise the font size and measure again.
See [an example with horizontal stretch](@/reference/text-init.md#measure-and-stretch)
or continue to [sound and music](@/concepts/audio.md).
