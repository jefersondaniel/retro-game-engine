//! Loads shared Kenney sprite and audio assets for an interactive bounce demo.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SPRITE_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png";
const JUMP_SOUND_PATH: &str = "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg";
const MOVE_LEFT: &str = "move_left";
const MOVE_RIGHT: &str = "move_right";
const MOVE_UP: &str = "move_up";
const MOVE_DOWN: &str = "move_down";
const TOGGLE_SPEED: &str = "toggle_speed";
const POINTER_TARGET: &str = "pointer_target";

const INPUT_BINDINGS: &[InputBinding] = &[
    InputBinding::player(MOVE_LEFT, 0, PlayerButton::Left),
    InputBinding::player(MOVE_RIGHT, 0, PlayerButton::Right),
    InputBinding::player(MOVE_UP, 0, PlayerButton::Up),
    InputBinding::player(MOVE_DOWN, 0, PlayerButton::Down),
    InputBinding::player(TOGGLE_SPEED, 0, PlayerButton::ActionSouth),
    InputBinding::pointer(POINTER_TARGET, PointerButton::Primary),
];

struct BouncingSprite {
    image: Image,
    jump_sound: Sound,
    sprite: ItemId,
    position: Vec2,
    velocity: Vec2,
    scale: f32,
    speed: f32,
}

impl Game for BouncingSprite {
    fn config() -> GameConfig {
        GameConfig {
            title: "Bouncing Sprite",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            audio: AudioConfig::default(),
            input: InputConfig::new(INPUT_BINDINGS),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.07, 0.12));

        let image = ctx.assets.load_image(SPRITE_PATH);
        let jump_sound = ctx.assets.load_audio(JUMP_SOUND_PATH);
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(vec2(48.0, 48.0)),
        )?;

        Ok(Self {
            image,
            jump_sound,
            sprite,
            position: vec2(48.0, 48.0),
            velocity: vec2(110.0, 82.0),
            scale: 1.0,
            speed: 140.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);

        if ctx.input.action(TOGGLE_SPEED).pressed() {
            self.speed = if self.speed < 200.0 { 260.0 } else { 140.0 };
        }

        let direction = vec2(
            input_axis(ctx, MOVE_LEFT, MOVE_RIGHT),
            input_axis(ctx, MOVE_UP, MOVE_DOWN),
        );
        if direction != Vec2::ZERO {
            self.velocity = direction.normalize() * self.speed;
        }

        if ctx.input.action(POINTER_TARGET).is_down() {
            if let Some(position) = ctx.input.pointer().position() {
                let (sprite_width, sprite_height) = ctx
                    .renderer
                    .image_dimensions(self.image)?
                    .unwrap_or((16, 16));
                let sprite_size = vec2(sprite_width as f32, sprite_height as f32);
                self.position = position - sprite_size * self.scale * 0.5;
            }
        }

        self.position += self.velocity * dt;

        if let Some((sprite_width, sprite_height)) = ctx.renderer.image_dimensions(self.image)? {
            let max = vec2(
                WIDTH as f32 - sprite_width as f32 * self.scale,
                HEIGHT as f32 - sprite_height as f32 * self.scale,
            );
            let mut bounced = false;

            if self.position.x <= 0.0 || self.position.x >= max.x {
                self.position.x = self.position.x.clamp(0.0, max.x.max(0.0));
                self.velocity.x = -self.velocity.x;
                bounced = true;
            }
            if self.position.y <= 0.0 || self.position.y >= max.y {
                self.position.y = self.position.y.clamp(0.0, max.y.max(0.0));
                self.velocity.y = -self.velocity.y;
                bounced = true;
            }
            if bounced {
                ctx.audio.play(self.jump_sound, PlayParams::default())?;
            }
        }

        ctx.renderer.update_sprite(
            self.sprite,
            SpriteMutation::new()
                .position(self.position)
                .scale_uniform(self.scale),
        )
    }
}

fn input_axis(ctx: &FrameContext<'_>, negative: &str, positive: &str) -> f32 {
    let mut axis = 0.0;
    if ctx.input.action(negative).is_down() {
        axis -= 1.0;
    }
    if ctx.input.action(positive).is_down() {
        axis += 1.0;
    }
    axis
}

engine::run!(BouncingSprite);
