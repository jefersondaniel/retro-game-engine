+++
title = "Animate a sprite sheet"
weight = 52
+++

Two walkers can share the same pictures and take different steps.
Keep one array of pictures for the walk and one clock per walker.
Then you can pause one, restart the other or play the sequence just once.

## Cut the pictures once

Start with [Animate the walk](@/tutorials/animate-a-spritesheet.md).
Use its `use engine::prelude::*;` import, image loading and readiness
checks. Put the helpers below beside `Walker` in `src/lib.rs`. In setup,
pass the image loaded from `assets/characters/spritesheet-characters-default.png`
to `walk_pair`. Save the result as `steps` in your game.

<!-- BEGIN COMPILED: walk-pair -->

```rust
pub fn walk_pair(ctx: &mut FrameContext<'_>, image: Image) -> engine::Result<[SpriteRegion; 2]> {
    let sheet = ctx.renderer.create_sprite_sheet(image)?;
    let mut cut = |x| {
        ctx.renderer
            .sprite_region(&sheet, SpriteRegionRect::new(x, 129, 128, 128)?)
    };
    Ok([cut(0)?, cut(129)?])
}
```
<!-- END COMPILED: walk-pair -->

Each rectangle is 128 units wide. The second starts at 129, leaving
a one-pixel gap. If part of the next picture appears, check the gap
and the row's starting y before changing the sprite's position.

Keep the lesson's idle picture for standing still. For a sprite that
starts walking immediately, create it with `SpriteSource::SpriteRegion(steps[0])`.
Wait for both regions to be ready before starting the clock.

## Give each walker a clock

<!-- BEGIN COMPILED: play-strip -->

```rust
#[derive(Default)]
pub struct Playback {
    elapsed: std::time::Duration,
}
impl Playback {
    pub fn advance(&mut self, dt: std::time::Duration, count: usize, repeat: bool) -> usize {
        assert!(count > 0);
        self.elapsed = self.elapsed.saturating_add(dt);
        let step = self.elapsed.as_millis() / 120;
        if repeat {
            (step % count as u128) as usize
        } else {
            step.min((count - 1) as u128) as usize
        }
    }
    pub fn play(
        &mut self,
        ctx: &mut FrameContext<'_>,
        item: ItemId,
        frames: &[SpriteRegion],
        repeat: bool,
    ) -> engine::Result<()> {
        let index = self.advance(ctx.dt, frames.len(), repeat);
        let picture = SpriteSource::SpriteRegion(frames[index]);
        ctx.renderer
            .update_sprite(item, SpriteMutation::new().source(picture))
    }
}
```
<!-- END COMPILED: play-strip -->

Add a field of type `Playback` to each walker and initialize it with
`Playback::default()`. In the frame callback, replace the lesson's
phase calculation and picture update with a call to
`play` on that field. Pass the frame context, the walker's sprite ID,
a borrowed slice of steps and `true`. Keep the movement and facing
updates. The helper changes only the picture.

Supply at least one frame. An empty slice trips the assertion. Each
picture lasts 120 milliseconds. The clock keeps the entire elapsed
time, so a slow frame can skip pictures without losing the fraction
of a step already taken.

| Time since starting | Repeat | Play once |
|---|---|---|
| 0 to just before 120 ms | First | First |
| 120 to just before 240 ms | Second | Second |
| 240 ms | First | Second |
| 360 ms | Second | Second |

## Stop, switch or hide

- **Pause** by skipping the call. Resume with the same clock.
- **Finish on the last picture** by passing `false` from the start.
- **Change action** by resetting the clock to its default once and
  passing a different sequence. To stand still, set the idle source
  once and stop calling `play`.
- **Hide** with [a visibility change](@/concepts/typed-mutations-diagnostics.md#hiding-an-item).
  Calling `play` still advances a hidden walker. Skip it if you want
  the same pose back.

Try starting the second walker 120 ms later. The two should alternate
feet. If both stay on the first picture, check for a clock created
inside the frame callback. If they run too fast, check whether both
calls advance the same clock.

See the [animation example](@/examples/sprite-animation.md) for a
single sprite with a different timing rule that limits long steps.
