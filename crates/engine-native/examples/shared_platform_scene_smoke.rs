//! Private native smoke executable for the shared platform-scene example.
//!
//! This runs an audio-bearing shared example through the native smoke capture
//! path so automation covers example-owned audio asset loading without forking
//! the game logic.

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let capture = engine_native::smoke::run_capture::<platform_scene::PlatformScene>(
        engine_native::smoke::SmokeOptions {
            capture_frame: 8,
            max_frames: 9,
        },
    )?;
    validate_capture(&capture)?;
    let path = std::env::var("NATIVE_SHARED_PLATFORM_SCENE_SMOKE_CAPTURE").unwrap_or_else(|_| {
        "/tmp/retro-game-engine-native-shared-platform-scene-smoke.ppm".to_owned()
    });
    engine_native::smoke::write_capture_ppm(&path, &capture)?;
    let pixels = capture.pixel_summary();
    println!(
        "captured shared platform-scene example frame {} at {}x{} to {}: draw_calls={}, batches={}, quads={}, texture_uploads={}, non_blank_pixels={}/{}, avg_rgb={:?}, colors={{sky:{}, ground:{}, gem:{}}}",
        capture.frame,
        capture.size.x,
        capture.size.y,
        path,
        capture.stats.render.draw_calls,
        capture.stats.render.batches,
        capture.stats.render.primitive_counts.quads,
        capture.stats.render.texture_uploads,
        pixels.non_blank_pixels,
        pixels.pixels,
        pixels.average_rgb,
        has_color(&capture, ColorBucket::Sky),
        has_color(&capture, ColorBucket::Ground),
        has_color(&capture, ColorBucket::Gem),
    );
    Ok(())
}

#[cfg(not(feature = "smoke"))]
fn main() {
    eprintln!("enable the engine-native smoke feature to run this example");
}

#[cfg(feature = "smoke")]
#[derive(Debug, Clone, Copy)]
enum ColorBucket {
    Sky,
    Ground,
    Gem,
}

#[cfg(feature = "smoke")]
fn has_color(capture: &engine_native::smoke::Capture, bucket: ColorBucket) -> bool {
    capture
        .pixels_rgba8
        .chunks_exact(4)
        .any(|pixel| match bucket {
            ColorBucket::Sky => pixel[0] < 55 && pixel[1] > 55 && pixel[1] < 115 && pixel[2] > 80,
            ColorBucket::Ground => pixel[0] > 70 && pixel[1] > 120 && pixel[2] < 120,
            ColorBucket::Gem => pixel[0] > 130 && pixel[1] < 90 && pixel[2] < 100,
        })
}

#[cfg(feature = "smoke")]
fn validate_capture(capture: &engine_native::smoke::Capture) -> anyhow::Result<()> {
    if capture.stats.render.primitive_counts.quads < 12 {
        anyhow::bail!(
            "shared platform-scene example should emit a tile/sprite/text scene, got {} quads",
            capture.stats.render.primitive_counts.quads
        );
    }
    if capture.stats.render.draw_calls < 2 {
        anyhow::bail!(
            "shared platform-scene example should emit at least two draw calls, got {}",
            capture.stats.render.draw_calls
        );
    }
    if capture.stats.render.texture_uploads != 0 {
        anyhow::bail!(
            "expected no repeated texture uploads on warm shared platform-scene frame, got {}",
            capture.stats.render.texture_uploads
        );
    }
    for bucket in [ColorBucket::Sky, ColorBucket::Ground, ColorBucket::Gem] {
        if !has_color(capture, bucket) {
            let pixels = capture.pixel_summary();
            anyhow::bail!(
                "shared platform-scene capture did not contain expected {bucket:?} pixels: avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
                pixels.average_rgb,
                pixels.min_rgb,
                pixels.max_rgb
            );
        }
    }
    Ok(())
}
