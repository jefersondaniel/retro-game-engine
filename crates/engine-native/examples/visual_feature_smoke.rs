//! Private native desktop retained-renderer feature smoke executable.
//!
//! This fixture draws in-memory sprites, sprite regions, palette variants,
//! bitmap-font text, meshes, blend modes, and clipping through the real native
//! runtime. It is intentionally private to `engine-native --features smoke` so
//! public examples stay platform-neutral.

#[cfg(feature = "smoke")]
use engine_core::{
    uvec2, vec2, BitmapFontData, BitmapFontMetrics, BitmapFontPageData, BitmapFontPageId,
    BitmapGlyph, BitmapGlyphRect, BlendMode, Color, FrameContext, Game, GameConfig, ImageData,
    IndexedImageData, ItemClip, LayerClip, LayerConfig, MaskPolicy, MeshGeometry, MeshInit,
    MeshSource, MeshVertex, Palette, SpriteInit, SpriteRegionRect, SpriteSource, TextInit,
    TextOptions, TextureFilter, TextureWrap,
};

#[cfg(feature = "smoke")]
struct VisualFeatureSmoke;

#[cfg(feature = "smoke")]
impl Game for VisualFeatureSmoke {
    fn config() -> GameConfig {
        GameConfig {
            title: "Native Visual Feature Smoke",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.015, 0.02, 0.04));

        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let checker = ctx
            .renderer
            .create_image(ImageData::rgba8(16, 16, checker_rgba())?)?;
        let sheet = ctx.renderer.create_sprite_sheet(checker)?;
        let sprite_region = ctx
            .renderer
            .sprite_region(&sheet, SpriteRegionRect::new(0, 0, 8, 8)?)?;
        let indexed =
            ctx.renderer
                .create_indexed_image(IndexedImageData::new(16, 16, indexed_diamond())?)?;
        let palette = ctx.renderer.palette_variant(
            indexed,
            Palette::from_colors(vec![
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgb(0.06, 0.78, 0.42),
                Color::rgb(1.0, 0.92, 0.22),
            ])?,
            MaskPolicy::Index0Transparent,
        )?;
        let font = ctx.renderer.create_bitmap_font(block_bitmap_font()?)?;

        let base_layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let clipped_layer = ctx.renderer.create_layer(LayerConfig { priority: 10 })?;
        let text_layer = ctx.renderer.create_layer(LayerConfig { priority: 20 })?;
        ctx.renderer.set_layer_clip(
            clipped_layer,
            LayerClip::screen_xywh(218.0, 18.0, 74.0, 52.0)?,
        )?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(base_layer)
                .position(vec2(16.0, 18.0))
                .scale(vec2(46.0, 36.0))
                .color_mod(Color::rgb(0.94, 0.12, 0.08)),
        )?;
        ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(sprite_region),
            SpriteInit::new(base_layer)
                .position(vec2(78.0, 18.0))
                .scale_uniform(5.0),
        )?;
        ctx.renderer.create_sprite(
            SpriteSource::PaletteVariant(palette),
            SpriteInit::new(base_layer)
                .position(vec2(140.0, 18.0))
                .scale_uniform(3.0),
        )?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(clipped_layer)
                .position(vec2(204.0, 20.0))
                .scale(vec2(114.0, 48.0))
                .color_mod(Color::rgb(0.85, 0.08, 0.88)),
        )?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(base_layer)
                .position(vec2(26.0, 82.0))
                .scale(vec2(92.0, 36.0))
                .color_mod(Color::rgba(0.05, 0.45, 1.0, 0.68))
                .blend(BlendMode::Alpha)
                .clip(ItemClip::screen_xywh(26.0, 82.0, 54.0, 36.0)?),
        )?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(base_layer)
                .position(vec2(66.0, 92.0))
                .scale(vec2(70.0, 28.0))
                .color_mod(Color::rgba(0.05, 0.9, 0.4, 0.55))
                .blend(BlendMode::Add),
        )?;

        ctx.renderer.create_mesh(
            MeshInit::new(
                base_layer,
                MeshSource::Image(checker),
                quad_mesh(vec2(154.0, 84.0))?,
            )
            .wrap(TextureWrap::Repeat),
        )?;
        ctx.renderer.create_mesh(MeshInit::new(
            base_layer,
            MeshSource::PaletteVariant(palette),
            triangle_mesh()?,
        ))?;

        ctx.renderer.create_text(
            TextInit::new(font, text_layer)
                .text("ABBA")
                .font_size_px(18)
                .position(vec2(22.0, 138.0))
                .color(Color::rgb(0.96, 0.96, 0.92))
                .options(TextOptions::default().filter(TextureFilter::Nearest)),
        )?;

        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let capture = engine_native::smoke::run_capture::<VisualFeatureSmoke>(
        engine_native::smoke::SmokeOptions {
            capture_frame: 4,
            max_frames: 5,
        },
    )?;
    validate_capture(&capture)?;
    let path = std::env::var("NATIVE_VISUAL_FEATURE_SMOKE_CAPTURE")
        .unwrap_or_else(|_| "/tmp/retro-game-engine-native-visual-feature-smoke.ppm".to_owned());
    engine_native::smoke::write_capture_ppm(&path, &capture)?;
    let pixels = capture.pixel_summary();
    println!(
        "captured visual-feature native frame {} at {}x{} to {}: draw_calls={}, batches={}, primitives={}, texture_uploads={}, buffer_data_calls={}, colors={{red:{}, green:{}, yellow:{}, cyan:{}, magenta:{}, white:{}}}, non_blank_pixels={}/{}, avg_rgb={:?}",
        capture.frame,
        capture.size.x,
        capture.size.y,
        path,
        capture.stats.render.draw_calls,
        capture.stats.render.batches,
        capture.stats.render.primitive_counts.total,
        capture.stats.render.texture_uploads,
        capture.stats.gl.buffer_data_calls,
        has_color(&capture, ColorBucket::Red),
        has_color(&capture, ColorBucket::Green),
        has_color(&capture, ColorBucket::Yellow),
        has_color(&capture, ColorBucket::Cyan),
        has_color(&capture, ColorBucket::Magenta),
        has_color(&capture, ColorBucket::White),
        pixels.non_blank_pixels,
        pixels.pixels,
        pixels.average_rgb,
    );
    Ok(())
}

