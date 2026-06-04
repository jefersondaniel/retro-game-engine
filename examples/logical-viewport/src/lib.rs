//! Demonstrates a fixed logical viewport with letterbox projection and pointer mapping.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";

struct LogicalViewport {
    pointer_text: ItemId,
}

impl Game for LogicalViewport {
    fn config() -> GameConfig {
        GameConfig {
            title: "Logical Viewport",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            projection: Projection::Letterbox,
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.03, 0.04, 0.07));

        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 10 })?;

        add_rect(
            ctx,
            pixel,
            layer,
            vec2(0.0, 0.0),
            vec2(WIDTH as f32, 4.0),
            Color::rgb(0.95, 0.30, 0.28),
        )?;
        add_rect(
            ctx,
            pixel,
            layer,
            vec2(0.0, HEIGHT as f32 - 4.0),
            vec2(WIDTH as f32, 4.0),
            Color::rgb(0.95, 0.30, 0.28),
        )?;
        add_rect(
            ctx,
            pixel,
            layer,
            vec2(0.0, 0.0),
            vec2(4.0, HEIGHT as f32),
            Color::rgb(0.30, 0.70, 1.00),
        )?;
        add_rect(
            ctx,
            pixel,
            layer,
            vec2(WIDTH as f32 - 4.0, 0.0),
            vec2(4.0, HEIGHT as f32),
            Color::rgb(0.30, 0.70, 1.00),
        )?;

        for (position, color) in [
            (vec2(12.0, 12.0), Color::rgb(1.00, 0.88, 0.18)),
            (
                vec2(WIDTH as f32 - 28.0, 12.0),
                Color::rgb(0.34, 1.00, 0.52),
            ),
            (
                vec2(12.0, HEIGHT as f32 - 28.0),
                Color::rgb(0.95, 0.42, 1.00),
            ),
            (
                vec2(WIDTH as f32 - 28.0, HEIGHT as f32 - 28.0),
                Color::rgb(0.28, 0.95, 1.00),
            ),
        ] {
            add_rect(ctx, pixel, layer, position, vec2(16.0, 16.0), color)?;
        }

        add_rect(
            ctx,
            pixel,
            layer,
            vec2(WIDTH as f32 * 0.5 - 20.0, HEIGHT as f32 * 0.5 - 20.0),
            vec2(40.0, 40.0),
            Color::rgba(1.0, 1.0, 1.0, 0.18),
        )?;

        let font = ctx.assets.load_ttf(FONT_PATH);
        let pointer_text = ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("Pointer: outside logical viewport")
                .font_size_px(18)
                .position(vec2(WIDTH as f32 * 0.5, HEIGHT as f32 - 28.0))
                .color(Color::rgb(1.0, 0.96, 0.72))
                .options(
                    TextOptions::default()
                        .align(TextAlign::Center)
                        .max_width(300.0),
                ),
        )?;

        Ok(Self { pointer_text })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let text = match ctx.input.pointer().position() {
            Some(position) => format!("Pointer: x={:.1}, y={:.1}", position.x, position.y),
            None => "Pointer: outside logical viewport".to_string(),
        };
        ctx.renderer
            .update_text(self.pointer_text, TextMutation::new().text(text))?;
        Ok(())
    }
}

fn add_rect(
    ctx: &mut FrameContext<'_>,
    pixel: Image,
    layer: LayerId,
    position: Vec2,
    size: Vec2,
    color: Color,
) -> anyhow::Result<ItemId> {
    ctx.renderer.create_sprite(
        SpriteSource::Image(pixel),
        SpriteInit::new(layer)
            .position(position)
            .scale(size)
            .color_mod(color),
    )
}

engine::run!(LogicalViewport);
