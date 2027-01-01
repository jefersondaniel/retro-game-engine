// ANCHOR: game
// ANCHOR: imports
use engine::prelude::*;
// ANCHOR_END: imports

// ANCHOR: keys
const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];
// ANCHOR_END: keys

// ANCHOR: movement
const SPEED: f32 = 300.0;

fn direction(ctx: &FrameContext<'_>) -> f32 {
    let player = ctx.input.players().p1();
    let mut direction = 0.0;
    if player.left().is_down() {
        direction -= 1.0;
    }
    if player.right().is_down() {
        direction += 1.0;
    }
    direction
}

fn move_x(x: f32, direction: f32, seconds: f32, width: f32) -> f32 {
    (x + direction * SPEED * seconds).clamp(64.0, width - 64.0)
}
// ANCHOR_END: movement

// ANCHOR: image-ready
fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}
// ANCHOR_END: image-ready

// ANCHOR: moving
pub struct Course {
    image: Image,
    character: ItemId,
    x: f32,
}
// ANCHOR_END: moving

impl Game for Course {
    // ANCHOR: config-walk
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }
    // ANCHOR_END: config-walk

    // ANCHOR: new-moving
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let x = 96.0;

        let character = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(x, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self {
            image,
            character,
            x,
        })
    }
    // ANCHOR_END: new-moving

    // ANCHOR: frame-moving
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !image_ready(ctx, self.image, "assets/characters/beige_idle.png")? || !ctx.focused {
            return Ok(());
        }

        self.x = move_x(self.x, direction(ctx), ctx.dt.as_secs_f32(), 640.0);
        ctx.renderer.update_sprite(
            self.character,
            SpriteMutation::new().position(vec2(self.x, 168.0)),
        )
    }
    // ANCHOR_END: frame-moving
}

engine::run!(Course);
// ANCHOR_END: game
