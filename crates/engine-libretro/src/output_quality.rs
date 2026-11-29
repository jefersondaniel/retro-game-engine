//! How finely a frame smaller than the game is drawn, and the core option
//! that chooses it, "Output quality" (ADR 0101).
//!
//! The frame handed to the frontend may be smaller than the game's logical
//! size (`output_size.rs`, ADR 0100). Drawn straight at that size, art is
//! sampled once per frame pixel: palette images are sampled nearest, so a
//! 1280x720 game drawn at 480x270 keeps about three source texels in eight
//! along each axis, and thin strokes, letters and slowly scrolling detail
//! break up and crawl. `Smooth` and `Sharp` draw the scene larger, 1.5 and
//! 2 times the frame on each side and never larger than the game, into an
//! offscreen image, then scale that down to the frame with linear filtering
//! (`GlowRenderer::render_supersampled`). The frontend is handed the same
//! frame either way: the geometry and the maximum announced do not change.
//!
//! The cost grows with the factor squared: 2.25 and 4 times the pixels of
//! the frame, plus one copy of the image. On a Mali-400 handheld with a
//! 480x272 screen, a 1280x720 game measured during a fight at a median
//! 60.4 frames a second on `Fast`, 59.6 on `Smooth` (4 of 44 seconds under
//! 58) and 58.4 on `Sharp` (22 of 45), so `Smooth` is the default.
//!
//! The option applies to OpenGL only; the CPU renderer draws every frame as
//! `Fast` (`soft.rs`). It applies whatever chose the frame's size, `Auto`
//! or a longest-side cap: a cap chosen for speed wants `Fast` beside it.
//! The core reads it at load and again whenever the frontend says an option
//! changed (`EngineCore::run`), so a change shows on the next frame: the
//! scene image is made again at its new size once, not every frame.
//!
//! This file holds the arithmetic, which is pure, and the option.

use engine_core::UVec2;
use libretro::{CoreOptionDefinition, CoreOptionValue, Environment};

/// The core option that chooses the output quality. Frontends keep options
/// by core, so the key needs no game's name in it.
pub(crate) const OUTPUT_QUALITY_OPTION: &str = "rge_output_quality";

/// How many times the frame's pixels, on each side, `Smooth` draws the
/// scene at. Measured on the handheld above as the largest that holds 60
/// frames a second nearly all the time. Between 1 and 2 the present blends
/// two or three image texels per frame pixel unevenly; 4/3 and 5/3 looked
/// worse than 1.5 in captures, 1.5 and 2 clean.
const SMOOTH_FACTOR: f32 = 1.5;

/// How many times the frame's pixels, on each side, `Sharp` draws the scene
/// at: every frame pixel blends an even two by two image texels.
const SHARP_FACTOR: f32 = 2.0;

/// What the person running the core asked frames smaller than the game to
/// look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputQuality {
    /// The scene drawn at the frame's size: fastest, and art sampled once
    /// per frame pixel.
    Fast,
    /// The scene drawn at `SMOOTH_FACTOR` times the frame.
    Smooth,
    /// The scene drawn at `SHARP_FACTOR` times the frame.
    Sharp,
}

impl OutputQuality {
    /// The option's value. A frontend without core options, or one holding
    /// a value from another version of the core, gets `Smooth`.
    pub(crate) fn read(environment: &mut Environment<'_>) -> Self {
        Self::parse(environment.get_variable(OUTPUT_QUALITY_OPTION).as_deref())
    }

    fn parse(value: Option<&str>) -> Self {
        match value {
            Some("fast") => Self::Fast,
            Some("sharp") => Self::Sharp,
            _ => Self::Smooth,
        }
    }

    pub(crate) fn option() -> CoreOptionDefinition {
        CoreOptionDefinition::new(OUTPUT_QUALITY_OPTION, "Output quality", "smooth")
            .with_info(
                "How finely the game is drawn when the frame is smaller than the game's \
                 resolution (see Output size). Fast draws only the frame's pixels: quickest, \
                 and thin lines and letters lose pixels. Smooth draws 1.5 times as many on \
                 each side and scales them down: cleaner, for about 2.25 times the drawing. \
                 Sharp draws twice as many on each side, for about 4 times. Never more than \
                 the game's resolution. OpenGL only; the CPU renderer always draws as Fast. \
                 Applies at once.",
            )
            .with_values([
                CoreOptionValue::new("fast").with_label("Fast"),
                CoreOptionValue::new("smooth").with_label("Smooth"),
                CoreOptionValue::new("sharp").with_label("Sharp"),
            ])
    }

    /// How many times the frame's pixels the scene is drawn at, on each
    /// side; `None` for `Fast`.
    fn factor(self) -> Option<f32> {
        match self {
            Self::Fast => None,
            Self::Smooth => Some(SMOOTH_FACTOR),
            Self::Sharp => Some(SHARP_FACTOR),
        }
    }

    /// The size the scene of a game of `logical` pixels is drawn at for a
    /// frame of `frame` pixels, or `None` when it is drawn at the frame's
    /// size: on `Fast`, and when the frame is not smaller than the game.
    ///
    /// The factor times the frame, rounded to the nearest pixel on each
    /// side, then held between the frame and the logical size on each side:
    /// the scene never has more pixels than the game.
    pub(crate) fn scene_size(self, frame: UVec2, logical: UVec2) -> Option<UVec2> {
        let factor = self.factor()?;
        if frame.x >= logical.x && frame.y >= logical.y {
            return None;
        }
        let scaled = (frame.as_vec2() * factor).round().as_uvec2();
        let scene = scaled.min(logical).max(frame);
        (scene != frame).then_some(scene)
    }

