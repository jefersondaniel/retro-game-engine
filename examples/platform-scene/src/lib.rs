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
    position: Vec2,
    time: f32,
}

impl Game for PlatformScene {
    fn config() -> GameConfig {
        GameConfig {
            title: "Platform Scene",
            internal_resolution: uvec2(WIDTH, HEIGHT),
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
            ctx.renderer.create_sprite(
                SpriteSource::Image(tile.clone()),
                SpriteInit::new(world_layer).position(vec2(index as f32 * 70.0 - 120.0, 270.0)),
            )?;
        }

        let player = ctx.renderer.create_sprite(
            SpriteSource::Image(player_image),
            SpriteInit::new(world_layer)
                .position(vec2(160.0, 210.0))
                .origin(vec2(16.0, 32.0)),
        )?;

        let gem = ctx.renderer.create_sprite(
            SpriteSource::Image(gem_image),
            SpriteInit::new(world_layer)
                .position(vec2(420.0, 185.0))
                .origin(vec2(9.0, 9.0))
                .scale(vec2(1.5, 0.75)),
        )?;

        ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("HUD: arrows move world camera")
                .font_size_px(18)
                .position(vec2(16.0, viewport.size.y as f32 - 32.0)),
        )?;

        Ok(Self {
            world_layer,
            _hud_layer: hud_layer,
            player,
            gem,
            position: vec2(160.0, 210.0),
            time: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);
        self.time += dt;

        let velocity = vec2(
            axis(ctx, MOVE_LEFT, MOVE_RIGHT) * 160.0,
            axis(ctx, MOVE_UP, MOVE_DOWN) * 120.0,
        );
        self.position += velocity * dt;
        self.position.x = self.position.x.clamp(60.0, 720.0);
        self.position.y = self.position.y.clamp(160.0, 240.0);

        let viewport = ctx.renderer.viewport();
        let camera = Transform2D::translation(vec2(
            viewport.size.x as f32 * 0.5 - self.position.x,
            viewport.size.y as f32 * 0.65 - self.position.y,
        ));
        ctx.renderer.set_layer_transform(self.world_layer, camera)?;

        let mut player = SpriteMutation::new().position(self.position);
        if velocity.x < 0.0 {
            player = player.flip_h(true);
        } else if velocity.x > 0.0 {
            player = player.flip_h(false);
        }
        ctx.renderer.update_sprite(self.player, player)?;

        ctx.renderer
            .update_sprite(self.gem, SpriteMutation::new().rotation(self.time * 1.5))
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
