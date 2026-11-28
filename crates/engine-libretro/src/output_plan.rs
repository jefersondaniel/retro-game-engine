//! What the core tells the frontend about its frames, and what size each
//! frame is drawn at (ADR 0100).
//!
//! A frontend sizes its framebuffer from the largest frame the core
//! announces (`max_width`, `max_height`), before the core has a context to
//! learn anything with. Old RetroArch GL drivers allocate that framebuffer's
//! texture from the maximum rounded up to a power of two, one vendor build
//! at twice that: a 2048 maximum cost a 4096x4096 texture and held a
//! 1280x720 game at 15 frames a second on a Mali-400 handheld. So the
//! maximum announced is the largest frame the core means to draw, and grows
//! only when a frame must be larger:
//!
//! - Load (`OutputPlan::at_load`). `Full`, and `Auto` on the CPU renderer,
//!   announce the logical size as both base and maximum; a longest-side cap
//!   announces the capped size. `Auto` with OpenGL on 32-bit and 64-bit ARM
//!   Linux and Android starts small: the logical size within
//!   `PROVISIONAL_LONGEST_SIDE`, with that square as the maximum, since the
//!   screen is not known yet and these are the devices with small screens
//!   and slow GPUs. Elsewhere `Auto` starts at the logical size.
//! - Each frame (`OutputPlan::frame`). The output is recomputed from the
//!   logical size and the screen. One that fits within the accepted maximum
//!   is announced with `SET_GEOMETRY` when it differs from the last one
//!   announced. One that does not is asked for once with
//!   `SET_SYSTEM_AV_INFO`, its maximum the larger of the two on each side,
//!   sent when `retro_run` returns (`Runtime::request_system_av_info`). The
//!   frames meanwhile, and all of them if the frontend refuses, are drawn
//!   fitted within the maximum it accepted; a refused maximum is not asked
//!   for again. The maximum never shrinks, and a soft reset or a context
//!   reset keeps it.
//!
//! The frontend may destroy and recreate the core's context while it
//! applies a request (RetroArch 1.7.4 does, before the call returns), later,
//! or not at all; the GPU is rebuilt in `hw_context_reset` whenever that
//! comes, never here. It may ask `retro_get_system_av_info` while it
//! applies the request: `OutputPlan::announced` already reports the request
//! while it is out. The answer arrives in `Output::answered`, before
//! `retro_run` returns, and the next frame is drawn at the new size. A
//! request still out when the next frame starts was dropped unanswered (the
//! run that made it panicked): it is forgotten, and asked for again.
//!
//! `OutputPlan` is pure and tested here with scripted screens and answers;
//! `Output` puts it, the screen probe and the frontend together.

use engine_core::{GameConfig, UVec2};
use libretro::{GameGeometry, Runtime, SystemAvInfo, SystemAvInfoResponse, SystemTiming};

use crate::{
    output_size::{aspect_ratio, fit_to_longest_side, fit_to_screen, fit_within, OutputSizeChoice},
    screen_probe::ScreenProbe,
    screen_watch::{Screen, ScreenWatch},
};

/// The longest side `Auto` starts at, and the side of the maximum it first
/// announces, where it starts small. A 512 maximum gets a 1024x1024
/// framebuffer texture from the RetroArch 1.7.4 GL driver measured, and the
/// 1280x720 game drawn at 480x270 under it ran at 59.8 frames a second on
/// that Mali-400, against 14.6 with the full size under a 2048 maximum.
pub(crate) const PROVISIONAL_LONGEST_SIDE: u32 = 512;

/// Whether `Auto` with OpenGL starts small here: on ARM Linux and Android,
/// where the screen can be learned (`screen_probe.rs`) and small screens
/// with slow GPUs are the rule. Starting at the full size and shrinking
/// would have the frontend allocate the large framebuffer first, which a
/// 245 MB handheld can ill afford.
pub(crate) const STARTS_SMALL: bool = cfg!(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    any(target_os = "linux", target_os = "android")
));

/// A frame size as the frontend is told it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Announcement {
    /// The size of the frames submitted.
    pub base: UVec2,
    /// The largest frame the frontend allocates for.
    pub max: UVec2,
    /// The game's logical size, whose shape the frontend shows the frame at.
    pub logical: UVec2,
}

