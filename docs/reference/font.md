+++
title = "Font"
+++

`Font` is the handle you pass to [`TextInit`](@/reference/text-init.md).
One font can supply the letters for several labels at different sizes.
Keep the handle to check the load, measure words or unload the font.
Keep each label's `ItemId` to change that label.

`ctx.assets.load_ttf` returns a handle even if the file cannot be read.
For a valid asset path, repeated calls return the same live handle
even after a load failure. An invalid path, such as one containing
backslashes, creates a new failed handle on every call.
`ctx.renderer.unload_font(font)?` removes the font and all labels
that use it. Copies of the handle then fail status queries.

## Use it

This is the start of `frame` in the [score menu](@/concepts/text-fonts.md#showing-text).
`Screen::Loading` holds the font requested from the tutorial pack.
Enter `Playing` only after setup succeeds. On failure this branch
requests a red background and logs the error once. Later frames
return early in `Failed`.

<!-- BEGIN COMPILED: menu-load -->

```rust
        match self.screen {
            Screen::Loading(font) => {
                if let Some(error) = ctx.renderer.font_error(font)? {
                    engine::log::error!("Could not load {FONT}: {error}");
                    ctx.renderer.set_clear_color(Color::rgb(0.55, 0.08, 0.12));
                    self.screen = Screen::Failed;
                } else if ctx.renderer.font_status(font)? == ResourceStatus::Ready {
                    center_menu(ctx, self.menu)?;
                    self.screen = Screen::Playing;
                }
                return Ok(());
            }
            Screen::Failed => return Ok(()),
            Screen::Playing => {}
        }
```
<!-- END COMPILED: menu-load -->

<!-- API: engine::Font -->

## Continue

[Check the load states](@/concepts/text-fonts.md#fonts-that-load-or-fail),
[install bytes you already have](@/reference/ttf-font-data.md) or
[measure text](@/concepts/text-layout.md).
