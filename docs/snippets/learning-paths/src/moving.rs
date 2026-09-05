//! Loading and retained movement through a shared input snapshot.

// ANCHOR: moving-game
use engine::prelude::*;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
];

/// The moving-sprite walkthrough's complete game.
pub struct MovingSpriteGame {
    sprite: ItemId,
    position: Vec2,
}

impl Game for MovingSpriteGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Move a sprite",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    // ANCHOR: moving-create
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png",
        );
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(100.0, 100.0);
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position),
        )?;
        Ok(Self { sprite, position })
    }
    // ANCHOR_END: moving-create

    // ANCHOR: moving-update
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let player = ctx.input.players().p1();
        let direction = vec2(
            player.right().is_down() as u8 as f32 - player.left().is_down() as u8 as f32,
            player.down().is_down() as u8 as f32 - player.up().is_down() as u8 as f32,
        )
        .normalize_or_zero();
        self.position += direction * 120.0 * ctx.dt.as_secs_f32().min(0.1);
        self.position = self.position.clamp(Vec2::ZERO, vec2(576.0, 296.0));
        ctx.renderer
            .update_sprite(self.sprite, SpriteMutation::new().position(self.position))
    }
    // ANCHOR_END: moving-update
}
// ANCHOR_END: moving-game