impl Announcement {
    fn whole(size: UVec2, logical: UVec2) -> Self {
        Self {
            base: size,
            max: size,
            logical,
        }
    }

    pub(crate) fn geometry(self) -> GameGeometry {
        GameGeometry {
            base_width: self.base.x,
            base_height: self.base.y,
            max_width: self.max.x,
            max_height: self.max.y,
            aspect_ratio: aspect_ratio(self.logical),
        }
    }
}

/// What one frame does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FramePlan {
    /// The size the frame is drawn at and submitted with.
    pub drawn: UVec2,
    /// Sent with `SET_GEOMETRY` before the frame is submitted.
    pub set_geometry: Option<Announcement>,
    /// Asked for with `SET_SYSTEM_AV_INFO` once the frame is submitted.
    pub request: Option<Announcement>,
}

pub(crate) struct OutputPlan {
    choice: OutputSizeChoice,
    /// `Auto` with OpenGL: the screen decides.
    tracks_screen: bool,
    starts_small: bool,
    /// What the frontend holds: the last base it was told, and the largest
    /// maximum it accepted.
    accepted: Announcement,
    /// The next frame announces its size even when it has not changed: the
    /// game was started again (soft reset), and is told its size as at load.
    announce_again: bool,
    /// A request out with the frontend.
    requested: Option<Announcement>,
    /// The maximum of the last request the frontend refused.
    refused_max: Option<UVec2>,
}

impl OutputPlan {
    /// Before any content is loaded: the logical size.
    pub(crate) fn before_load(logical: UVec2) -> Self {
        Self::at_load(OutputSizeChoice::Full, logical, false, false)
    }

    /// What a load announces: `choice` for a game of `logical` pixels,
    /// drawn with OpenGL or not, starting small or not (`STARTS_SMALL`).
    pub(crate) fn at_load(
        choice: OutputSizeChoice,
        logical: UVec2,
        draws_with_opengl: bool,
        starts_small: bool,
    ) -> Self {
        let tracks_screen = choice == OutputSizeChoice::Auto && draws_with_opengl;
        let mut plan = Self {
            choice,
            tracks_screen,
            starts_small: tracks_screen && starts_small,
            accepted: Announcement::whole(logical, logical),
            announce_again: false,
            requested: None,
            refused_max: None,
        };
        let base = plan.target(logical, Screen::NotSampled);
        plan.accepted = if plan.starts_small {
            Announcement {
                base,
                max: UVec2::splat(PROVISIONAL_LONGEST_SIDE),
                logical,
            }
        } else {
            Announcement::whole(base, logical)
        };
        plan
    }

    /// Whether the screen decides the output, so it must be sampled.
    pub(crate) fn tracks_screen(&self) -> bool {
        self.tracks_screen
    }

    /// What `retro_get_system_av_info` reports: a request while it is out,
    /// since the frontend may ask while it applies it, else what the
    /// frontend holds.
    pub(crate) fn announced(&self) -> Announcement {
        self.requested.unwrap_or(self.accepted)
    }

    pub(crate) fn announce_again(&mut self) {
        self.announce_again = true;
    }

    /// The size the game would be drawn at, were the frontend to allow any.
    fn target(&self, logical: UVec2, screen: Screen) -> UVec2 {
        match (self.choice, screen) {
            (OutputSizeChoice::Full, _) => logical,
            (OutputSizeChoice::LongestSide(side), _) => fit_to_longest_side(logical, side),
            (OutputSizeChoice::Auto, _) if !self.tracks_screen => logical,
            (OutputSizeChoice::Auto, Screen::NotSampled) if self.starts_small => {
                fit_to_longest_side(logical, PROVISIONAL_LONGEST_SIDE)
            }
            (OutputSizeChoice::Auto, Screen::NotSampled | Screen::Unknown) => logical,
            (OutputSizeChoice::Auto, Screen::Known(screen)) => fit_to_screen(logical, screen),
        }
    }

