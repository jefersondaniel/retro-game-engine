//! Tutorial 4, "Change screens": a title screen and the coin level from
//! tutorial 3, switching with Enter and Escape. Each screen creates what it
//! shows and frees it when the player leaves.

// ANCHOR: scene-game
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const CHARACTER_SIZE: f32 = 128.0;
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
const WALK_SPEED: f32 = 200.0;
const FRAME_TIME: f32 = 0.15;
const COIN_SIZE: f32 = 64.0;
const COIN_Y: f32 = GROUND_Y + 50.0;
const COIN_SPOTS: [f32; 6] = [80.0, 460.0, 220.0, 540.0, 20.0, 360.0];

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    // New: Enter starts the game, Escape goes back to the title.
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

// ANCHOR: scene-screens
/// The screen the game is showing. Each variant owns everything that screen
/// put on display or loaded.
enum Screen {
    Title(TitleScreen),
    Level(Level),
}

/// The whole game: the current screen, plus what every screen shares.
pub struct SceneOwnershipGame {
    /// Both screens draw text with this font, so the game keeps it for its
    /// whole run instead of loading it again on every screen change.
    font: Font,
    screen: Screen,
    /// The best score so far, shown on the title screen.
    best: u32,
}
// ANCHOR_END: scene-screens

impl Game for SceneOwnershipGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Change screens",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let font = ctx
            .assets
            .load_ttf("examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf");
        let screen = Screen::Title(TitleScreen::create(ctx, font, 0)?);
        Ok(Self {
            font,
            screen,
            best: 0,
        })
    }

    // ANCHOR: scene-replace
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match &mut self.screen {
            Screen::Title(title) => {
                if ctx.input.players().p1().start().pressed() {
                    title.release(ctx)?;
                    self.screen = Screen::Level(Level::create(ctx, self.font)?);
                }
            }
            Screen::Level(level) => {
                level.frame(ctx)?;
                if ctx.input.system().back().pressed() {
                    self.best = self.best.max(level.score);
                    level.release(ctx)?;
                    self.screen = Screen::Title(TitleScreen::create(ctx, self.font, self.best)?);
                }
            }
        }
        Ok(())
    }
    // ANCHOR_END: scene-replace
}

/// The title screen: a few lines of text on their own layer.
struct TitleScreen {
    layer: LayerId,
}

impl TitleScreen {
    fn create(ctx: &mut FrameContext<'_>, font: Font, best: u32) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.10, 0.12, 0.20));
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let lines = [
            ("Coin Walk", 64, 110.0),
            ("Press Enter to play", 32, 200.0),
            (&*format!("Best score: {best}"), 32, 240.0),
        ];
        for (text, size, y) in lines {
            ctx.renderer.create_text(
                TextInit::new(font, layer)
                    .text(text)
                    .font_size_px(size)
                    .position(vec2(SCREEN.x / 2.0, y))
                    .options(TextOptions::default().align(TextAlign::Center)),
            )?;
        }
        Ok(Self { layer })
    }

    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Destroying a layer also removes every item on it: here, the texts.
        ctx.renderer.destroy_layer(self.layer)
    }
}

/// The coin level from tutorial 3, plus music.
struct Level {
    // What the level loaded, kept so it can be freed on exit.
    sheet: Image,
    sprite_sheet: SpriteSheet,
    coin_image: Image,
    coin_sound: Sound,
    music: Sound,
    // What the level put on screen.
    world: LayerId,
    hud: LayerId,
    // The gameplay state from tutorial 3.
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    coin: ItemId,
    coin_spot: usize,
    score: u32,
    score_text: ItemId,
}

impl Level {
    fn create(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Self> {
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
        let coin_image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/coin_gold.png",
        );
        let coin_sound = ctx
            .assets
            .load_audio("examples/assets/audio-formats/kenney-sfx-coin.wav");

        // Level music, looping until the level is freed.
        let music = ctx
            .assets
            .load_audio("examples/assets/audio-formats/komiku-adventure-excerpt.ogg");
        ctx.audio
            .play(music, PlayParams::default().looped().volume(0.5))?;

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)) // flip in place
                .z(1),
        )?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(world).position(vec2(COIN_SPOTS[0], COIN_Y)),
        )?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let score_text = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Coins: 0   (Escape: title)")
                .font_size_px(32)
                .position(vec2(16.0, 12.0))
                .color(Color::rgb(0.15, 0.15, 0.2)),
        )?;

        Ok(Self {
            sheet,
            sprite_sheet,
            coin_image,
            coin_sound,
            music,
            world,
            hud,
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
        })
    }

    // ANCHOR: scene-release
    /// Free everything this level created or loaded. The shared font is not
    /// the level's, so it stays.
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Remove what is on screen: destroying a layer removes its items.
        ctx.renderer.destroy_layer(self.world)?;
        ctx.renderer.destroy_layer(self.hud)?;
        // Free the loaded files. Unloading a sound also stops it playing,
        // so the music ends here.
        ctx.renderer.destroy_sprite_sheet(self.sprite_sheet)?;
        ctx.renderer.unload_image(self.sheet)?;
        ctx.renderer.unload_image(self.coin_image)?;
        ctx.audio.unload_sound(self.coin_sound)?;
        ctx.audio.unload_sound(self.music)?;
        Ok(())
    }
    // ANCHOR_END: scene-release

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;
        let body = self.position - vec2(32.0, 0.0);
        let coin = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
        if overlaps(
            body,
            vec2(64.0, CHARACTER_SIZE),
            coin,
            Vec2::splat(COIN_SIZE),
        ) {
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!("Coins: {}   (Escape: title)", self.score)),
            )?;
            ctx.audio.play(self.coin_sound, PlayParams::default())?;
            self.coin_spot = (self.coin_spot + 1) % COIN_SPOTS.len();
            let next = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
            ctx.renderer
                .update_sprite(self.coin, SpriteMutation::new().position(next))?;
        }
        Ok(())
    }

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

fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}
// ANCHOR_END: scene-game
