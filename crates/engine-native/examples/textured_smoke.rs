//! Private native desktop textured-render smoke executable.
//!
//! It creates an in-memory RGBA image, draws it as a scaled sprite through the
//! real native runtime, captures a warm frame, and validates both pixels and
//! render statistics.

#[cfg(feature = "smoke")]
use engine_core::{
    uvec2, vec2, Color, FrameContext, Game, GameConfig, ImageData, LayerConfig, SpriteInit,
    SpriteSource,
};

#[cfg(feature = "smoke")]
struct TexturedSmoke;

#[cfg(feature = "smoke")]
impl Game for TexturedSmoke {
    fn config() -> GameConfig {
        GameConfig {
            title: "Native Textured Smoke",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.02, 0.03, 0.06));
        let image = ctx
            .renderer
            .create_image(ImageData::rgba8(16, 16, checker_rgba())?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer)
                .position(vec2(128.0, 58.0))
                .scale_uniform(4.0),
        )?;
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let capture =
        engine_native::smoke::run_capture::<TexturedSmoke>(engine_native::smoke::SmokeOptions {
            capture_frame: 3,
            max_frames: 4,
        })?;
    validate_capture(&capture)?;
    let path = std::env::var("NATIVE_TEXTURED_SMOKE_CAPTURE")
        .unwrap_or_else(|_| "/tmp/retro-game-engine-native-textured-smoke.ppm".to_owned());
    engine_native::smoke::write_capture_ppm(&path, &capture)?;
    let pixels = capture.pixel_summary();
    println!(
        "captured textured native frame {} at {}x{} to {}: draw_calls={}, batches={}, texture_uploads={}, buffer_data_calls={}, non_blank_pixels={}/{}, avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
        capture.frame,
        capture.size.x,
        capture.size.y,
        path,
        capture.stats.render.draw_calls,
        capture.stats.render.batches,
        capture.stats.render.texture_uploads,
        capture.stats.gl.buffer_data_calls,
        pixels.non_blank_pixels,
        pixels.pixels,
        pixels.average_rgb,
        pixels.min_rgb,
        pixels.max_rgb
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
            let warm = ((x / 4) + (y / 4)) % 2 == 0;
            let rgba = if warm {
                [235, 80, 36, 255]
            } else {
                [46, 202, 120, 255]
            };
            pixels.extend_from_slice(&rgba);
        }
    }
    pixels
}

#[cfg(feature = "smoke")]
fn validate_capture(capture: &engine_native::smoke::Capture) -> anyhow::Result<()> {
    // Draw calls and batches are the OpenGL renderer's; the CPU renderer
    // draws nothing again on a frame that did not change.
    let submitted = !engine_native::smoke::draws_on_the_cpu();
    if submitted && capture.stats.render.draw_calls != 1 {
        anyhow::bail!(
            "expected one draw call on warm textured frame, got {}",
            capture.stats.render.draw_calls
        );
    }
    if submitted && capture.stats.render.batches != 1 {
        anyhow::bail!(
            "expected one batch on warm textured frame, got {}",
            capture.stats.render.batches
        );
    }
    if capture.stats.render.texture_uploads != 0 {
        anyhow::bail!(
            "expected no repeated texture uploads on warm frame, got {}",
            capture.stats.render.texture_uploads
        );
    }

    let has_warm = capture
        .pixels_rgba8
        .chunks_exact(4)
        .any(|pixel| pixel[0] > 180 && pixel[1] > 40 && pixel[2] < 80);
    let has_cool = capture
        .pixels_rgba8
        .chunks_exact(4)
        .any(|pixel| pixel[0] < 80 && pixel[1] > 150 && pixel[2] > 80);
    if !has_warm || !has_cool {
        let pixels = capture.pixel_summary();
        anyhow::bail!(
            "textured capture did not contain both expected sprite colors: has_warm={has_warm}, has_cool={has_cool}, avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
            pixels.average_rgb,
            pixels.min_rgb,
            pixels.max_rgb
        );
    }
    Ok(())
}
