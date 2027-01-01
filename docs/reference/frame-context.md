+++
title = "FrameContext"
+++

The host lends `ctx` to `new`, `frame` and `on_graphics_reset`. A
helper that only reads time or checks a font can take `&FrameContext<'_>`.
Give it `&mut FrameContext<'_>` if it also needs to change the label.

The game owns its timer and the IDs it keeps between calls. The
renderer owns the items. Save the label's `ItemId` so you can update
it through the next call's `ctx.renderer`.

## Use it

This method comes from the [complete clock](@/concepts/game-lifecycle.md#a-complete-small-game).
It checks the font even on unfocused frames. The timer only runs when
the font is ready and the game has focus.

<!-- BEGIN COMPILED: clock-frame -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        let before = self.elapsed.as_secs();
        if ctx.input.players().p1().start().pressed() {
            self.elapsed = Duration::ZERO;
            engine::log::info!("Clock reset on frame {}", ctx.frame);
        } else {
            self.elapsed += ctx.dt;
        }

        let seconds = self.elapsed.as_secs();
        if seconds != before {
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(format!("{seconds} s")))?;
        }
        Ok(())
    }
```
<!-- END COMPILED: clock-frame -->

<!-- API: engine::FrameContext -->

## Continue

[Time and focus](@/concepts/frame-context.md) explains when a frame
can be skipped. [HostEffect](@/reference/host-effect.md) lists requests
you can send during a frame or a graphics reset.