    /// Plan a frame of a game now `logical` pixels, on `screen`.
    pub(crate) fn frame(&mut self, logical: UVec2, screen: Screen) -> FramePlan {
        // Every request sent is answered before the `retro_run` that made
        // it returns; one still out was never sent.
        self.requested = None;
        let target = self.target(logical, screen);
        let max = self.accepted.max;
        let mut request = None;
        let drawn = if target.x <= max.x && target.y <= max.y {
            target
        } else {
            let wanted = Announcement {
                base: target,
                max: max.max(target),
                logical,
            };
            if self.refused_max != Some(wanted.max) {
                self.requested = Some(wanted);
                request = Some(wanted);
            }
            fit_within(target, max)
        };
        let now = Announcement {
            base: drawn,
            max,
            logical,
        };
        let set_geometry = (self.announce_again || now != self.accepted).then_some(now);
        self.accepted = now;
        self.announce_again = false;
        FramePlan {
            drawn,
            set_geometry,
            request,
        }
    }

    /// The frontend's answer to the request out. `Some` with the refused
    /// request when it was refused.
    pub(crate) fn answered(&mut self, accepted: bool) -> Option<Announcement> {
        let request = self.requested.take()?;
        if accepted {
            self.accepted = request;
            None
        } else {
            self.refused_max = Some(request.max);
            Some(request)
        }
    }
}

/// The output of a loaded core: its plan, and the screen it watches.
pub(crate) struct Output {
    plan: OutputPlan,
    watch: ScreenWatch,
    probe: ScreenProbe,
    timing: SystemTiming,
}

impl Output {
    pub(crate) fn before_load(config: &GameConfig) -> Self {
        Self::new(config, OutputPlan::before_load(config.internal_resolution))
    }

    pub(crate) fn at_load(
        config: &GameConfig,
        choice: OutputSizeChoice,
        draws_with_opengl: bool,
    ) -> Self {
        let logical = config.internal_resolution;
        let plan = OutputPlan::at_load(choice, logical, draws_with_opengl, STARTS_SMALL);
        Self::new(config, plan)
    }

    fn new(config: &GameConfig, plan: OutputPlan) -> Self {
        Self {
            plan,
            watch: ScreenWatch::new(),
            probe: ScreenProbe::new(),
            timing: SystemTiming {
                fps: crate::audio::FPS as f64,
                sample_rate: config.audio.sample_rate as f64,
            },
        }
    }

    fn system_av_info_for(&self, announcement: Announcement) -> SystemAvInfo {
        SystemAvInfo {
            geometry: announcement.geometry(),
            timing: self.timing,
        }
    }

    /// For `retro_get_system_av_info`.
    pub(crate) fn system_av_info(&self) -> SystemAvInfo {
        self.system_av_info_for(self.plan.announced())
    }

    /// The frontend made a new context: look at the screen again.
    pub(crate) fn context_was_reset(&mut self) {
        self.watch.sample_next_frame();
    }

    /// The game starts again: tell the frontend its size at the next frame.
    pub(crate) fn announce_again(&mut self) {
        self.plan.announce_again();
    }

    /// The size to draw this frame at, having told the frontend what it
    /// needs to know. From `retro_run`, with the frontend's context current.
    pub(crate) fn frame(&mut self, rt: &mut Runtime<'_>, logical: UVec2) -> anyhow::Result<UVec2> {
        let screen = if self.plan.tracks_screen() {
            let first = self.watch.screen() == Screen::NotSampled;
            let probe = &mut self.probe;
            let screen = self.watch.frame(|| probe.sample());
            if first {
                rt.logger().info(match screen {
                    Screen::Known(size) => format!(
                        "retro-game-engine output size Auto: screen {}x{}",
                        size.x, size.y
                    ),
                    _ => "retro-game-engine output size Auto: the screen's size is unknown, \
                          drawing at the game's resolution"
                        .to_owned(),
                });
            }
            screen
        } else {
            Screen::Unknown
        };
        let plan = self.plan.frame(logical, screen);
        if let Some(announcement) = plan.set_geometry {
            anyhow::ensure!(
                rt.set_geometry(announcement.geometry()),
                "frontend rejected geometry change"
            );
        }
        if let Some(request) = plan.request {
            rt.request_system_av_info(self.system_av_info_for(request));
        }
        Ok(plan.drawn)
    }

