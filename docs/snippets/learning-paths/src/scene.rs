//! Explicit scene ownership without an engine scene graph.

// ANCHOR: scene-game
use engine::prelude::*;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::Space,
    PlayerId::P1,
    PlayerButton::A,
)];

struct Scene {
    layer: LayerId,
    image: Image,
    sound: Sound,
    group: AudioGroupId,
}

impl Scene {
    fn create(ctx: &mut FrameContext<'_>, position: Vec2) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png",
        );
        let sound = ctx
            .assets
            .load_audio("examples/assets/audio-formats/kenney-sfx-coin.wav");
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let group = ctx.audio.create_group()?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position),
        )?;
        Ok(Self {
            layer,
            image,
            sound,
            group,
        })
    }

    // ANCHOR: scene-release
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.layer)?;
        ctx.audio.destroy_group(self.group)?;
        ctx.renderer.unload_image(self.image)?;
        ctx.audio.unload_sound(self.sound)?;
        Ok(())
    }
    // ANCHOR_END: scene-release
}

/// Replaces a game-owned scene on Space, releasing its resources explicitly.
pub struct SceneOwnershipGame {
    scene: Scene,
    right: bool,
}

impl Game for SceneOwnershipGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Press Space to replace the scene",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self {
            scene: Scene::create(ctx, vec2(100.0, 148.0))?,
            right: false,
        })
    }

    // ANCHOR: scene-replace
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.players().p1().a().pressed() {
            self.scene.release(ctx)?;
            // Repeating cleanup of these same-runtime handles is safe.
            self.scene.release(ctx)?;
            self.right = !self.right;
            let x = if self.right { 476.0 } else { 100.0 };
            self.scene = Scene::create(ctx, vec2(x, 148.0))?;
            ctx.audio.play(
                self.scene.sound,
                PlayParams::default().group(self.scene.group),
            )?;
        }
        Ok(())
    }
    // ANCHOR_END: scene-replace
}
// ANCHOR_END: scene-game
