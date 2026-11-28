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
//!   `PROVISIONAL_LONGEST_SIDE`, with a maximum of that square cut to the
//!   logical size on each side (`provisional_max`), since the screen is not
//!   known yet and these are the devices with small screens and slow GPUs.
//!   Elsewhere `Auto` starts at the logical size.
//! - Each frame (`OutputPlan::frame`). The output is recomputed from the
//!   logical size and the screen. One that fits within the accepted maximum
//!   is announced with `SET_GEOMETRY`, before the frame is submitted, when
//!   it differs from the last one announced. One that does not is asked for
//!   with `SET_SYSTEM_AV_INFO`, its maximum the larger of the two on each
//!   side, queued once the frame was submitted and sent when `retro_run`
//!   returns (`Runtime::request_system_av_info`). The frame that asks is
//!   drawn fitted within the maximum the frontend holds, as the frontend
//!   still holds it while that frame is shown. The maximum never shrinks,
//!   and a soft reset or a context reset keeps it.
//! - Refusals. A frontend that refuses a larger frame does not apply
//!   `SET_SYSTEM_AV_INFO`, and one that refuses `SET_GEOMETRY` does not take
//!   that either: each is said once in the log and not asked again for this
//!   content, and frames go on within the maximum the frontend holds. Each
//!   frame's size travels with the frame (`video_refresh`), so the frontend
//!   still shows what was drawn. State changes only once the frontend took
//!   the call (`geometry_told`, `request_queued`, `answered`).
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

