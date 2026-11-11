//! Private native desktop smoke executable for `ClearMode`, `FrameImage` and
//! `Renderer::repeat_frame` (ADR 0060).
//!
//! One process checks one case, named by `NATIVE_RETAINED_FRAME_SMOKE_CASE`
//! as `<resolution>:<case>`, the resolution being `output` or
//! `logical-capped`. Two kinds of case:
//!
//! - Moving cases: an opaque red square sits at one place per phase, and each
//!   phase has a clear mode. The capture shows which earlier places kept
//!   their red: `never`, `always`, `never-after-always`,
//!   `always-after-never`, `never-always-never` (an image left behind by a
//!   direct frame must not come back) and `never-after-always-kept` (the
//!   frames before stay under `FrameImage::Kept` on every resolution).
//! - Translucent cases: a half-transparent red square drawn over black,
//!   without clearing, on some frames, and shown again unchanged with
//!   `repeat_frame` on the others. What builds up must follow the frames
//!   drawn, not the frames shown: `translucent` draws three frames then
//!   repeats, `translucent-repeated` draws every other frame (two
//!   presentations a draw) and prewarms a new image while repeating, and
//!   `translucent-unrepeated` draws every frame, to show the check sees it.
//! - Present color cases: the frame is cleared to a known color, and shown
//!   with `Renderer::set_present_color` halving it. `present-color` clears
//!   every frame; `present-color-kept` clears once, then repeats the kept
//!   image under the change; `present-color-undone` then shows it with the
//!   identity again, to show the image itself was never changed.
//! - Held cases: frames are cleared, and the square moves while every frame
//!   from then is repeated, as a game does while it isn't ready to show what
//!   changed. Where an image holds the cleared frames (`logical-capped`, or
//!   `always-held-kept`), the square stays where it was; `output:always-held`
//!   has none, so it is drawn as usual and the square shows where it went.

#[cfg(feature = "smoke")]
use engine_core::{
    uvec2, vec2, BlendMode, ClearMode, Color, FrameContext, FrameImage, Game, GameConfig,
    ImageData, ItemId, LayerConfig, PresentColor, RenderResolution, SpriteInit, SpriteMutation,
    SpriteSource, Vec2,
};

#[cfg(feature = "smoke")]
const CASE_VARIABLE: &str = "NATIVE_RETAINED_FRAME_SMOKE_CASE";
#[cfg(feature = "smoke")]
const LOGICAL_WIDTH: u32 = 320;
#[cfg(feature = "smoke")]
const LOGICAL_HEIGHT: u32 = 180;
#[cfg(feature = "smoke")]
const SQUARE_SIZE: f32 = 40.0;
/// Where the square sits in each phase of a moving case.
#[cfg(feature = "smoke")]
const PLACES: [Vec2; 3] = [
    Vec2::new(20.0, 70.0),
    Vec2::new(120.0, 70.0),
    Vec2::new(220.0, 70.0),
];
/// Frames each phase of a moving case lasts, but the last, which is the
/// captured frame.
#[cfg(feature = "smoke")]
const PHASE_FRAMES: u64 = 2;
/// The translucent cases' capture frame.
#[cfg(feature = "smoke")]
const TRANSLUCENT_CAPTURE_FRAME: u64 = 6;
/// The translucent square's alpha: each draw covers half of what is there.
#[cfg(feature = "smoke")]
const TRANSLUCENT_ALPHA: f32 = 0.5;
/// A channel this far from its expected value fails the check; the present
/// pass may filter edges, never the middle of a square, and blending rounds
/// once a draw.
#[cfg(feature = "smoke")]
const CHANNEL_TOLERANCE: u8 = 8;

