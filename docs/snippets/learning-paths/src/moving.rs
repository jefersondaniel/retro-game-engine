//! Tutorial 1, "Move a character": load a picture, show it, and walk it
//! left and right with the arrow keys.

// ANCHOR: moving-game
use engine::prelude::*;

/// The game's screen size, in game pixels.
const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
/// The character picture is 128 x 128 pixels.
const CHARACTER_SIZE: f32 = 128.0;
/// Where the character's feet touch the ground: its top edge sits here.
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
/// Walking speed, in game pixels per second.
const WALK_SPEED: f32 = 200.0;

// ANCHOR: moving-keys
/// Which keys drive which of player 1's buttons.
const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];
// ANCHOR_END: moving-keys

/// Everything the game remembers between frames.
pub struct MovingSpriteGame {
    /// The character on screen.
    character: ItemId,
    /// Where it is: the top-left corner of its picture, in game pixels.
    position: Vec2,
}

impl Game for MovingSpriteGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Move a character",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    // ANCHOR: moving-create
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95)); // sky blue

        let image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_idle.png",
        );
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        // Start in the middle of the ground.
        let position = vec2((SCREEN.x - CHARACTER_SIZE) / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world).position(position),
        )?;
        Ok(Self {
            character,
            position,
        })
    }
    // ANCHOR_END: moving-create

    // ANCHOR: moving-update
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let p1 = ctx.input.players().p1();

        // -1 walks left, +1 walks right, 0 stands still (also when both are held).
        let mut direction = 0.0;
        if p1.left().is_down() {
            direction -= 1.0;
        }
        if p1.right().is_down() {
            direction += 1.0;
        }

        // Speed times elapsed time: the same speed at any frame rate.
        self.position.x += direction * WALK_SPEED * ctx.dt.as_secs_f32();
        // Keep the whole picture on screen.
        self.position.x = self.position.x.clamp(0.0, SCREEN.x - CHARACTER_SIZE);

        ctx.renderer.update_sprite(
            self.character,
            SpriteMutation::new().position(self.position),
        )
    }
    // ANCHOR_END: moving-update
}
// ANCHOR_END: moving-game
