//! A clock for the lifecycle guide. The same file works as the Quick Start
//! library or as a desktop example. The host supplies the clock and input.

// ANCHOR: clock
use engine::prelude::*;
use std::time::Duration;

const FONT: &str = "assets/fonts/kenney_pixel.ttf";
const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::Space,
    PlayerId::P1,
    PlayerButton::Start,
)];

pub struct Course {
    font: Font,
    label: ItemId,
    elapsed: Duration,
}

// ANCHOR: clock-ready
fn font_ready(ctx: &FrameContext<'_>, font: Font) -> engine::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}
// ANCHOR_END: clock-ready

impl Game for Course {
    // ANCHOR: clock-config
    fn config() -> GameConfig {
        GameConfig {
            title: "Play time",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }
    // ANCHOR_END: clock-config

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.06, 0.10));
        // ANCHOR: clock-load
        engine::log::info!("Clock requesting {FONT}");
        let font = ctx.assets.load_ttf(FONT);
        // ANCHOR_END: clock-load
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .text("0 s")
                .position(vec2(24.0, 24.0))
                .font_size_px(40),
        )?;
        Ok(Self {
            font,
            label,
            elapsed: Duration::ZERO,
        })
    }

    // ANCHOR: clock-frame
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
    // ANCHOR_END: clock-frame
}

engine::run!(Course);
// ANCHOR_END: clock