/// The present color cases' clear color, in bytes, and the multiply that
/// halves it as it is shown.
#[cfg(feature = "smoke")]
const PATCH: [u8; 3] = [200, 100, 50];
#[cfg(feature = "smoke")]
const PRESENT_MULTIPLY: f32 = 0.5;
/// The present color cases' capture frame.
#[cfg(feature = "smoke")]
const PRESENTED_CAPTURE_FRAME: u64 = 4;
/// The held cases' first repeated frame, where the square moves, and their
/// capture frame.
#[cfg(feature = "smoke")]
const HELD_FROM: u64 = 2;
#[cfg(feature = "smoke")]
const HELD_CAPTURE_FRAME: u64 = 4;
/// The present color is exact but for the output's rounding.
#[cfg(feature = "smoke")]
const PRESENTED_TOLERANCE: u8 = 1;

#[cfg(feature = "smoke")]
#[derive(Clone, Copy)]
enum Kind {
    /// The clear mode of each phase; the square moves to the next place as
    /// each phase starts.
    Moving(&'static [ClearMode]),
    /// Whether the frame of each index is drawn (`true`) or repeated.
    Translucent(fn(u64) -> bool),
    /// Whether each frame is cleared (`true`) or repeated, and whether it is
    /// shown halved.
    Presented {
        cleared: fn(u64) -> bool,
        halved: fn(u64) -> bool,
    },
    /// Cleared every frame; the square moves from the first place to the
    /// second at `HELD_FROM`, and every frame from then is repeated.
    Held,
}

#[cfg(feature = "smoke")]
#[derive(Clone, Copy)]
struct Case {
    resolution: RenderResolution,
    frame_image: FrameImage,
    kind: Kind,
    /// Prewarm a new image on the first repeated frame, and require its upload
    /// done by the capture.
    prewarms_while_repeating: bool,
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
        use ClearMode::{Always, Never};
        let (kind, frame_image, prewarms_while_repeating) = match case {
            "never" => (Kind::Moving(&[Never, Never]), FrameImage::WhenNeeded, false),
            "always" => (
                Kind::Moving(&[Always, Always]),
                FrameImage::WhenNeeded,
                false,
            ),
            "never-after-always" => (
                Kind::Moving(&[Always, Never]),
                FrameImage::WhenNeeded,
                false,
            ),
            "always-after-never" => (
                Kind::Moving(&[Never, Always]),
                FrameImage::WhenNeeded,
                false,
            ),
            "never-always-never" => (
                Kind::Moving(&[Never, Always, Never]),
                FrameImage::WhenNeeded,
                false,
            ),
            "never-after-always-kept" => (Kind::Moving(&[Always, Never]), FrameImage::Kept, false),
            "translucent" => (
                Kind::Translucent(|frame| frame < 3),
                FrameImage::WhenNeeded,
                false,
            ),
            "translucent-repeated" => (
                Kind::Translucent(|frame| frame.is_multiple_of(2) && frame < 6),
                FrameImage::WhenNeeded,
                true,
            ),
            "translucent-unrepeated" => {
                (Kind::Translucent(|_| true), FrameImage::WhenNeeded, false)
            }
            "present-color" => (
                Kind::Presented {
                    cleared: |_| true,
                    halved: |frame| frame >= 1,
                },
                FrameImage::WhenNeeded,
                false,
            ),
            "present-color-kept" => (
                Kind::Presented {
                    cleared: |frame| frame == 0,
                    halved: |frame| frame >= 1,
                },
                FrameImage::WhenNeeded,
                false,
            ),
            "present-color-undone" => (
                Kind::Presented {
                    cleared: |frame| frame == 0,
                    halved: |frame| (1..3).contains(&frame),
                },
                FrameImage::WhenNeeded,
                false,
            ),
            "always-held" => (Kind::Held, FrameImage::WhenNeeded, false),
            "always-held-kept" => (Kind::Held, FrameImage::Kept, false),
            other => anyhow::bail!("unknown case {other:?}"),
        };
        Ok(Self {
            resolution,
            frame_image,
            kind,
            prewarms_while_repeating,
        })
    }

    fn capture_frame(self) -> u64 {
        match self.kind {
            Kind::Moving(phases) => PHASE_FRAMES * (phases.len() as u64 - 1),
            Kind::Translucent(_) => TRANSLUCENT_CAPTURE_FRAME,
            Kind::Presented { .. } => PRESENTED_CAPTURE_FRAME,
            Kind::Held => HELD_CAPTURE_FRAME,
        }
    }