#[cfg(not(feature = "smoke"))]
fn main() {
    eprintln!("enable the engine-native smoke feature to run this example");
}

#[cfg(feature = "smoke")]
fn checker_rgba() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let rgba = match ((x / 4) + (y / 4)) % 2 {
                0 => [28, 210, 232, 255],
                _ => [242, 226, 58, 255],
            };
            pixels.extend_from_slice(&rgba);
        }
    }
    pixels
}

#[cfg(feature = "smoke")]
fn indexed_diamond() -> Vec<u8> {
    let mut indices = Vec::with_capacity(16 * 16);
    for y in 0..16_i32 {
        for x in 0..16_i32 {
            let distance = (x - 8).abs() + (y - 8).abs();
            indices.push(if distance < 4 {
                2
            } else if distance < 8 {
                1
            } else {
                0
            });
        }
    }
    indices
}

#[cfg(feature = "smoke")]
fn block_bitmap_font() -> anyhow::Result<BitmapFontData> {
    let page = BitmapFontPageData::rgba(
        BitmapFontPageId::new(0),
        uvec2(16, 8),
        vec![255; 16 * 8 * 4],
    )?;
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(8))
        .default_advance_px(8.0)
        .space_advance_px(8.0)
        .page(page)
        .glyph(
            BitmapGlyph::new('A')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(0, 0, 8, 8)?)
                .advance_px(8.0),
        )
        .glyph(
            BitmapGlyph::new('B')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(8, 0, 8, 8)?)
                .advance_px(8.0),
        )
        .build()
}

#[cfg(feature = "smoke")]
fn quad_mesh(origin: engine_core::Vec2) -> anyhow::Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: origin + vec2(0.0, 20.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(72.0, 4.0),
                uv: vec2(2.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(8.0, 66.0),
                uv: vec2(0.0, 2.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: origin + vec2(84.0, 54.0),
                uv: vec2(2.0, 2.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

#[cfg(feature = "smoke")]
fn triangle_mesh() -> anyhow::Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: vec2(252.0, 84.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(300.0, 126.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(232.0, 150.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2],
    )
}

#[cfg(feature = "smoke")]
#[derive(Debug, Clone, Copy)]
enum ColorBucket {
    Red,
    Green,
    Yellow,
    Cyan,
    Magenta,
    White,
}

#[cfg(feature = "smoke")]
fn has_color(capture: &engine_native::smoke::Capture, bucket: ColorBucket) -> bool {
    capture
        .pixels_rgba8
        .chunks_exact(4)
        .any(|pixel| match bucket {
            ColorBucket::Red => pixel[0] > 170 && pixel[1] < 90 && pixel[2] < 90,
            ColorBucket::Green => pixel[0] < 100 && pixel[1] > 150 && pixel[2] < 130,
            ColorBucket::Yellow => pixel[0] > 180 && pixel[1] > 160 && pixel[2] < 110,
            ColorBucket::Cyan => pixel[0] < 90 && pixel[1] > 150 && pixel[2] > 150,
            ColorBucket::Magenta => pixel[0] > 150 && pixel[1] < 100 && pixel[2] > 150,
            ColorBucket::White => pixel[0] > 210 && pixel[1] > 210 && pixel[2] > 200,
        })
}

#[cfg(feature = "smoke")]
fn validate_capture(capture: &engine_native::smoke::Capture) -> anyhow::Result<()> {
    if capture.stats.render.draw_calls < 5 {
        anyhow::bail!(
            "expected at least five draw calls across texture/blend/clip paths, got {}",
            capture.stats.render.draw_calls
        );
    }
    if capture.stats.render.batches < 5 {
        anyhow::bail!(
            "expected at least five batches across feature smoke paths, got {}",
            capture.stats.render.batches
        );
    }
    if capture.stats.render.primitive_counts.total < 8 {
        anyhow::bail!(
            "expected at least eight retained primitives, got {}",
            capture.stats.render.primitive_counts.total
        );
    }
    if capture.stats.render.texture_uploads != 0 {
        anyhow::bail!(
            "expected no repeated texture uploads on warm feature frame, got {}",
            capture.stats.render.texture_uploads
        );
    }
    if capture.stats.gl.buffer_data_calls != 0 {
        anyhow::bail!(
            "expected no repeated buffer growth on warm feature frame, got {}",
            capture.stats.gl.buffer_data_calls
        );
    }
    for bucket in [
        ColorBucket::Red,
        ColorBucket::Green,
        ColorBucket::Yellow,
        ColorBucket::Cyan,
        ColorBucket::Magenta,
        ColorBucket::White,
    ] {
        if !has_color(capture, bucket) {
            let pixels = capture.pixel_summary();
            anyhow::bail!(
                "visual feature capture did not contain expected {bucket:?} pixels: avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
                pixels.average_rgb,
                pixels.min_rgb,
                pixels.max_rgb
            );
        }
    }
    Ok(())
}
