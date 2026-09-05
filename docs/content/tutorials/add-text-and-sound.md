+++
title = "Add text and sound feedback"
weight = 3
template = "page.html"
+++

Text and sound make an input action visible and audible. Text is a retained renderer item; a sound is a reusable asset, and each play call creates a separate playback. This walkthrough adds one score point and one coin sound for each Space press.

Start with the input snapshot from [moving a sprite](/tutorials/move-a-sprite/). The complete game below loads a font and a short WAV once, then keeps their handles while the game runs. The HUD layer's higher priority lets you add gameplay behind it later.

## React once to an action

Use `pressed()` for an edge-triggered action. Using `is_down()` here would create a new sound and score increment on every frame while Space is held. Only the changed label is reformatted; other retained text needs no resubmission.

<!-- BEGIN COMPILED: feedback-update -->

```rust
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
```
<!-- END COMPILED: feedback-update -->

The returned playback handle can be stored when you need pause, resume, parameter changes, or explicit stop. This short one-shot is allowed to finish. Keeping the sound handle is separate from keeping a playback handle.

## Loading and browser audio

A loading sound can be submitted for playback; the runtime coordinates readiness. Loading failures still require a game policy in a production HUD. In a browser, focus or click the canvas and press Space to unlock audio through a user interaction. A successful play request does not guarantee the browser has already allowed audible output.

## Run and experiment

Run the exact game shown on this page from the repository root:

```sh
cargo run -p learning-paths-snippet --features native --bin add-text-and-sound
```

Edit `docs/snippets/learning-paths/src/feedback.rs` and run the same command again. Hold Space to confirm that only one score increment occurs per press. Then change the label format.

## Troubleshooting and next references

If text is missing, check the font path and working directory. If sound is silent in a browser, focus the canvas and press again after unlock; one-shots submitted before unlock are suppressed, not queued for a later burst.

Read [Text and fonts](/concepts/text-fonts/), [Audio](/concepts/audio/), [Text HUD](/examples/text-hud/), and [Platform Scene](/examples/platform-scene/) for a broader treatment. The [API reference](/reference/) lists the owner methods and types used here.

## Complete checked game

This is the source compiled by that command. The small native launcher calls this same `Game` implementation; host packaging does not duplicate the game logic. See [host targets](/concepts/host-targets/) for current runtime availability.

<!-- BEGIN COMPILED: feedback-game -->

```rust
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
}
```
<!-- END COMPILED: feedback-game -->

Continue with [Own and release a scene](/tutorials/release-a-scene/).
