//! The playable stop in lesson 06, before the game keeps a record.
//!
//! The level, clock, menu and screen ownership are shared with the finished
//! checkpoint. Only Course and its screen changes differ. The test build
//! checks the shorter version without adding another host entry point.

use super::*;

struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
}

impl Course {
    fn show_menu(&mut self, ctx: &mut FrameContext<'_>, heading: &str) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = menu(ctx, self.font, heading)?;
        Ok(())
    }

    fn play(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = start_level(ctx, self.font)?;
        Ok(())
    }

    // ANCHOR: clock-result
    fn result(&mut self, ctx: &mut FrameContext<'_>, run: Run) -> anyhow::Result<()> {
        let heading = if run.won() {
            format!("Finished in {}", time_text(run.tenths()))
        } else {
            format!("Time up!  {}/{} coins", run.taken, COINS.len())
        };

        self.show_menu(ctx, &heading)
    }
    // ANCHOR_END: clock-result
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        let font = ctx.assets.load_ttf(FONT);
        let ping = ctx.assets.load_audio(PING);
        let screen = menu(ctx, font, "Collect the coins")?;
        Ok(Self { font, ping, screen })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        if back_pressed(ctx) {
            return self.show_menu(ctx, "Collect the coins");
        }

        match &mut self.screen {
            Screen::Menu(_) => {
                if start_pressed(ctx) {
                    self.play(ctx)?;
                }
            }
            Screen::Playing(level, _) => {
                level.update(ctx, self.font, self.ping)?;
                // ANCHOR: clock-end
                let run = level.run;
                if run.won() || run.lost() {
                    self.result(ctx, run)?;
                }
                // ANCHOR_END: clock-end
            }
        }
        Ok(())
    }
}

#[test]
fn the_clock_can_finish_and_restart_without_a_record() -> anyhow::Result<()> {
    super::tests::with_game(|finished, ctx| {
        finished.screen.release(ctx)?;
        let mut game = Course::new(ctx)?;

        game.play(ctx)?;
        let mut loss = Run::new();
        loss.taken = 3;
        loss.elapsed = LIMIT;
        assert!(loss.lost());
        game.result(ctx, loss)?;
        assert!(matches!(&game.screen, Screen::Menu(_)));

        game.play(ctx)?;
        let mut win = Run::new();
        win.taken = COINS.len();
        win.elapsed = 19.5;
        assert!(win.won());
        game.result(ctx, win)?;
        assert!(matches!(&game.screen, Screen::Menu(_)));

        game.play(ctx)?;
        match &game.screen {
            Screen::Playing(level, _) => {
                assert_eq!(level.run.taken, 0);
                assert_eq!(level.run.elapsed, 0.0);
            }
            Screen::Menu(_) => anyhow::bail!("Expected another round"),
        }

        game.screen.release(ctx)?;
        Ok(())
    })
}
