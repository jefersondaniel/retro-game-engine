+++
title = "TextMutation"
+++

Give `ctx.renderer.update_text` the `ItemId` returned by
[`create_text`](@/reference/text-init.md) and a `TextMutation`.
Set just the properties that need to change. For example, changing
the words leaves the size and color in place. Passing `.options(...)`
replaces the **whole** [`TextOptions`](@/reference/text-options.md)
value, including any wrapping width you set earlier.

## Use it

This part of the [score menu's `frame`](@/concepts/text-fonts.md#showing-text)
runs with `player` set to player one. Space is bound to Start.
`self.reset` tells which row is selected. `self.label` is the score,
so the menu itself stays put on a press.

<!-- BEGIN COMPILED: change-score -->

```rust
        if player.start().pressed() {
            self.score = if self.reset {
                0
            } else {
                self.score.saturating_add(1)
            };
            ctx.renderer.update_text(
                self.label,
                TextMutation::new().text(format!("Score {}", self.score)),
            )?;
        }
```
<!-- END COMPILED: change-score -->

`format!` makes an owned string that the mutation takes. If you
already have a string to borrow and only the words change, use
`ctx.renderer.set_text(item, words)?`. It reuses the label's string
space when it fits.

<!-- API: engine::TextMutation -->

## Continue

[Center an existing item](@/concepts/text-layout.md#center-each-row)
or [change other kinds of items](@/concepts/typed-mutations-diagnostics.md).
