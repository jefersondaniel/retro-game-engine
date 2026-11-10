//! Private native desktop smoke executable for `ClearMode` (ADR 0060).
//!
//! An opaque red square sits on the left until the capture frame, when it
//! moves to the right. Whether the left square is still in the capture
//! depends on the clear mode before and at that frame, and on whether the
//! render resolution keeps an offscreen image anyway. One process checks one
//! case, named by `NATIVE_RETAINED_FRAME_SMOKE_CASE` as
//! `<resolution>:<case>`: `output` or `logical-capped`, then `never`,
//! `always`, `never-after-always` or `always-after-never`.

#[cfg(feature = "smoke")]
use engine_core::{
    uvec2, vec2, ClearMode, Color, FrameContext, Game, GameConfig, ImageData, ItemId, LayerConfig,
    RenderResolution, SpriteInit, SpriteMutation, SpriteSource, Vec2,
};

#[cfg(feature = "smoke")]
const CASE_VARIABLE: &str = "NATIVE_RETAINED_FRAME_SMOKE_CASE";
/// The frame the square moves on, and the one captured.
#[cfg(feature = "smoke")]
const CAPTURE_FRAME: u64 = 4;
#[cfg(feature = "smoke")]
const LOGICAL_WIDTH: u32 = 320;
#[cfg(feature = "smoke")]
const LOGICAL_HEIGHT: u32 = 180;
#[cfg(feature = "smoke")]
const SQUARE_SIZE: f32 = 40.0;
#[cfg(feature = "smoke")]
const FIRST_POSITION: Vec2 = Vec2::new(40.0, 70.0);
#[cfg(feature = "smoke")]
const SECOND_POSITION: Vec2 = Vec2::new(200.0, 70.0);
/// A channel this far from its expected value fails the check; the present
/// pass may filter edges, never the middle of a square.
#[cfg(feature = "smoke")]
const CHANNEL_TOLERANCE: u8 = 8;

#[cfg(feature = "smoke")]
#[derive(Clone, Copy)]
struct Case {
    resolution: RenderResolution,
    before_capture: ClearMode,
    at_capture: ClearMode,
}

#[cfg(feature = "smoke")]
impl Case {
    fn from_environment() -> anyhow::Result<Self> {
        let value = std::env::var(CASE_VARIABLE).unwrap_or_else(|_| "output:never".to_owned());
        let (resolution, case) = value
            .split_once(':')
            .ok_or_else(|| anyhow::anyhow!("{CASE_VARIABLE} must be <resolution>:<case>"))?;
        let resolution = match resolution {
            "output" => RenderResolution::Output,
            "logical-capped" => RenderResolution::LogicalCapped,
            other => anyhow::bail!("unknown resolution {other:?}"),
        };
        let (before_capture, at_capture) = match case {
            "never" => (ClearMode::Never, ClearMode::Never),
            "always" => (ClearMode::Always, ClearMode::Always),
            "never-after-always" => (ClearMode::Always, ClearMode::Never),
            "always-after-never" => (ClearMode::Never, ClearMode::Always),
            other => anyhow::bail!("unknown case {other:?}"),
        };
        Ok(Self {
            resolution,
            before_capture,
            at_capture,
        })
    }

    /// Whether the square of the frames before the capture is still shown.
    fn keeps_first_square(self) -> bool {
        match (self.before_capture, self.at_capture) {
            (_, ClearMode::Always) => false,
            (ClearMode::Never, ClearMode::Never) => true,
            // Only a render resolution that has an image anyway kept the
            // cleared frame before the first `Never` one.
            (ClearMode::Always, ClearMode::Never) => self.resolution != RenderResolution::Output,
        }
    }
}

#[cfg(feature = "smoke")]
struct RetainedFrameSmoke {
    case: Case,
    square: ItemId,
}

#[cfg(feature = "smoke")]
impl Game for RetainedFrameSmoke {
    fn config() -> GameConfig {
        GameConfig {
            title: "Native Retained Frame Smoke",
            internal_resolution: uvec2(LOGICAL_WIDTH, LOGICAL_HEIGHT),
            render_resolution: Case::from_environment()
                .map(|case| case.resolution)
                .unwrap_or_default(),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let case = Case::from_environment()?;
        ctx.renderer.set_clear_color(Color::BLACK);
        ctx.renderer.set_clear_mode(case.before_capture);
        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let square = ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(FIRST_POSITION)
                .scale(vec2(SQUARE_SIZE, SQUARE_SIZE))
                .color_mod(Color::rgb(1.0, 0.0, 0.0)),
        )?;
        Ok(Self { case, square })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.frame == CAPTURE_FRAME {
            ctx.renderer.set_clear_mode(self.case.at_capture);
            ctx.renderer
                .update_sprite(self.square, SpriteMutation::new().position(SECOND_POSITION))?;
        }
        Ok(())
    }
}

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let case = Case::from_environment()?;
    let capture = engine_native::smoke::run_capture::<RetainedFrameSmoke>(
        engine_native::smoke::SmokeOptions {
            capture_frame: CAPTURE_FRAME,
            max_frames: CAPTURE_FRAME + 1,
        },
    )?;
    capture.validate_rgba8_len()?;
    if let Ok(path) = std::env::var("NATIVE_RETAINED_FRAME_SMOKE_CAPTURE") {
        engine_native::smoke::write_capture_ppm(&path, &capture)?;
    }
    let red = [255, 0, 0];
    let black = [0, 0, 0];
    let first = sample(&capture, FIRST_POSITION);
    let second = sample(&capture, SECOND_POSITION);
    let expected_first = if case.keeps_first_square() {
        red
    } else {
        black
    };
    let value = std::env::var(CASE_VARIABLE).unwrap_or_default();
    println!(
        "retained frame case {value}: frame {} at {}x{}, first square {first:?} (expected {expected_first:?}), second {second:?}",
        capture.frame, capture.size.x, capture.size.y
    );
    if !close(second, red) {
        anyhow::bail!("the square of the captured frame is missing: {second:?}");
    }
    if !close(first, expected_first) {
        anyhow::bail!(
            "case {value}: the first square's place shows {first:?}, expected {expected_first:?}"
        );
    }
    Ok(())
}

#[cfg(not(feature = "smoke"))]
fn main() {
    eprintln!("enable the engine-native smoke feature to run this example");
}

/// The RGB at the middle of the square placed at `position`, in the capture's
/// top-left row order. The window keeps the logical aspect, so one scale
/// maps both axes.
#[cfg(feature = "smoke")]
fn sample(capture: &engine_native::smoke::Capture, position: Vec2) -> [u8; 3] {
    let scale = capture.size.x as f32 / LOGICAL_WIDTH as f32;
    let middle = (position + Vec2::splat(SQUARE_SIZE / 2.0)) * scale;
    let x = (middle.x as u32).min(capture.size.x - 1);
    let y = (middle.y as u32).min(capture.size.y - 1);
    let offset = ((y * capture.size.x + x) * 4) as usize;
    let pixel = &capture.pixels_rgba8[offset..offset + 3];
    [pixel[0], pixel[1], pixel[2]]
}

#[cfg(feature = "smoke")]
fn close(actual: [u8; 3], expected: [u8; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(&actual, expected)| actual.abs_diff(expected) <= CHANNEL_TOLERANCE)
}
