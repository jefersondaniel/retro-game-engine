//! Tutorial 2, "Animate it": the walking character from tutorial 1, now
//! animated from a sprite sheet and facing the way it walks.

// ANCHOR: animation-game
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const CHARACTER_SIZE: f32 = 128.0;
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
const WALK_SPEED: f32 = 200.0;
/// How long each walk frame stays on screen, in seconds.
const FRAME_TIME: f32 = 0.15;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];

pub struct SpriteAnimationGame {
    character: ItemId,
    position: Vec2,
    /// The standing picture, shown when the character is not walking.
    idle: SpriteRegion,
    /// The two walking pictures, shown one after the other.
    walk: [SpriteRegion; 2],
    /// Which walk picture is showing, and for how long it has been.
    walk_frame: usize,
    frame_timer: f32,
}

impl Game for SpriteAnimationGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Animate it",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    // ANCHOR: animation-create
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        // One image holds every character picture; a sprite sheet lets us cut it up.
        let sheet = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png",
        );
        let sprite_sheet = ctx.renderer.create_sprite_sheet(sheet)?;
        // Each picture is a 128 x 128 rectangle of the sheet. The positions
        // come from the XML file that ships next to it.
        let mut picture = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sprite_sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };
        let idle = picture(645, 0)?; // character_beige_idle
        let walk = [picture(0, 129)?, picture(129, 129)?]; // character_beige_walk_a, _b

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        // The position is now the middle of the character's top edge (see the
        // origin below), so the middle of the screen is simply SCREEN.x / 2.
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                // Flipping mirrors a sprite around its origin, which starts at
                // the top-left corner. Moving the origin to the middle of the
                // top edge makes the character flip in place.
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)),
        )?;
        Ok(Self {
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
        })
    }
    // ANCHOR_END: animation-create

    // ANCHOR: animation-update
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let p1 = ctx.input.players().p1();
        let mut direction = 0.0;
        if p1.left().is_down() {
            direction -= 1.0;
        }
        if p1.right().is_down() {
            direction += 1.0;
        }
        let seconds = ctx.dt.as_secs_f32();
        self.position.x += direction * WALK_SPEED * seconds;
        self.position.x = self
            .position
            .x
            .clamp(CHARACTER_SIZE / 2.0, SCREEN.x - CHARACTER_SIZE / 2.0);

        // Pick the picture: standing still shows the idle picture; walking
        // switches between the two walk pictures every FRAME_TIME seconds.
        let picture = if direction == 0.0 {
            self.frame_timer = 0.0;
            self.idle
        } else {
            self.frame_timer += seconds;
            if self.frame_timer >= FRAME_TIME {
                self.frame_timer -= FRAME_TIME;
                self.walk_frame = (self.walk_frame + 1) % self.walk.len();
            }
            self.walk[self.walk_frame]
        };

        let mut change = SpriteMutation::new()
            .position(self.position)
            .source(SpriteSource::SpriteRegion(picture));
        // The art faces right; mirror it while walking left. When standing
        // still, keep facing the way the character last walked.
        if direction != 0.0 {
            change = change.flip_h(direction < 0.0);
        }
        ctx.renderer.update_sprite(self.character, change)
    }
    // ANCHOR_END: animation-update
}
// ANCHOR_END: animation-game
