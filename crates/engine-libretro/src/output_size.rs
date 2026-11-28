//! The size of the frame the core hands the frontend, and the core option
//! that chooses it (ADR 0100).
//!
//! A libretro frontend scales whatever frame it is handed to the screen, so
//! the core is free to hand it fewer pixels than the game's logical size.
//! On a screen smaller than the game, every pixel past what the screen shows
//! is drawn, copied and scaled down for nothing: on a slow GPU that decides
//! the frame rate. The option "Output size" (`OutputSizeChoice`) chooses
//! between the logical size, a cap on the longest side, and `Auto`, which
//! draws no more pixels than the screen shows, as `RenderResolution::
//! LogicalCapped` does on the native hosts (ADR 0049).
//!
//! This file holds the arithmetic, which is pure: `fit_within` and
//! `fit_to_screen`. What is announced to the frontend and when is
//! `output_plan.rs`; learning the screen's size is `screen_probe.rs`.
//!
//! The game keeps its logical coordinate space whatever the output size:
//! only how many pixels draw it changes. Pointer input maps through the
//! logical size (`input.rs`), and the renderer scales TrueType text and
//! scissors to the output like on any other host.

use engine_core::{uvec2, UVec2};
use libretro::{CoreOptionDefinition, CoreOptionValue, Environment};

/// The core option that chooses the output size. Frontends keep options by
/// core, so the key needs no game's name in it.
pub(crate) const OUTPUT_SIZE_OPTION: &str = "rge_output_size";

/// The longest sides a person can cap the output at. 1280 and 1024 for
/// televisions and large handhelds, 640 to 384 for the small panels of
/// Linux handhelds (480x272, 640x480, 320x240 among them).
const LONGEST_SIDE_CAPS: [u32; 6] = [1280, 1024, 768, 640, 512, 384];

/// A screen smaller than this on either side is not the screen the frontend
/// shows the game on: a 1x1 pbuffer some frontends make current, or a
/// surface not sized yet. No handheld panel is that small; 320x240 is the
/// smallest in use.
pub(crate) const MIN_SCREEN_SIDE: u32 = 128;

/// What the person running the core asked the frame to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputSizeChoice {
    /// The screen's size, where the core can learn it, and never more than
    /// the logical size; the logical size where it cannot.
    Auto,
    /// The game's logical size, whatever the screen.
    Full,
    /// The logical size fitted within this many pixels on its longest side.
    LongestSide(u32),
}

impl OutputSizeChoice {
    /// The option's value. A frontend without core options, or one holding
    /// a value from another version of the core, gets `Auto`.
    pub(crate) fn read(environment: &mut Environment<'_>) -> Self {
        Self::parse(environment.get_variable(OUTPUT_SIZE_OPTION).as_deref())
    }

    fn parse(value: Option<&str>) -> Self {
        match value {
            Some("full") => Self::Full,
            Some(value) => value
                .parse()
                .ok()
                .filter(|side| LONGEST_SIDE_CAPS.contains(side))
                .map_or(Self::Auto, Self::LongestSide),
            None => Self::Auto,
        }
    }

    pub(crate) fn option() -> CoreOptionDefinition {
        let caps = LONGEST_SIDE_CAPS.map(|side| {
            CoreOptionValue::new(side.to_string()).with_label(format!("{side} (longest side)"))
        });
        CoreOptionDefinition::new(OUTPUT_SIZE_OPTION, "Output size", "auto")
            .with_info(
                "How many pixels the core draws each frame; the frontend scales them to the \
                 screen. Auto draws no more than the screen shows, where the core can learn \
                 the screen's size (OpenGL video drivers drawing through EGL, on Android and \
                 Linux), and the game's resolution elsewhere. Game resolution always draws every pixel of \
                 it. A number caps the longest side, keeping the game's shape: fewer pixels \
                 are faster on a slow GPU or CPU, and softer. Applies when content is next \
                 loaded.",
            )
            .with_values(
                [
                    CoreOptionValue::new("auto").with_label("Auto"),
                    CoreOptionValue::new("full").with_label("Game resolution"),
                ]
                .into_iter()
                .chain(caps),
            )
    }
}

