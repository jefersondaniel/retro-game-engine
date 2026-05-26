//! Shows layer transforms, sprite-local transforms, and a fixed HUD in a scrolling scene.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const PLAYER_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_yellow_front.png";
const TILE_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/terrain_grass_block.png";
const GEM_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/gem_red.png";
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";

const MOVE_LEFT: &str = "move_left";
const MOVE_RIGHT: &str = "move_right";
const MOVE_UP: &str = "move_up";
const MOVE_DOWN: &str = "move_down";

const INPUT_BINDINGS: &[InputBinding] = &[
    InputBinding::player(MOVE_LEFT, 0, PlayerButton::Left),
    InputBinding::player(MOVE_RIGHT, 0, PlayerButton::Right),
    InputBinding::player(MOVE_UP, 0, PlayerButton::Up),
    InputBinding::player(MOVE_DOWN, 0, PlayerButton::Down),
];

struct PlatformScene {
    world_layer: LayerId,
    _hud_layer: LayerId,
    player: ItemId,
    gem: ItemId,
    position: (f32, f32),
    time: f32,
}

impl Game for PlatformScene {
    fn config() -> GameConfig {
        GameConfig {
            title: "Platform Scene",
            internal_resolution: (WIDTH, HEIGHT),
            audio: AudioConfig::default(),
            input: InputConfig::new(INPUT_BINDINGS),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.10, 0.16, 0.24));
        let viewport = ctx.renderer.viewport();

        let tile = ctx.assets.load_image(TILE_PATH);
        let player_image = ctx.assets.load_image(PLAYER_PATH);
        let gem_image = ctx.assets.load_image(GEM_PATH);
        let font = ctx.assets.load_ttf(FONT_PATH);

        let world_layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        for index in 0..14 {
            let mut init = SpriteInit::new(world_layer);
            init.position = (index as f32 * 70.0 - 120.0, 270.0);
            ctx.renderer
                .create_sprite(SpriteSource::Image(tile.clone()), init)?;
        }

        let mut player_init = SpriteInit::new(world_layer);
        player_init.position = (160.0, 210.0);
        player_init.origin = (16.0, 32.0);
        let player = ctx
            .renderer
            .create_sprite(SpriteSource::Image(player_image), player_init)?;

        let mut gem_init = SpriteInit::new(world_layer);
        gem_init.position = (420.0, 185.0);
        gem_init.origin = (9.0, 9.0);
        gem_init.scale = (1.5, 0.75);
        let gem = ctx
            .renderer
            .create_sprite(SpriteSource::Image(gem_image), gem_init)?;

        let mut title = TextInit::new("HUD: arrows move world camera", font, 18, hud_layer);
        title.position = (16.0, viewport.size.1 as f32 - 32.0);
        ctx.renderer.create_text(title)?;

        Ok(Self {
            world_layer,
            _hud_layer: hud_layer,
            player,
            gem,
            position: (160.0, 210.0),
            time: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);
        self.time += dt;

        let velocity = (
            axis(ctx, MOVE_LEFT, MOVE_RIGHT) * 160.0,
            axis(ctx, MOVE_UP, MOVE_DOWN) * 120.0,
        );
        self.position.0 = (self.position.0 + velocity.0 * dt).clamp(60.0, 720.0);
        self.position.1 = (self.position.1 + velocity.1 * dt).clamp(160.0, 240.0);

        let viewport = ctx.renderer.viewport();
        let camera = Transform2D::translation(
            viewport.size.0 as f32 * 0.5 - self.position.0,
            viewport.size.1 as f32 * 0.65 - self.position.1,
        );
        ctx.renderer.set_layer_transform(self.world_layer, camera)?;

        let mut player = SpriteMutation::new();
        player.set_position(self.position.0, self.position.1);
        if velocity.0 < 0.0 {
            player.set_non_uniform_scale(-1.0, 1.0);
        } else if velocity.0 > 0.0 {
            player.set_non_uniform_scale(1.0, 1.0);
        }
        ctx.renderer.update_sprite(self.player, player)?;

        let mut gem = SpriteMutation::new();
        gem.set_rotation(self.time * 1.5);
        ctx.renderer.update_sprite(self.gem, gem)
    }
}

fn axis(ctx: &FrameContext<'_>, negative: &str, positive: &str) -> f32 {
    let mut axis = 0.0;
    if ctx.input.action(negative).is_down() {
        axis -= 1.0;
    }
    if ctx.input.action(positive).is_down() {
        axis += 1.0;
    }
    axis
}

engine::run!(PlatformScene);
