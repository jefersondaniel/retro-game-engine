//! Event-driven text and sound feedback through retained handles.

// ANCHOR: feedback-game
use engine::prelude::*;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::Space,
    PlayerId::P1,
    PlayerButton::A,
)];

/// A score counter that updates text and plays one sound per button press.
pub struct FeedbackGame {
    label: ItemId,
    sound: Sound,
    score: u32,
}

impl Game for FeedbackGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Text and sound feedback",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let font = ctx
            .assets
            .load_ttf("examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf");
        let sound = ctx
            .assets
            .load_audio("examples/assets/audio-formats/kenney-sfx-coin.wav");
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .text("Press Space: score 0")
                .font_size_px(32)
                .position(vec2(32.0, 140.0)),
        )?;
        Ok(Self {
            label,
            sound,
            score: 0,
        })
    }

    // ANCHOR: feedback-update
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.players().p1().a().pressed() {
            self.score = self.score.saturating_add(1);
            ctx.renderer.update_text(
                self.label,
                TextMutation::new().text(format!("Press Space: score {}", self.score)),
            )?;
            ctx.audio.play(self.sound, PlayParams::default())?;
        }
        Ok(())
    }
    // ANCHOR_END: feedback-update
}
// ANCHOR_END: feedback-game