    /// The option's label, as the log says it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::Smooth => "Smooth",
            Self::Sharp => "Sharp",
        }
    }
}

/// How one frame's scene was drawn, kept so the log says it only when it
/// changes (`Session::tick`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SceneDrawing {
    pub(crate) quality: OutputQuality,
    /// The frame handed to the frontend.
    pub(crate) frame: UVec2,
    /// The scene drawn and scaled down to it, if it was drawn larger: not
    /// when the quality asks for none, nor when the driver refused the
    /// image (`GlowRenderer::supersampled_scene`).
    pub(crate) scene: Option<UVec2>,
}

impl SceneDrawing {
    /// What the log says of it.
    pub(crate) fn describe(self) -> String {
        let frame = self.frame;
        match self.scene {
            Some(scene) => format!(
                "the scene is drawn at {}x{} and scaled down to the {}x{} frame (Output quality {})",
                scene.x,
                scene.y,
                frame.x,
                frame.y,
                self.quality.label()
            ),
            None => format!(
                "the scene is drawn at the frame's size, {}x{} (Output quality {})",
                frame.x,
                frame.y,
                self.quality.label()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    const HD: UVec2 = uvec2(1280, 720);

    #[test]
    fn smooth_and_sharp_draw_the_scene_at_their_factor_of_the_frame() {
        let frame = uvec2(480, 270);
        assert_eq!(
            OutputQuality::Smooth.scene_size(frame, HD),
            Some(uvec2(720, 405))
        );
        assert_eq!(
            OutputQuality::Sharp.scene_size(frame, HD),
            Some(uvec2(960, 540))
        );
    }

    #[test]
    fn each_side_is_rounded_to_the_nearest_pixel() {
        // 135 * 1.5 = 202.5 rounds up; 288 * 1.5 = 432 exactly.
        assert_eq!(
            OutputQuality::Smooth.scene_size(uvec2(240, 135), HD),
            Some(uvec2(360, 203))
        );
        assert_eq!(
            OutputQuality::Smooth.scene_size(uvec2(512, 288), HD),
            Some(uvec2(768, 432))
        );
    }

    #[test]
    fn the_scene_is_never_larger_than_the_game() {
        // 800x450 at 1.5 would be 1200x675; at 2, 1600x900, past the game.
        assert_eq!(
            OutputQuality::Sharp.scene_size(uvec2(800, 450), HD),
            Some(HD)
        );
        assert_eq!(
            OutputQuality::Smooth.scene_size(uvec2(1024, 576), HD),
            Some(HD)
        );
        // A 640x360 game on a 480x270 frame: both draw the game's size.
        let small_game = uvec2(640, 360);
        for quality in [OutputQuality::Smooth, OutputQuality::Sharp] {
            assert_eq!(
                quality.scene_size(uvec2(480, 270), small_game),
                Some(small_game)
            );
        }
    }

    #[test]
    fn a_side_already_at_the_game_size_stays_there() {
        // A frame rounded a pixel short on one side only.
        let logical = uvec2(1000, 700);
        assert_eq!(
            OutputQuality::Smooth.scene_size(uvec2(1000, 699), logical),
            Some(logical)
        );
    }

    #[test]
    fn fast_and_a_frame_as_large_as_the_game_draw_at_the_frame_size() {
        for frame in [uvec2(480, 270), uvec2(320, 180), HD] {
            assert_eq!(OutputQuality::Fast.scene_size(frame, HD), None);
        }
        for quality in [OutputQuality::Smooth, OutputQuality::Sharp] {
            assert_eq!(quality.scene_size(HD, HD), None);
        }
    }

    #[test]
    fn option_values_read_as_their_choice_and_smooth_is_the_default() {
        assert_eq!(OutputQuality::parse(None), OutputQuality::Smooth);
        assert_eq!(OutputQuality::parse(Some("fast")), OutputQuality::Fast);
        assert_eq!(OutputQuality::parse(Some("smooth")), OutputQuality::Smooth);
        assert_eq!(OutputQuality::parse(Some("sharp")), OutputQuality::Sharp);
        // Not one of the values offered: another version's, or typed by hand.
        assert_eq!(OutputQuality::parse(Some("ultra")), OutputQuality::Smooth);
        let option = OutputQuality::option();
        assert_eq!(option.default_value, "smooth");
        assert_eq!(option.values.len(), 3);
        for value in &option.values {
            assert_eq!(
                OutputQuality::parse(Some(&value.value)).label(),
                value.label.as_deref().unwrap(),
                "{} reads as another choice",
                value.value
            );
        }
    }

    #[test]
    fn the_log_says_what_was_drawn() {
        let drawing = SceneDrawing {
            quality: OutputQuality::Smooth,
            frame: uvec2(480, 270),
            scene: Some(uvec2(720, 405)),
        };
        assert_eq!(
            drawing.describe(),
            "the scene is drawn at 720x405 and scaled down to the 480x270 frame \
             (Output quality Smooth)"
        );
    }
}