/// `logical` scaled down, keeping its shape, until it fits within `bound`;
/// `logical` itself when it already fits. Each side is rounded to the
/// nearest pixel and is at least 1.
pub(crate) fn fit_within(logical: UVec2, bound: UVec2) -> UVec2 {
    if logical.x <= bound.x && logical.y <= bound.y {
        return logical;
    }
    let bound = bound.max(UVec2::ONE);
    // Compared in 64 bits: which side limits is exact, with no float error
    // at a tie.
    let width_limited = bound.x as u64 * logical.y as u64 <= bound.y as u64 * logical.x as u64;
    if width_limited {
        uvec2(
            bound.x,
            scaled_side(logical.y, bound.x, logical.x).min(bound.y),
        )
    } else {
        uvec2(
            scaled_side(logical.x, bound.y, logical.y).min(bound.x),
            bound.y,
        )
    }
}

/// `side * numerator / denominator`, rounded to the nearest whole pixel, at
/// least 1.
fn scaled_side(side: u32, numerator: u32, denominator: u32) -> u32 {
    let scaled =
        (side as u64 * numerator as u64 * 2 + denominator as u64) / (denominator as u64 * 2);
    (scaled as u32).max(1)
}

/// The output for a screen of `screen` pixels: the logical size fitted
/// within the screen held either way round, whichever is larger.
///
/// Either way round, because the frontend may rotate what it shows (a phone
/// turned, a portrait panel driven sideways, RetroArch's own rotation), and
/// the core cannot tell which way it will. So a 480x272 and a 272x480 screen
/// both give 480x270 for a 1280x720 game, and a 720x1280 phone held upright
/// gives the full 1280x720: what it shows when turned. A screen at least as
/// large as the game, either way round, gives the logical size.
pub(crate) fn fit_to_screen(logical: UVec2, screen: UVec2) -> UVec2 {
    let upright = fit_within(logical, screen);
    let turned = fit_within(logical, uvec2(screen.y, screen.x));
    let area = |size: UVec2| size.x as u64 * size.y as u64;
    if area(turned) > area(upright) {
        turned
    } else {
        upright
    }
}

/// The logical size fitted within `side` pixels on its longest side.
pub(crate) fn fit_to_longest_side(logical: UVec2, side: u32) -> UVec2 {
    fit_within(logical, UVec2::splat(side))
}

/// `size` when it can be the screen the frontend shows the game on, `None`
/// when it is too small to be (`MIN_SCREEN_SIDE`).
pub(crate) fn plausible_screen(size: UVec2) -> Option<UVec2> {
    (size.x >= MIN_SCREEN_SIDE && size.y >= MIN_SCREEN_SIDE).then_some(size)
}