    /// Whether cleared frames go into an offscreen image too, which can then
    /// show them again.
    fn keeps_cleared_frames(self) -> bool {
        self.frame_image == FrameImage::Kept || self.resolution != RenderResolution::Output
    }

    /// The red each earlier place shows in a moving case, the captured
    /// place being red.
    fn expected_places(self, phases: &[ClearMode]) -> Vec<u8> {
        let last = phases.len() - 1;
        (0..last)
            .map(|phase| {
                // A place keeps its red while no later frame cleared, and the
                // frames since it was drawn all went into a kept image.
                let cleared_later = phases[phase + 1..].contains(&ClearMode::Always);
                let kept = phases[phase] == ClearMode::Never || self.keeps_cleared_frames();
                if !cleared_later && kept {
                    u8::MAX
                } else {
                    0
                }
            })
            .collect()
    }

    /// The red of the translucent square after the frames drawn by the
    /// capture: each draw covers half of what was there with full red.
    fn expected_translucent_red(draws: u32) -> u8 {
        let uncovered = (1.0 - TRANSLUCENT_ALPHA).powi(draws as i32);
        ((1.0 - uncovered) * f32::from(u8::MAX)).round() as u8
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
        ctx.renderer.set_frame_image(case.frame_image);
        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let (position, color, blend) = match case.kind {
            Kind::Moving(_) | Kind::Presented { .. } | Kind::Held => {
                (PLACES[0], Color::rgb(1.0, 0.0, 0.0), BlendMode::Alpha)
            }
            Kind::Translucent(_) => (
                PLACES[1],
                Color::rgba(1.0, 0.0, 0.0, TRANSLUCENT_ALPHA),
                BlendMode::Alpha,
            ),
        };
        let square = ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(position)
                .scale(vec2(SQUARE_SIZE, SQUARE_SIZE))
                .color_mod(color)
                .blend(blend),
        )?;
        Ok(Self { case, square })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match self.case.kind {
            Kind::Moving(phases) => {
                let phase = ((ctx.frame / PHASE_FRAMES) as usize).min(phases.len() - 1);
                ctx.renderer.set_clear_mode(phases[phase]);
                if ctx.frame.is_multiple_of(PHASE_FRAMES) {
                    ctx.renderer.update_sprite(
                        self.square,
                        SpriteMutation::new().position(PLACES[phase]),
                    )?;
                }
            }
            Kind::Translucent(draws) => {
                ctx.renderer.set_clear_mode(ClearMode::Never);
                if !draws(ctx.frame) {
                    ctx.renderer.repeat_frame();
                    if self.case.prewarms_while_repeating && ctx.frame == 1 {
                        // An upload the game waits for while nothing changes.
                        let waited = ctx.renderer.create_image(ImageData::rgba8(
                            2,
                            2,
                            vec![255; 2 * 2 * 4],
                        )?)?;
                        ctx.renderer.prewarm(&SpriteSource::Image(waited));
                    }
                }
                if ctx.frame == TRANSLUCENT_CAPTURE_FRAME && ctx.renderer.has_pending_work() {
                    anyhow::bail!("the prewarmed upload never happened while frames repeated");
                }
            }
            Kind::Presented { cleared, halved } => {
                let [red, green, blue] =
                    PATCH.map(|channel| f32::from(channel) / f32::from(u8::MAX));
                ctx.renderer.set_clear_color(Color::rgb(red, green, blue));
                if cleared(ctx.frame) {
                    ctx.renderer.set_clear_mode(ClearMode::Always);
                } else {
                    ctx.renderer.set_clear_mode(ClearMode::Never);
                    ctx.renderer.repeat_frame();
                }
                ctx.renderer.set_present_color(if halved(ctx.frame) {
                    PresentColor::tint(Color::rgb(
                        PRESENT_MULTIPLY,
                        PRESENT_MULTIPLY,
                        PRESENT_MULTIPLY,
                    ))
                } else {
                    PresentColor::identity()
                });
            }
            Kind::Held => {
                ctx.renderer.set_clear_mode(ClearMode::Always);
                if ctx.frame == HELD_FROM {
                    ctx.renderer
                        .update_sprite(self.square, SpriteMutation::new().position(PLACES[1]))?;
                }
                if ctx.frame >= HELD_FROM {
                    ctx.renderer.repeat_frame();
                }
            }
        }
        Ok(())
    }
}

