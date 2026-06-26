//! Private native smoke executable for the shared clear-color example.
//!
//! This runs the actual `clear-color` example `Game` through the native smoke
//! capture path so representative example automation does not fork game logic.

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let capture = engine_native::smoke::run_capture::<clear_color::ClearColor>(
        engine_native::smoke::SmokeOptions {
            capture_frame: 2,
            max_frames: 3,
        },
    )?;
    validate_capture(&capture)?;
    let path = std::env::var("NATIVE_SHARED_CLEAR_COLOR_SMOKE_CAPTURE").unwrap_or_else(|_| {
        "/tmp/retro-game-engine-native-shared-clear-color-smoke.ppm".to_owned()
    });
    engine_native::smoke::write_capture_ppm(&path, &capture)?;
    let pixels = capture.pixel_summary();
    println!(
        "captured shared clear-color example frame {} at {}x{} to {}: draw_calls={}, batches={}, non_blank_pixels={}/{}, avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
        capture.frame,
        capture.size.x,
        capture.size.y,
        path,
        capture.stats.render.draw_calls,
        capture.stats.render.batches,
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
    if capture.stats.render.draw_calls != 0 {
        anyhow::bail!(
            "shared clear-color example should not emit draw calls, got {}",
            capture.stats.render.draw_calls
        );
    }
    let pixels = capture.pixel_summary();
    if pixels.non_blank_pixels < pixels.pixels / 8 {
        anyhow::bail!(
            "shared clear-color capture looked blank: non_blank_pixels={}/{}, avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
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
            "shared clear-color average RGB was outside expected range: avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
            pixels.average_rgb,
            pixels.min_rgb,
            pixels.max_rgb
        );
    }
    Ok(())
}
