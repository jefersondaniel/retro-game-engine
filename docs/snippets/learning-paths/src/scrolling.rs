//! Tutorial 5, "Scroll a bigger level": a level six screens wide with a
//! camera that follows the character. It shows the habits that keep a big
//! scene cheap: pictures grouped in an atlas, a camera that moves a layer
//! instead of every item, a layer of its own for what moves every frame, and
//! hiding items instead of destroying them. A line of `render_stats` on
//! screen shows the effect of each.

// ANCHOR: scroll-game
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const TILE: f32 = 64.0;
/// Ground tiles across the level: 60 x 64 = 3840 pixels, six screens.
const LEVEL_TILES: u32 = 60;
const LEVEL_WIDTH: f32 = LEVEL_TILES as f32 * TILE;
const GROUND_Y: f32 = SCREEN.y - TILE;
const CHARACTER_SIZE: f32 = 128.0;
const CHARACTER_Y: f32 = GROUND_Y - CHARACTER_SIZE;
const WALK_SPEED: f32 = 320.0;
const FRAME_TIME: f32 = 0.15;
const COIN_SIZE: f32 = 64.0;
const COIN_Y: f32 = GROUND_Y - 150.0;

const TILES: &str = "examples/assets/kenney-new-platformer-pack/sprites/tiles/default";

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
];

// ANCHOR: scroll-state
pub struct ScrollingLevelGame {
    /// The level's ground, bush and coin pictures, packed together.
    pictures: Atlas,
    /// The scenery and the coins: about a hundred items that never move.
    world: LayerId,
    /// Only the character, because it changes every frame.
    actors: LayerId,
    /// Text that stays in place on screen.
    hud: LayerId,
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    coins: Vec<Coin>,
    score: u32,
    score_text: ItemId,
    stats_text: ItemId,
    stats_timer: f32,
}

struct Coin {
    item: ItemId,
    position: Vec2,
    collected: bool,
}
// ANCHOR_END: scroll-state

impl Game for ScrollingLevelGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Scroll a bigger level",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        // ANCHOR: scroll-atlas
        // The level's small pictures go into one atlas, so the GPU can draw
        // all the ground, bushes and coins in one go.
        let pictures = ctx.renderer.create_atlas()?;
        let ground = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/terrain_grass_block_top.png"));
        let bush = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/bush.png"));
        let coin_image = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/coin_gold.png"));
        // ANCHOR_END: scroll-atlas

        // ANCHOR: scroll-layers
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        // ANCHOR_END: scroll-layers

        // ANCHOR: scroll-world
        // The whole level is created once, in level coordinates: the first
        // tile is at x = 0, the last one at x = 3776, far off screen.
        for column in 0..LEVEL_TILES {
            let x = column as f32 * TILE;
            ctx.renderer.create_sprite(
                SpriteSource::Image(ground),
                SpriteInit::new(world).position(vec2(x, GROUND_Y)),
            )?;
            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, GROUND_Y - TILE)),
                )?;
            }
        }
        let mut coins = Vec::new();
        for index in 0..12 {
            let position = vec2(400.0 + index as f32 * 290.0, COIN_Y);
            let item = ctx.renderer.create_sprite(
                SpriteSource::Image(coin_image),
                SpriteInit::new(world).position(position),
            )?;
            coins.push(Coin {
                item,
                position,
                collected: false,
            });
        }
        // ANCHOR_END: scroll-world

        // The character, from the sprite sheet of tutorial 2. A sprite sheet
        // is already one picture, so it needs no atlas.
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
        let position = vec2(SCREEN.x / 2.0, CHARACTER_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(actors)
                .position(position)
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)),
        )?;

        let font = ctx
            .assets
            .load_ttf("examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf");
        let label = |text: &str, y: f32| {
            TextInit::new(font, hud)
                .text(text)
                .font_size_px(24)
                .position(vec2(16.0, y))
                .color(Color::rgb(0.15, 0.15, 0.2))
        };
        let score_text = ctx
            .renderer
            .create_text(label("Coins: 0   (Enter: put the coins back)", 10.0))?;
        let stats_text = ctx.renderer.create_text(label("", 36.0))?;

        Ok(Self {
            pictures,
            world,
            actors,
            hud,
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
            coins,
            score: 0,
            score_text,
            stats_text,
            stats_timer: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;
        self.follow_with_camera(ctx)?;
        self.collect_coins(ctx)?;
        if ctx.input.players().p1().start().pressed() {
            self.put_coins_back(ctx)?;
        }
        self.show_stats(ctx)
    }
}

impl ScrollingLevelGame {
    // ANCHOR: scroll-camera
    /// Keep the character in the middle of the screen, and stop at the
    /// level's ends so the camera never shows past them.
    fn follow_with_camera(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = (self.position.x - SCREEN.x / 2.0).clamp(0.0, LEVEL_WIDTH - SCREEN.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        // Move the layers, not the items on them.
        ctx.renderer.set_layer_transform(self.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }
    // ANCHOR_END: scroll-camera

    // ANCHOR: scroll-collect
    fn collect_coins(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let body = self.position - vec2(32.0, 0.0);
        for coin in &mut self.coins {
            let touching = overlaps(
                body,
                vec2(64.0, CHARACTER_SIZE),
                coin.position,
                Vec2::splat(COIN_SIZE),
            );
            if coin.collected || !touching {
                continue;
            }
            coin.collected = true;
            // Hide the coin rather than destroy it: the level can show it
            // again with one call.
            ctx.renderer
                .update_sprite(coin.item, SpriteMutation::new().visible(false))?;
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!(
                    "Coins: {}   (Enter: put the coins back)",
                    self.score
                )),
            )?;
        }
        Ok(())
    }

    fn put_coins_back(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        for coin in &mut self.coins {
            coin.collected = false;
            ctx.renderer
                .update_sprite(coin.item, SpriteMutation::new().visible(true))?;
        }
        Ok(())
    }
    // ANCHOR_END: scroll-collect

    // ANCHOR: scroll-stats
    /// Twice a second, show what the last frame cost.
    fn show_stats(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.stats_timer += ctx.dt.as_secs_f32();
        if self.stats_timer < 0.5 {
            return Ok(());
        }
        self.stats_timer = 0.0;
        let stats = ctx.render_stats;
        let line = format!(
            "draw calls {}   layers reused {} rebuilt {}   culled {}",
            stats.draw_calls, stats.layers_reused, stats.layers_rebuilt, stats.culled_items
        );
        ctx.renderer
            .update_text(self.stats_text, TextMutation::new().text(line))
    }
    // ANCHOR_END: scroll-stats

    /// Walk and animate as in tutorial 2, inside the level instead of the
    /// screen.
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
            .clamp(CHARACTER_SIZE / 2.0, LEVEL_WIDTH - CHARACTER_SIZE / 2.0);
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

    // ANCHOR: scroll-release
    /// Free the level: its layers, and every picture in its atlas at once.
    pub fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.destroy_atlas(self.pictures)
    }
    // ANCHOR_END: scroll-release
}

fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}
// ANCHOR_END: scroll-game