/// What became of the request out, when the frontend answered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Answer {
    /// The frontend took the request: frames may be this large from now on.
    Accepted(Announcement),
    /// The frontend refused it, the first refusal for this content.
    Refused(Announcement),
    /// No request was out: nothing changes, and nothing is said.
    NoRequest,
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
    /// A request queued for the frontend, until it answers.
    requested: Option<Announcement>,
    /// The frontend refused a larger frame: none is asked for again.
    growth_refused: bool,
    /// The frontend refused `SET_GEOMETRY`: it is not sent again.
    geometry_refused: bool,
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
            growth_refused: false,
            geometry_refused: false,
        };
        let base = plan.target(logical, Screen::NotSampled);
        plan.accepted = if plan.starts_small {
            Announcement {
                base,
                max: provisional_max(logical),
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

    /// Plan a frame of a game now `logical` pixels, on `screen`. Nothing is
    /// taken as told until the caller says the frontend took it.
    pub(crate) fn frame(&mut self, logical: UVec2, screen: Screen) -> FramePlan {
        // Every request sent is answered before the `retro_run` that made
        // it returns; one still out was never sent (its run panicked).
        self.requested = None;
        let target = self.target(logical, screen);
        let max = self.accepted.max;
        let fits = target.x <= max.x && target.y <= max.y;
        let drawn = if fits {
            target
        } else {
            fit_within(target, max)
        };
        let request = (!fits && !self.growth_refused).then_some(Announcement {
            base: target,
            max: max.max(target),
            logical,
        });
        let now = Announcement {
            base: drawn,
            max,
            logical,
        };
        let changed = self.announce_again || now != self.accepted;
        FramePlan {
            drawn,
            set_geometry: (changed && !self.geometry_refused).then_some(now),
            request,
        }
    }

    /// The frontend took `SET_GEOMETRY` with `announcement`.
    pub(crate) fn geometry_told(&mut self, announcement: Announcement) {
        self.accepted = announcement;
        self.announce_again = false;
    }

    /// The frontend refused `SET_GEOMETRY`: it is not sent again for this
    /// content. The frames still carry their size.
    pub(crate) fn geometry_was_refused(&mut self) {
        self.geometry_refused = true;
        self.announce_again = false;
    }

    /// `request` is queued for the frontend, to be answered before the
    /// `retro_run` that queued it returns.
    pub(crate) fn request_queued(&mut self, request: Announcement) {
        self.requested = Some(request);
    }

    /// The frontend's answer to the request out.
    pub(crate) fn answered(&mut self, accepted: bool) -> Answer {
        let Some(request) = self.requested.take() else {
            return Answer::NoRequest;
        };
        if accepted {
            self.accepted = request;
            Answer::Accepted(request)
        } else {
            self.growth_refused = true;
            Answer::Refused(request)
        }
    }
}

/// The maximum `Auto` announces before it knows the screen, where it starts
/// small: `PROVISIONAL_LONGEST_SIDE` on each side, cut to the logical size.
///
/// Never more than the logical size on either side, so a 320x180 game
/// announces 320x180. Square up to that, not the provisional frame's own
/// shape (512x288 for 1280x720), because it costs no more: the GL drivers
/// measured size the framebuffer texture from the longest side alone, 512
/// either way; and a game that changes shape within 512, such as one that
/// starts at 1280x720 (512x288) and switches to 640x480 (512x384), or one
/// that turns from landscape to portrait, then needs no new maximum, so no
/// video reinit.
fn provisional_max(logical: UVec2) -> UVec2 {
    UVec2::splat(PROVISIONAL_LONGEST_SIDE).min(logical)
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

    /// The size to draw this frame at, having told the frontend its size
    /// with `SET_GEOMETRY` when that changed. From `retro_run`, with the
    /// frontend's context current, before the frame is drawn. A request for
    /// larger frames is in the plan given back, for `frame_submitted`.
    pub(crate) fn frame(&mut self, rt: &mut Runtime<'_>, logical: UVec2) -> FramePlan {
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
            if rt.set_geometry(announcement.geometry()) {
                self.plan.geometry_told(announcement);
            } else {
                self.plan.geometry_was_refused();
                rt.logger().warn(format!(
                    "retro-game-engine output: the frontend refused SET_GEOMETRY for {}x{}; \
                     frames keep their own size, within {}x{}",
                    announcement.base.x,
                    announcement.base.y,
                    announcement.max.x,
                    announcement.max.y
                ));
            }
        }
        plan
    }

    /// The frame `plan` was for was drawn and handed to the frontend, and the
    /// game goes on: queue its request for larger frames, if it has one.
    pub(crate) fn frame_submitted(&mut self, rt: &mut Runtime<'_>, plan: &FramePlan) {
        if let Some(request) = plan.request {
            rt.request_system_av_info(self.system_av_info_for(request));
            self.plan.request_queued(request);
        }
    }

    /// The frontend's answer to a request `frame_submitted` queued.
    pub(crate) fn answered(&mut self, response: SystemAvInfoResponse, rt: &mut Runtime<'_>) {
        match self.plan.answered(response.accepted) {
            Answer::Accepted(request) => rt.logger().info(format!(
                "retro-game-engine output: frames up to {}x{}, now {}x{}",
                request.max.x, request.max.y, request.base.x, request.base.y
            )),
            Answer::Refused(request) => rt.logger().warn(format!(
                "retro-game-engine output: the frontend refused frames up to {}x{}; drawing \
                 within {}x{}, and not asking again",
                request.max.x, request.max.y, self.plan.accepted.max.x, self.plan.accepted.max.y
            )),
            Answer::NoRequest => {}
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

    /// A frame against a frontend that takes `SET_GEOMETRY`, whose frame
    /// is submitted: what `Output` does around the plan.
    fn run(plan: &mut OutputPlan, logical: UVec2, screen: Screen) -> FramePlan {
        let frame = plan.frame(logical, screen);
        if let Some(announcement) = frame.set_geometry {
            plan.geometry_told(announcement);
        }
        if let Some(request) = frame.request {
            plan.request_queued(request);
        }
        frame
    }

    #[test]
    fn auto_starting_small_announces_the_provisional_size() {
        let plan = auto(true);
        assert_eq!(plan.announced().base, uvec2(512, 288));
        assert_eq!(plan.announced().max, uvec2(512, 512));
        assert_eq!(plan.announced().geometry().aspect_ratio, 1280.0 / 720.0);
    }

    #[test]
    fn a_game_smaller_than_the_provisional_size_announces_no_more_than_itself() {
        let logical = uvec2(320, 180);
        let plan = OutputPlan::at_load(OutputSizeChoice::Auto, logical, true, true);
        assert_eq!(plan.announced(), Announcement::whole(logical, logical));
        let tall = uvec2(480, 640);
        let plan = OutputPlan::at_load(OutputSizeChoice::Auto, tall, true, true);
        assert_eq!(plan.announced().base, uvec2(384, 512));
        assert_eq!(plan.announced().max, uvec2(480, 512));
    }

    #[test]
    fn a_change_of_shape_within_the_provisional_maximum_needs_no_new_one() {
        let mut plan = OutputPlan::at_load(OutputSizeChoice::Auto, uvec2(640, 480), true, true);
        assert_eq!(plan.announced().max, uvec2(512, 480));
        let frame = run(&mut plan, uvec2(640, 480), Screen::Known(HANDHELD));
        assert_eq!((frame.drawn, frame.request), (uvec2(363, 272), None));
        let frame = run(&mut plan, HD, Screen::Known(HANDHELD));
        assert_eq!((frame.drawn, frame.request), (uvec2(480, 270), None));
    }

    #[test]
    fn a_small_screen_within_the_provisional_maximum_needs_only_a_geometry_change() {
        let mut plan = auto(true);
        let frame = run(&mut plan, HD, Screen::Known(HANDHELD));
        assert_eq!(frame.drawn, uvec2(480, 270));
        assert_eq!(
            frame.set_geometry,
            geometry(uvec2(480, 270), uvec2(512, 512))
        );
        assert_eq!(frame.request, None);
        // And nothing more while nothing changes.
        let frame = run(&mut plan, HD, Screen::Known(HANDHELD));
        assert_eq!((frame.set_geometry, frame.request), (None, None));
    }

    #[test]
    fn a_larger_screen_grows_once_and_draws_at_the_new_size_when_accepted() {
        let mut plan = auto(true);
        let frame = run(&mut plan, HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, uvec2(512, 288));
        assert_eq!(frame.set_geometry, None);
        assert_eq!(frame.request, geometry(HD, uvec2(1280, 720)));
        // The frontend may ask while it applies the request.
        assert_eq!(plan.announced().max, HD);
        assert_eq!(
            plan.answered(true),
            Answer::Accepted(geometry(HD, HD).unwrap())
        );
        let frame = run(&mut plan, HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, HD);
        assert_eq!((frame.set_geometry, frame.request), (None, None));
    }

    #[test]
    fn an_unknown_screen_grows_to_the_logical_size_once() {
        let mut plan = auto(true);
        let frame = run(&mut plan, HD, Screen::Unknown);
        assert_eq!(frame.request, geometry(HD, HD));
        plan.answered(true);
        assert_eq!(run(&mut plan, HD, Screen::Unknown).drawn, HD);
    }

    #[test]
    fn a_request_not_queued_is_not_out() {
        // The frame that planned it failed or quit before it was submitted.
        let mut plan = auto(true);
        assert!(plan.frame(HD, Screen::Known(PHONE)).request.is_some());
        assert_eq!(plan.announced().max, uvec2(512, 512));
        assert_eq!(plan.answered(true), Answer::NoRequest);
        assert_eq!(plan.announced().max, uvec2(512, 512));
    }

    #[test]
    fn a_geometry_change_the_frontend_did_not_take_is_not_taken_as_told() {
        let mut plan = auto(true);
        let frame = plan.frame(HD, Screen::Known(HANDHELD));
        assert!(frame.set_geometry.is_some());
        // Not told (the call never went out): the next frame says it again.
        assert_eq!(
            plan.frame(HD, Screen::Known(HANDHELD)).set_geometry,
            frame.set_geometry
        );
    }

    #[test]
    fn a_refused_geometry_change_is_not_sent_again_and_frames_keep_their_size() {
        let mut plan = auto(false);
        let frame = plan.frame(HD, Screen::Known(HANDHELD));
        assert!(frame.set_geometry.is_some());
        plan.geometry_was_refused();
        for _ in 0..3 {
            let frame = run(&mut plan, HD, Screen::Known(HANDHELD));
            assert_eq!(frame.drawn, uvec2(480, 270));
            assert_eq!((frame.set_geometry, frame.request), (None, None));
        }
        // Not after a soft reset either.
        plan.announce_again();
        assert_eq!(
            run(&mut plan, HD, Screen::Known(HANDHELD)).set_geometry,
            None
        );
        // A larger frame is still asked for: that is another call.
        assert!(run(&mut plan, uvec2(1600, 900), Screen::Unknown)
            .request
            .is_some());
    }

    #[test]
    fn a_refused_growth_keeps_drawing_within_the_old_maximum_and_is_not_asked_again() {
        let mut plan = auto(true);
        assert!(run(&mut plan, HD, Screen::Known(PHONE)).request.is_some());
        assert_eq!(
            plan.answered(false),
            Answer::Refused(geometry(HD, HD).unwrap())
        );
        assert_eq!(plan.announced().max, uvec2(512, 512));
        for _ in 0..3 {
            let frame = run(&mut plan, HD, Screen::Known(PHONE));
            assert_eq!(frame.drawn, uvec2(512, 288));
            assert_eq!((frame.set_geometry, frame.request), (None, None));
        }
    }

    #[test]
    fn after_a_refusal_no_size_is_asked_for_again() {
        let mut plan = OutputPlan::at_load(OutputSizeChoice::Full, uvec2(320, 180), true, false);
        assert!(run(&mut plan, uvec2(400, 200), Screen::Unknown)
            .request
            .is_some());
        assert!(matches!(plan.answered(false), Answer::Refused(_)));
        for logical in [uvec2(640, 360), uvec2(400, 200), uvec2(1280, 720)] {
            let frame = run(&mut plan, logical, Screen::Unknown);
            assert_eq!(frame.request, None, "asked again for {logical}");
            assert!(frame.drawn.x <= 320 && frame.drawn.y <= 180);
        }
    }

    #[test]
    fn auto_elsewhere_starts_full_and_shrinks_with_a_geometry_change() {
        let mut plan = auto(false);
        assert_eq!(plan.announced(), Announcement::whole(HD, HD));
        let frame = run(&mut plan, HD, Screen::Known(HANDHELD));
        assert_eq!(frame.drawn, uvec2(480, 270));
        assert_eq!(frame.set_geometry, geometry(uvec2(480, 270), HD));
        assert_eq!(frame.request, None);
    }

    #[test]
    fn the_maximum_never_shrinks() {
        let mut plan = auto(false);
        run(&mut plan, HD, Screen::Known(HANDHELD));
        let frame = run(&mut plan, HD, Screen::Known(PHONE));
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
            let frame = run(&mut plan, HD, Screen::Unknown);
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
        let smaller = run(&mut plan, uvec2(160, 90), Screen::Unknown);
        assert_eq!(smaller.drawn, uvec2(160, 90));
        assert!(smaller.set_geometry.is_some() && smaller.request.is_none());
        let larger = run(&mut plan, uvec2(400, 200), Screen::Unknown);
        // Drawn within the maximum the frontend holds until it answers.
        assert_eq!(larger.drawn, uvec2(320, 160));
        assert_eq!(
            larger.request.map(|request| request.max),
            Some(uvec2(400, 200))
        );
        plan.answered(true);
        let grown = run(&mut plan, uvec2(400, 200), Screen::Unknown);
        assert_eq!(grown.drawn, uvec2(400, 200));
        assert_eq!((grown.set_geometry, grown.request), (None, None));
    }

    #[test]
    fn a_soft_reset_announces_the_size_again_within_the_maximum_accepted() {
        let mut plan = OutputPlan::at_load(OutputSizeChoice::Full, uvec2(320, 180), true, false);
        run(&mut plan, uvec2(400, 200), Screen::Unknown);
        plan.answered(true);
        run(&mut plan, uvec2(400, 200), Screen::Unknown);
        plan.announce_again();
        let frame = run(&mut plan, uvec2(320, 180), Screen::Unknown);
        assert_eq!(frame.drawn, uvec2(320, 180));
        assert_eq!(
            frame
                .set_geometry
                .map(|geometry| (geometry.base, geometry.max)),
            Some((uvec2(320, 180), uvec2(400, 200)))
        );
        // Even when nothing changed.
        plan.announce_again();
        assert!(run(&mut plan, uvec2(320, 180), Screen::Unknown)
            .set_geometry
            .is_some());
    }

    #[test]
    fn a_request_dropped_unanswered_is_forgotten_and_asked_again() {
        let mut plan = auto(true);
        assert!(run(&mut plan, HD, Screen::Known(PHONE)).request.is_some());
        // No answer: the run that asked panicked, and its request was dropped.
        let frame = run(&mut plan, HD, Screen::Known(PHONE));
        assert_eq!(frame.drawn, uvec2(512, 288));
        assert_eq!(frame.request, geometry(HD, HD));
        assert!(matches!(plan.answered(true), Answer::Accepted(_)));
        assert_eq!(run(&mut plan, HD, Screen::Known(PHONE)).drawn, HD);
    }

    #[test]
    fn an_answer_with_no_request_out_changes_nothing() {
        let mut plan = auto(true);
        let before = plan.announced();
        assert_eq!(plan.answered(true), Answer::NoRequest);
        assert_eq!(plan.answered(false), Answer::NoRequest);
        assert_eq!(plan.announced(), before);
        // Not even a refusal is remembered.
        assert!(run(&mut plan, HD, Screen::Known(PHONE)).request.is_some());
    }
}
