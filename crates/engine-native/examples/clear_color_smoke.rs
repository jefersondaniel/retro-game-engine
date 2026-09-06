//! Private native desktop smoke executable.
//!
//! It renders a minimal game through the real native runtime, captures the warm
//! drawable, validates that pixels are not blank, and writes a simple PPM image
//! for local inspection.

#[cfg(feature = "smoke")]
use engine_core::{Color, FrameContext, Game, GameConfig, UVec2};

#[cfg(feature = "smoke")]
struct SmokeClearColor;

#[cfg(feature = "smoke")]
impl Game for SmokeClearColor {
    fn config() -> GameConfig {
        GameConfig {
            title: "Native Smoke",
            internal_resolution: UVec2::new(320, 180),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.11, 0.18));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let capture =
        engine_native::smoke::run_capture::<SmokeClearColor>(engine_native::smoke::SmokeOptions {
            capture_frame: 2,
            max_frames: 3,
        })?;
    validate_capture(&capture)?;
    let path = std::env::var("NATIVE_SMOKE_CAPTURE")
        .unwrap_or_else(|_| "/tmp/retro-game-engine-native-smoke.ppm".to_owned());
    engine_native::smoke::write_capture_ppm(&path, &capture)?;
    let pixels = capture.pixel_summary();
    println!(
        "captured native frame {} at {}x{} to {}: draw_calls={}, batches={}, uploads={}, non_blank_pixels={}/{}, avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
        capture.frame,
        capture.size.x,
        capture.size.y,
        path,
        capture.stats.render.draw_calls,
        capture.stats.render.batches,
        capture.stats.render.texture_uploads,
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
fn validate_capture(capture: &engine_native::smoke::Capture) -> anyhow::Result<()> {
    capture.validate_rgba8_len()?;
    let pixels = capture.pixel_summary();
    if pixels.non_blank_pixels < pixels.pixels / 8 {
        anyhow::bail!(
            "native capture looked blank: non_blank_pixels={}/{}, avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
            pixels.non_blank_pixels,
            pixels.pixels,
            pixels.average_rgb,
            pixels.min_rgb,
            pixels.max_rgb
        );
    }
    if !(10..=35).contains(&pixels.average_rgb[0])
        || !(15..=45).contains(&pixels.average_rgb[1])
        || !(30..=65).contains(&pixels.average_rgb[2])
    {
        anyhow::bail!(
            "native clear-color capture average RGB was outside the expected range: avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
            pixels.average_rgb,
            pixels.min_rgb,
            pixels.max_rgb
        );
    }
    Ok(())
}
