//! Tutorial 3, "Score and sound": the animated character from tutorial 2
//! collects coins, with a score on screen and a sound for each coin.

// ANCHOR: feedback-game
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const CHARACTER_SIZE: f32 = 128.0;
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
const WALK_SPEED: f32 = 200.0;
const FRAME_TIME: f32 = 0.15;
/// The coin picture is 64 x 64 pixels.
const COIN_SIZE: f32 = 64.0;
/// Coins sit at the character's waist height.
const COIN_Y: f32 = GROUND_Y + 50.0;
/// Where coins appear, one after the other. A game with more variety would
/// pick spots with a random-number crate such as `rand`.
const COIN_SPOTS: [f32; 6] = [80.0, 460.0, 220.0, 540.0, 20.0, 360.0];

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];

pub struct FeedbackGame {
    // The walking character, as in tutorial 2.
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    // New in this tutorial.
    coin: ItemId,
    coin_spot: usize,
    score: u32,
    score_text: ItemId,
    coin_sound: Sound,
}

// ANCHOR: feedback-overlap
/// Whether two rectangles, each given by its top-left corner and size,
/// overlap. This is all the collision a simple game needs.
fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}
// ANCHOR_END: feedback-overlap

impl Game for FeedbackGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Score and sound",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let sheet = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png",
        );
        let sprite_sheet = ctx.renderer.create_sprite_sheet(sheet)?;
        let mut picture = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sprite_sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };
        let idle = picture(645, 0)?;
        let walk = [picture(0, 129)?, picture(129, 129)?];

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)) // flip in place
                .z(1), // in front of coins
        )?;

        // ANCHOR: feedback-create
        // A coin to collect, on the same layer as the character.
        let coin_image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/coin_gold.png",
        );
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(world).position(vec2(COIN_SPOTS[0], COIN_Y)),
        )?;

        // The score, on its own layer drawn above the world (higher priority).
        let font = ctx
            .assets
            .load_ttf("examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf");
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let score_text = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Coins: 0")
                .font_size_px(32)
                .position(vec2(16.0, 12.0))
                .color(Color::rgb(0.15, 0.15, 0.2)),
        )?;

        // The sound to play for each coin. Loading it now means it is ready
        // by the time the first coin is collected.
        let coin_sound = ctx
            .assets
            .load_audio("examples/assets/audio-formats/kenney-sfx-coin.wav");
        // ANCHOR_END: feedback-create

        Ok(Self {
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
            coin,
            coin_spot: 0,
            score: 0,
            score_text,
            coin_sound,
        })
    }

    // ANCHOR: feedback-update
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;

        // The character's picture has empty space around it; test only the
        // middle half of its width, where the body is. `position` is the
        // middle of the picture's top edge.
        let body = self.position - vec2(32.0, 0.0);
        let body_size = vec2(64.0, CHARACTER_SIZE);
        let coin = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
        if overlaps(body, body_size, coin, Vec2::splat(COIN_SIZE)) {
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!("Coins: {}", self.score)),
            )?;
            ctx.audio.play(self.coin_sound, PlayParams::default())?;

            // Move the same coin to the next spot instead of making a new one.
            self.coin_spot = (self.coin_spot + 1) % COIN_SPOTS.len();
            let next = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
            ctx.renderer
                .update_sprite(self.coin, SpriteMutation::new().position(next))?;
        }
        Ok(())
    }
    // ANCHOR_END: feedback-update
}

impl FeedbackGame {
    /// Tutorial 2's walking and animation, moved into its own function.
    fn walk(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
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
        if direction != 0.0 {
            change = change.flip_h(direction < 0.0);
        }
        ctx.renderer.update_sprite(self.character, change)
    }
}
// ANCHOR_END: feedback-game
