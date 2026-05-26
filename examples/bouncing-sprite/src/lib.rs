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
    position: (f32, f32),
    velocity: (f32, f32),
    scale: f32,
    speed: f32,
}

impl Game for BouncingSprite {
    fn config() -> GameConfig {
        GameConfig {
            title: "Bouncing Sprite",
            internal_resolution: (WIDTH, HEIGHT),
            audio: AudioConfig::default(),
            input: InputConfig::new(INPUT_BINDINGS),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.07, 0.12));

        let image = ctx.assets.load_image(SPRITE_PATH);
        let jump_sound = ctx.assets.load_audio(JUMP_SOUND_PATH);
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let mut init = SpriteInit::new(layer);
        init.position = (48.0, 48.0);
        init.scale = (1.0, 1.0);
        let sprite = ctx
            .renderer
            .create_sprite(SpriteSource::Image(image.clone()), init)?;

        Ok(Self {
            image,
            jump_sound,
            sprite,
            position: (48.0, 48.0),
            velocity: (110.0, 82.0),
            scale: 1.0,
            speed: 140.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);

        if ctx.input.action(TOGGLE_SPEED).pressed() {
            self.speed = if self.speed < 200.0 { 260.0 } else { 140.0 };
        }

        let direction = (
            input_axis(ctx, MOVE_LEFT, MOVE_RIGHT),
            input_axis(ctx, MOVE_UP, MOVE_DOWN),
        );
        if direction != (0.0, 0.0) {
            let length = (direction.0 * direction.0 + direction.1 * direction.1).sqrt();
            self.velocity = (
                direction.0 / length * self.speed,
                direction.1 / length * self.speed,
            );
        }

        if ctx.input.action(POINTER_TARGET).is_down() {
            if let Some((x, y)) = ctx.input.pointer().position() {
                let (sprite_width, sprite_height) = self.image.dimensions().unwrap_or((16, 16));
                self.position = (
                    x - sprite_width as f32 * self.scale * 0.5,
                    y - sprite_height as f32 * self.scale * 0.5,
                );
            }
        }

        self.position.0 += self.velocity.0 * dt;
        self.position.1 += self.velocity.1 * dt;

        if let Some((sprite_width, sprite_height)) = self.image.dimensions() {
            let max_x = WIDTH as f32 - sprite_width as f32 * self.scale;
            let max_y = HEIGHT as f32 - sprite_height as f32 * self.scale;
            let mut bounced = false;

            if self.position.0 <= 0.0 || self.position.0 >= max_x {
                self.position.0 = self.position.0.clamp(0.0, max_x.max(0.0));
                self.velocity.0 = -self.velocity.0;
                bounced = true;
            }
            if self.position.1 <= 0.0 || self.position.1 >= max_y {
                self.position.1 = self.position.1.clamp(0.0, max_y.max(0.0));
                self.velocity.1 = -self.velocity.1;
                bounced = true;
            }
            if bounced {
                ctx.audio.play(&self.jump_sound, PlayParams::default())?;
            }
        }

        let mut mutation = SpriteMutation::new();
        mutation.set_position(self.position.0, self.position.1);
        mutation.set_scale(self.scale);
        ctx.renderer.update_sprite(self.sprite, mutation)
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
