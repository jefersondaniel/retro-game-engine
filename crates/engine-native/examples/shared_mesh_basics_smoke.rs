//! Private native smoke executable for the shared mesh-basics example.
//!
//! This runs the actual `mesh-basics` example `Game` through the native smoke
//! capture path and validates warm-frame renderer stats plus expected colors.

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let capture = engine_native::smoke::run_capture::<mesh_basics::MeshBasics>(
        engine_native::smoke::SmokeOptions {
            capture_frame: 4,
            max_frames: 5,
        },
    )?;
    validate_capture(&capture)?;
    let path = std::env::var("NATIVE_SHARED_MESH_BASICS_SMOKE_CAPTURE").unwrap_or_else(|_| {
        "/tmp/retro-game-engine-native-shared-mesh-basics-smoke.ppm".to_owned()
    });
    engine_native::smoke::write_capture_ppm(&path, &capture)?;
    let pixels = capture.pixel_summary();
    println!(
        "captured shared mesh-basics example frame {} at {}x{} to {}: draw_calls={}, batches={}, meshes={}, texture_uploads={}, buffer_data_calls={}, colors={{blue:{}, green:{}, yellow:{}}}, non_blank_pixels={}/{}, avg_rgb={:?}",
        capture.frame,
        capture.size.x,
        capture.size.y,
        path,
        capture.stats.render.draw_calls,
        capture.stats.render.batches,
        capture.stats.render.primitive_counts.meshes,
        capture.stats.render.texture_uploads,
        capture.stats.gl.buffer_data_calls,
        has_color(&capture, ColorBucket::Blue),
        has_color(&capture, ColorBucket::Green),
        has_color(&capture, ColorBucket::Yellow),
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
#[derive(Debug, Clone, Copy)]
enum ColorBucket {
    Blue,
    Green,
    Yellow,
}

#[cfg(feature = "smoke")]
fn has_color(capture: &engine_native::smoke::Capture, bucket: ColorBucket) -> bool {
    capture
        .pixels_rgba8
        .chunks_exact(4)
        .any(|pixel| match bucket {
            ColorBucket::Blue => pixel[0] < 110 && pixel[1] < 140 && pixel[2] > 130,
            ColorBucket::Green => pixel[0] < 110 && pixel[1] > 150 && pixel[2] < 130,
            ColorBucket::Yellow => pixel[0] > 180 && pixel[1] > 180 && pixel[2] < 190,
        })
}

#[cfg(feature = "smoke")]
fn validate_capture(capture: &engine_native::smoke::Capture) -> anyhow::Result<()> {
    if capture.stats.render.primitive_counts.meshes < 3 {
        anyhow::bail!(
            "shared mesh-basics example should emit at least three meshes, got {}",
            capture.stats.render.primitive_counts.meshes
        );
    }
    if capture.stats.render.draw_calls < 3 {
        anyhow::bail!(
            "shared mesh-basics example should emit at least three draw calls, got {}",
            capture.stats.render.draw_calls
        );
    }
    if capture.stats.render.texture_uploads != 0 {
        anyhow::bail!(
            "expected no repeated texture uploads on warm shared mesh-basics frame, got {}",
            capture.stats.render.texture_uploads
        );
    }
    if capture.stats.gl.buffer_data_calls != 0 {
        anyhow::bail!(
            "expected no repeated buffer growth on warm shared mesh-basics frame, got {}",
            capture.stats.gl.buffer_data_calls
        );
    }
    for bucket in [ColorBucket::Blue, ColorBucket::Green, ColorBucket::Yellow] {
        if !has_color(capture, bucket) {
            let pixels = capture.pixel_summary();
            anyhow::bail!(
                "shared mesh-basics capture did not contain expected {bucket:?} pixels: avg_rgb={:?}, min_rgb={:?}, max_rgb={:?}",
                pixels.average_rgb,
                pixels.min_rgb,
                pixels.max_rgb
            );
        }
    }
    Ok(())
}