    /// The frontend's answer to a request `frame` made.
    pub(crate) fn answered(&mut self, response: SystemAvInfoResponse, rt: &mut Runtime<'_>) {
        let geometry = response.info.geometry;
        match self.plan.answered(response.accepted) {
            None => rt.logger().info(format!(
                "retro-game-engine output: frames up to {}x{}, now {}x{}",
                geometry.max_width, geometry.max_height, geometry.base_width, geometry.base_height
            )),
            Some(refused) => rt.logger().warn(format!(
                "retro-game-engine output: the frontend refused frames up to {}x{}; drawing \
                 within {}x{}",
                refused.max.x, refused.max.y, self.plan.accepted.max.x, self.plan.accepted.max.y
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    const HD: UVec2 = uvec2(1280, 720);
    const HANDHELD: UVec2 = uvec2(480, 272);
    const PHONE: UVec2 = uvec2(2340, 1080);

    fn auto(starts_small: bool) -> OutputPlan {
        OutputPlan::at_load(OutputSizeChoice::Auto, HD, true, starts_small)
    }

    fn geometry(base: UVec2, max: UVec2) -> Option<Announcement> {
        Some(Announcement {
            base,
            max,
            logical: HD,
        })
    }

    #[test]
    fn auto_starting_small_announces_the_provisional_size() {
        let plan = auto(true);
        assert_eq!(plan.announced().base, uvec2(512, 288));
        assert_eq!(plan.announced().max, uvec2(512, 512));
        assert_eq!(plan.announced().geometry().aspect_ratio, 1280.0 / 720.0);
    }

    #[test]
    fn a_small_screen_within_the_provisional_maximum_needs_only_a_geometry_change() {
        let mut plan = auto(true);
        let frame = plan.frame(HD, Screen::Known(HANDHELD));
        assert_eq!(frame.drawn, uvec2(480, 270));
        assert_eq!(
            frame.set_geometry,
            geometry(uvec2(480, 270), uvec2(512, 512))
        );
        assert_eq!(frame.request, None);
        // And nothing more while nothing changes.
        let frame = plan.frame(HD, Screen::Known(HANDHELD));
        assert_eq!((frame.set_geometry, frame.request), (None, None));
    }

    #[test]
    fn a_larger_screen_grows_once_and_draws_at_the_new_size_when_accepted() {
        let mut plan = auto(true);
        let frame = plan.frame(HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, uvec2(512, 288));
        assert_eq!(frame.set_geometry, None);
        assert_eq!(frame.request, geometry(HD, uvec2(1280, 720)));
        // The frontend may ask while it applies the request.
        assert_eq!(plan.announced().max, HD);
        assert_eq!(plan.answered(true), None);
        let frame = plan.frame(HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, HD);
        assert_eq!((frame.set_geometry, frame.request), (None, None));
    }

    #[test]
    fn an_unknown_screen_grows_to_the_logical_size_once() {
        let mut plan = auto(true);
        let frame = plan.frame(HD, Screen::Unknown);
        assert_eq!(frame.request, geometry(HD, HD));
        plan.answered(true);
        assert_eq!(plan.frame(HD, Screen::Unknown).drawn, HD);
    }

    #[test]
    fn a_refused_growth_keeps_drawing_within_the_old_maximum_and_is_not_asked_again() {
        let mut plan = auto(true);
        assert!(plan.frame(HD, Screen::Known(PHONE)).request.is_some());
        let refused = plan.answered(false).expect("refused");
        assert_eq!(refused.max, HD);
        assert_eq!(plan.announced().max, uvec2(512, 512));
        for _ in 0..3 {
            let frame = plan.frame(HD, Screen::Known(PHONE));
            assert_eq!(frame.drawn, uvec2(512, 288));
            assert_eq!((frame.set_geometry, frame.request), (None, None));
        }
    }

    #[test]
    fn auto_elsewhere_starts_full_and_shrinks_with_a_geometry_change() {
        let mut plan = auto(false);
        assert_eq!(plan.announced(), Announcement::whole(HD, HD));
        let frame = plan.frame(HD, Screen::Known(HANDHELD));
        assert_eq!(frame.drawn, uvec2(480, 270));
        assert_eq!(frame.set_geometry, geometry(uvec2(480, 270), HD));
        assert_eq!(frame.request, None);
    }

    #[test]
    fn the_maximum_never_shrinks() {
        let mut plan = auto(false);
        plan.frame(HD, Screen::Known(HANDHELD));
        let frame = plan.frame(HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, HD);
        assert_eq!(frame.set_geometry, geometry(HD, HD));
        assert_eq!(plan.announced().max, HD);
    }

    #[test]
    fn full_and_auto_on_the_cpu_are_the_logical_size_whatever_the_screen() {
        for mut plan in [
            OutputPlan::at_load(OutputSizeChoice::Full, HD, true, true),
            OutputPlan::at_load(OutputSizeChoice::Auto, HD, false, true),
        ] {
            assert!(!plan.tracks_screen());
            assert_eq!(plan.announced(), Announcement::whole(HD, HD));
            let frame = plan.frame(HD, Screen::Unknown);
            assert_eq!(
                (frame.drawn, frame.set_geometry, frame.request),
                (HD, None, None)
            );
        }
    }

    #[test]
    fn a_cap_is_announced_at_load_as_base_and_maximum() {
        let logical = uvec2(1000, 700);
        let plan = OutputPlan::at_load(OutputSizeChoice::LongestSide(512), logical, false, true);
        assert_eq!(
            plan.announced(),
            Announcement::whole(uvec2(512, 358), logical)
        );
        assert_eq!(plan.announced().geometry().aspect_ratio, 1000.0 / 700.0);
    }

    #[test]
    fn a_logical_resize_within_the_maximum_is_a_geometry_change_and_beyond_it_one_request() {
        let mut plan = OutputPlan::at_load(OutputSizeChoice::Full, uvec2(320, 180), true, false);
        let smaller = plan.frame(uvec2(160, 90), Screen::Unknown);
        assert_eq!(smaller.drawn, uvec2(160, 90));
        assert!(smaller.set_geometry.is_some() && smaller.request.is_none());
        let larger = plan.frame(uvec2(400, 200), Screen::Unknown);
        // Drawn within the maximum until the frontend answers.
        assert_eq!(larger.drawn, uvec2(320, 160));
        assert_eq!(
            larger.request.map(|request| request.max),
            Some(uvec2(400, 200))
        );
        plan.answered(true);
        let grown = plan.frame(uvec2(400, 200), Screen::Unknown);
        assert_eq!(grown.drawn, uvec2(400, 200));
        assert_eq!((grown.set_geometry, grown.request), (None, None));
    }

    #[test]
    fn a_soft_reset_announces_the_size_again_within_the_maximum_accepted() {
        let mut plan = OutputPlan::at_load(OutputSizeChoice::Full, uvec2(320, 180), true, false);
        plan.frame(uvec2(400, 200), Screen::Unknown);
        plan.answered(true);
        plan.frame(uvec2(400, 200), Screen::Unknown);
        plan.announce_again();
        let frame = plan.frame(uvec2(320, 180), Screen::Unknown);
        assert_eq!(frame.drawn, uvec2(320, 180));
        assert_eq!(
            frame
                .set_geometry
                .map(|geometry| (geometry.base, geometry.max)),
            Some((uvec2(320, 180), uvec2(400, 200)))
        );
        // Even when nothing changed.
        plan.announce_again();
        assert!(plan
            .frame(uvec2(320, 180), Screen::Unknown)
            .set_geometry
            .is_some());
    }

    #[test]
    fn a_request_dropped_unanswered_is_forgotten_and_asked_again() {
        let mut plan = auto(true);
        assert!(plan.frame(HD, Screen::Known(PHONE)).request.is_some());
        // No answer: the run that asked panicked, and its request was dropped.
        let frame = plan.frame(HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, uvec2(512, 288));
        assert_eq!(frame.request, geometry(HD, HD));
        assert_eq!(plan.answered(true), None);
        assert_eq!(plan.frame(HD, Screen::Known(PHONE)).drawn, HD);
    }

    #[test]
    fn an_answer_with_no_request_out_changes_nothing() {
        let mut plan = auto(true);
        let before = plan.announced();
        assert_eq!(plan.answered(true), None);
        assert_eq!(plan.answered(false), None);
        assert_eq!(plan.announced(), before);
    }
}
