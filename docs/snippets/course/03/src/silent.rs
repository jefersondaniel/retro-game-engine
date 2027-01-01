//! The runnable stop in the collection lesson, before adding sound.
//! This module uses the same walking, rules and drawing code as the
//! finished lesson. The reader has those definitions in src/lib.rs.

use super::*;

// ANCHOR: silent-level
struct Level {
    coin_image: Image,
    walker: Walker,
    coin: ItemId,
    score: ItemId,
    run: Run,
    started: bool,
}

impl Level {
    fn new(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Self> {
        let coin_image = ctx.assets.load_image(COIN);
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        let walker = Walker::new(ctx, actors)?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(actors)
                .position(coin_position(COINS[0]))
                .origin(vec2(32.0, 0.0)),
        )?;

        let score = label(ctx, font, hud, "Loading...", vec2(320.0, 12.0), 30)?;

        Ok(Self {
            coin_image,
            walker,
            coin,
            score,
            run: Run::new(),
            started: false,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
        Ok(font_ready(ctx, font)?
            && self.walker.ready(ctx)?
            && image_ready(ctx, self.coin_image, COIN)?)
    }

    fn show_score(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer
            .update_text(self.score, TextMutation::new().text(self.run.score()))
    }
}
// ANCHOR_END: silent-level

// ANCHOR: silent-collect
impl Level {
    fn pickup(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let change = if self.run.won() {
            SpriteMutation::new().visible(false)
        } else {
            SpriteMutation::new().position(coin_position(COINS[self.run.taken]))
        };
        ctx.renderer.update_sprite(self.coin, change)
    }

    fn update(&mut self, ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<()> {
        if !self.started {
            if self.ready(ctx, font)? {
                self.started = true;
                self.show_score(ctx)?;
            }
            return Ok(());
        }

        if !ctx.focused || self.run.won() {
            return Ok(());
        }

        let old = self.run;
        let seconds = ctx.dt.as_secs_f32();
        self.run.advance(direction(ctx), seconds);
        self.walker.draw(ctx, old.x, self.run.x, seconds)?;

        if self.run.taken != old.taken {
            self.pickup(ctx)?;
            self.show_score(ctx)?;
        }

        Ok(())
    }
}
// ANCHOR_END: silent-collect

// ANCHOR: silent-course
pub struct Course {
    font: Font,
    level: Level,
}
// ANCHOR_END: silent-course

impl Game for Course {
    fn config() -> GameConfig {
        super::Course::config()
    }

    // ANCHOR: silent-game
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        let font = ctx.assets.load_ttf(FONT);
        let level = Level::new(ctx, font)?;
        Ok(Self { font, level })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.level.update(ctx, self.font)
    }
    // ANCHOR_END: silent-game
}

#[test]
fn the_silent_stop_uses_the_course_controls_and_picture_size() {
    assert_eq!(Course::config(), super::Course::config());
}
