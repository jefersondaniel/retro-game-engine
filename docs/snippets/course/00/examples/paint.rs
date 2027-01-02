//! Desktop comparison scene for the drawing guides. The listing also
//! replaces the Quick Start library. All pictures are made in memory.

// ANCHOR: paint-game
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
];

pub struct Course {
    stamp: ItemId,
    x: f32,
    dim: bool,
}

impl Game for Course {
    // ANCHOR: paint-config
    fn config() -> GameConfig {
        GameConfig {
            title: "Paint",
            internal_resolution: uvec2(320, 180),
            projection: Projection::IntegerScale,
            render_resolution: RenderResolution::Logical,
            present_filter: PresentFilter::Nearest,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }
    // ANCHOR_END: paint-config

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.5, 0.5, 0.5));
        ctx.renderer.set_frame_image(FrameImage::Kept);
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        // ANCHOR: paint-palette
        let dots = IndexedImageData::new(3, 3, vec![0, 1, 0, 1, 2, 1, 0, 1, 0])?;
        let picture = ctx.renderer.create_indexed_image(dots)?;
        let blue = Color::rgb(0.1, 0.3, 1.0);
        let red = Color::rgb(1.0, 0.2, 0.1);
        for (x, ink) in [(100.0, blue), (184.0, red)] {
            let colors = Palette::from_colors(vec![Color::BLACK, ink, Color::WHITE])?;
            let variant =
                ctx.renderer
                    .palette_variant(picture, colors, MaskPolicy::Index0Transparent)?;
            ctx.renderer.create_sprite(
                SpriteSource::PaletteVariant(variant),
                SpriteInit::new(layer)
                    .position(vec2(x, 16.0))
                    .scale(vec2(12.0, 12.0)),
            )?;
        }
        // ANCHOR_END: paint-palette

        // ANCHOR: paint-blend
        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
        let modes = [
            BlendMode::Alpha,
            BlendMode::Add,
            BlendMode::Subtract,
            BlendMode::Multiply,
        ];
        for (i, mode) in modes.into_iter().enumerate() {
            ctx.renderer.create_sprite(
                SpriteSource::Image(pixel),
                SpriteInit::new(layer)
                    .position(vec2(28.0 + 72.0 * i as f32, 68.0))
                    .scale(vec2(48.0, 48.0))
                    .color_mod(Color::rgba(1.0, 0.5, 0.0, 0.5))
                    .blend(mode),
            )?;
        }
        // ANCHOR_END: paint-blend

        // ANCHOR: paint-clip
        let stamp = ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(vec2(28.0, 136.0))
                .scale(vec2(48.0, 24.0))
                .clip(ItemClip::local_xywh(0.0, 0.0, 0.5, 1.0)?),
        )?;
        // ANCHOR_END: paint-clip
        Ok(Self {
            stamp,
            x: 28.0,
            dim: false,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let player = ctx.input.players().p1();
        // ANCHOR: paint-switch
        if player.up().pressed() {
            let view = ctx.renderer.viewport();
            let next = match view.projection {
                Projection::IntegerScale => Projection::Letterbox,
                Projection::Letterbox => Projection::Stretch,
                Projection::Stretch => Projection::IntegerScale,
            };
            ctx.renderer
                .set_logical_viewport(view.with_projection(next))?;
        }
        // ANCHOR_END: paint-switch
        if player.a().pressed() {
            self.dim = !self.dim;
            let color = if self.dim {
                PresentColor::tint(Color::rgb(0.5, 0.5, 0.5))
            } else {
                PresentColor::identity()
            };
            ctx.renderer.set_present_color(color);
        }

        if player.start().pressed() {
            ctx.renderer.set_clear_mode(ClearMode::Always);
            self.x = 28.0;
        } else if player.right().pressed() {
            ctx.renderer.set_clear_mode(ClearMode::Never);
            self.x = if self.x < 268.0 { self.x + 40.0 } else { 28.0 };
        } else {
            if ctx.renderer.clear_mode() == ClearMode::Never {
                ctx.renderer.repeat_frame();
            }
            return Ok(());
        }
        ctx.renderer.update_sprite(
            self.stamp,
            SpriteMutation::new().position(vec2(self.x, 136.0)),
        )?;
        Ok(())
    }
}

engine::run!(Course);
// ANCHOR_END: paint-game

#[test]
fn projection_table() {
    let size = uvec2(320, 180);
    for (view, origin, extent) in [
        (ViewportConfig::integer_scale(size), (80, 120), (640, 360)),
        (ViewportConfig::letterbox(size), (0, 75), (800, 450)),
        (ViewportConfig::stretch(size), (0, 0), (800, 600)),
    ] {
        let fit = view.fit_to_physical_output(uvec2(800, 600));
        assert_eq!(fit.content_origin_physical.to_array(), [origin.0, origin.1]);
        assert_eq!(fit.content_size_physical.to_array(), [extent.0, extent.1]);
    }
}