#[cfg(feature = "smoke")]
fn main() -> anyhow::Result<()> {
    let case = Case::from_environment()?;
    let capture_frame = case.capture_frame();
    let capture = engine_native::smoke::run_capture::<RetainedFrameSmoke>(
        engine_native::smoke::SmokeOptions {
            capture_frame,
            max_frames: capture_frame + 1,
        },
    )?;
    capture.validate_rgba8_len()?;
    if let Ok(path) = std::env::var("NATIVE_RETAINED_FRAME_SMOKE_CAPTURE") {
        engine_native::smoke::write_capture_ppm(&path, &capture)?;
    }
    let value = std::env::var(CASE_VARIABLE).unwrap_or_default();
    match case.kind {
        Kind::Moving(phases) => {
            let last = sample(&capture, PLACES[phases.len() - 1]);
            if !close(last, [u8::MAX, 0, 0]) {
                anyhow::bail!("case {value}: the captured frame's square is missing: {last:?}");
            }
            let expected = case.expected_places(phases);
            let shown: Vec<[u8; 3]> = PLACES[..phases.len() - 1]
                .iter()
                .map(|&place| sample(&capture, place))
                .collect();
            println!(
                "retained frame case {value}: earlier places {shown:?}, expected red {expected:?}"
            );
            for (place, (shown, red)) in shown.iter().zip(&expected).enumerate() {
                if !close(*shown, [*red, 0, 0]) {
                    anyhow::bail!(
                        "case {value}: place {place} shows {shown:?}, expected red {red}"
                    );
                }
            }
        }
        Kind::Translucent(draws) => {
            let drawn = (0..=capture_frame).filter(|&frame| draws(frame)).count() as u32;
            let expected = Case::expected_translucent_red(drawn);
            let shown = sample(&capture, PLACES[1]);
            println!(
                "retained frame case {value}: {drawn} frames drawn of {}, red {} (expected {expected})",
                capture_frame + 1,
                shown[0]
            );
            if !close(shown, [expected, 0, 0]) {
                anyhow::bail!("case {value}: the square shows {shown:?}, expected red {expected}");
            }
        }
        Kind::Presented { halved, .. } => {
            let multiply = if halved(capture_frame) {
                PRESENT_MULTIPLY
            } else {
                1.0
            };
            let expected = PATCH.map(|channel| (f32::from(channel) * multiply).round() as u8);
            let shown = sample(&capture, PLACES[1]);
            println!("retained frame case {value}: shows {shown:?} (expected {expected:?})");
            let exact = shown
                .iter()
                .zip(expected)
                .all(|(&shown, expected)| shown.abs_diff(expected) <= PRESENTED_TOLERANCE);
            if !exact {
                anyhow::bail!("case {value}: shows {shown:?}, expected {expected:?}");
            }
        }
        Kind::Held => {
            // The square stays at the first place where the frame before is
            // shown again, and is drawn at the second otherwise.
            let (stayed, moved) = if case.keeps_cleared_frames() {
                (u8::MAX, 0)
            } else {
                (0, u8::MAX)
            };
            let first = sample(&capture, PLACES[0]);
            let second = sample(&capture, PLACES[1]);
            println!(
                "retained frame case {value}: first place {first:?}, second {second:?} (expected red {stayed}, {moved})"
            );
            if !close(first, [stayed, 0, 0]) || !close(second, [moved, 0, 0]) {
                anyhow::bail!(
                    "case {value}: places show {first:?} and {second:?}, expected red {stayed} and {moved}"
                );
            }
        }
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