/// The shape the frontend shows the frame at: the logical size's, so a
/// frame rounded by a pixel is still shown at the game's shape.
pub(crate) fn aspect_ratio(logical: UVec2) -> f32 {
    logical.x as f32 / logical.y.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: UVec2 = uvec2(1280, 720);

    #[test]
    fn a_small_landscape_or_portrait_screen_gives_the_same_output() {
        assert_eq!(fit_to_screen(HD, uvec2(480, 272)), uvec2(480, 270));
        assert_eq!(fit_to_screen(HD, uvec2(272, 480)), uvec2(480, 270));
    }

    #[test]
    fn a_screen_as_large_as_the_game_either_way_round_gives_the_logical_size() {
        assert_eq!(fit_to_screen(HD, uvec2(720, 1280)), HD);
        assert_eq!(fit_to_screen(HD, uvec2(1280, 720)), HD);
    }

    #[test]
    fn the_output_is_never_larger_than_the_logical_size() {
        assert_eq!(fit_to_screen(HD, uvec2(1920, 1080)), HD);
        assert_eq!(fit_to_longest_side(uvec2(320, 180), 512), uvec2(320, 180));
    }

    #[test]
    fn a_four_by_three_game_on_a_wide_screen_fits_its_height() {
        // Matching the longest sides alone would give 480x360: more rows than
        // the screen has.
        assert_eq!(
            fit_to_screen(uvec2(640, 480), uvec2(480, 272)),
            uvec2(363, 272)
        );
    }

    #[test]
    fn a_screen_too_small_to_be_one_is_unknown() {
        assert_eq!(plausible_screen(uvec2(1, 1)), None);
        assert_eq!(plausible_screen(uvec2(0, 0)), None);
        assert_eq!(plausible_screen(uvec2(480, 0)), None);
        assert_eq!(plausible_screen(uvec2(127, 480)), None);
        assert_eq!(plausible_screen(uvec2(128, 128)), Some(uvec2(128, 128)));
        assert_eq!(plausible_screen(uvec2(480, 272)), Some(uvec2(480, 272)));
    }

    #[test]
    fn caps_fit_the_longest_side_rounding_the_other() {
        assert_eq!(fit_to_longest_side(HD, 512), uvec2(512, 288));
        // 700 * 512 / 1000 = 358.4.
        assert_eq!(fit_to_longest_side(uvec2(1000, 700), 512), uvec2(512, 358));
        assert_eq!(fit_to_longest_side(uvec2(720, 1280), 384), uvec2(216, 384));
        // 3 * 3 / 4 = 2.25 rounds down, and 3 * 3 / 6 = 1.5 rounds up.
        assert_eq!(fit_within(uvec2(4, 3), uvec2(3, 3)), uvec2(3, 2));
        assert_eq!(fit_within(uvec2(6, 3), uvec2(3, 3)), uvec2(3, 2));
        // Limited by the height.
        assert_eq!(fit_within(uvec2(3, 6), uvec2(3, 3)), uvec2(2, 3));
    }

    #[test]
    fn no_side_is_ever_zero() {
        assert_eq!(fit_within(uvec2(2048, 1), uvec2(16, 16)), uvec2(16, 1));
        assert_eq!(fit_within(uvec2(1, 2048), uvec2(16, 16)), uvec2(1, 16));
        assert_eq!(fit_within(HD, UVec2::ZERO), uvec2(1, 1));
    }

    #[test]
    fn the_aspect_ratio_is_the_logical_one() {
        let output = fit_to_longest_side(uvec2(1000, 700), 512);
        assert_eq!(aspect_ratio(uvec2(1000, 700)), 1000.0 / 700.0);
        assert_ne!(aspect_ratio(uvec2(1000, 700)), aspect_ratio(output));
    }

    #[test]
    fn option_values_read_as_their_choice() {
        assert_eq!(OutputSizeChoice::parse(None), OutputSizeChoice::Auto);
        assert_eq!(
            OutputSizeChoice::parse(Some("auto")),
            OutputSizeChoice::Auto
        );
        assert_eq!(
            OutputSizeChoice::parse(Some("full")),
            OutputSizeChoice::Full
        );
        assert_eq!(
            OutputSizeChoice::parse(Some("512")),
            OutputSizeChoice::LongestSide(512)
        );
        // Not one of the values offered: another version's, or typed by hand.
        assert_eq!(OutputSizeChoice::parse(Some("500")), OutputSizeChoice::Auto);
        assert_eq!(OutputSizeChoice::parse(Some("big")), OutputSizeChoice::Auto);
    }

    #[test]
    fn every_value_offered_reads_back_as_itself() {
        let option = OutputSizeChoice::option();
        assert_eq!(option.values.len(), 2 + LONGEST_SIDE_CAPS.len());
        for value in &option.values {
            let choice = OutputSizeChoice::parse(Some(&value.value));
            assert!(
                value.value == "auto" || choice != OutputSizeChoice::Auto,
                "{} reads as Auto",
                value.value
            );
        }
    }
}
