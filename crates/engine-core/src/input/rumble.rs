//! Controller rumble requests: `ctx.rumble`.
//!
//! A game asks a controller slot to rumble with a [`RumbleEffect`] (a strength
//! for the strong, low-frequency motor and the weak, high-frequency one, and a
//! duration) or to stop. Requests are fire-and-forget: they land in a fixed
//! table with one entry per slot, so calling `play` many times in a frame (for
//! example while a game replays ticks) costs a copy each, allocates nothing,
//! and only the last request for each slot reaches the host. After the frame
//! the host takes the table through `host::rumble` and drives the device;
//! the request starts over from that moment, replacing whatever the slot was
//! playing.
//!
//! What each host does, and the unit conversions, live in the host crates and
//! `host::rumble`. A slot whose pad has no motors, or a host with no rumble,
//! ignores requests; `ControllerSnapshot::has_rumble` tells a game which slots
//! can rumble.

use std::time::Duration;

use super::{ControllerSlot, MAX_CONTROLLERS};

/// Longest rumble one request plays. Longer durations are shortened to this;
/// to rumble for longer, play again before it ends. Browsers refuse effects
/// longer than this, so every host uses the same limit.
pub const MAX_RUMBLE_DURATION: Duration = Duration::from_secs(5);

/// How hard each motor of a pad shakes, and for how long.
///
/// Strengths run from `0.0` (off) to `1.0` (full); values outside that range
/// are clamped and NaN reads as `0.0`. Durations above
/// [`MAX_RUMBLE_DURATION`] are shortened to it. An effect with no strength or
/// no duration stops the slot when played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RumbleEffect {
    strong: f32,
    weak: f32,
    duration: Duration,
}

impl RumbleEffect {
    /// Each motor at its own strength: `strong` for the heavy, low-frequency
    /// motor (usually the left grip) and `weak` for the light, high-frequency
    /// one (usually the right grip).
    pub fn dual(strong: f32, weak: f32, duration: Duration) -> Self {
        Self {
            strong: unit_strength(strong),
            weak: unit_strength(weak),
            duration: duration.min(MAX_RUMBLE_DURATION),
        }
    }

    /// Both motors at the same strength.
    pub fn uniform(strength: f32, duration: Duration) -> Self {
        Self::dual(strength, strength, duration)
    }

    /// The strong, low-frequency motor's strength, in `0.0..=1.0`.
    pub fn strong(self) -> f32 {
        self.strong
    }

    /// The weak, high-frequency motor's strength, in `0.0..=1.0`.
    pub fn weak(self) -> f32 {
        self.weak
    }

    /// How long the effect plays, at most [`MAX_RUMBLE_DURATION`].
    pub fn duration(self) -> Duration {
        self.duration
    }

    /// True when playing this effect would leave the motors off.
    pub fn is_silent(self) -> bool {
        self.duration.is_zero() || (self.strong == 0.0 && self.weak == 0.0)
    }
}

fn unit_strength(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// What a slot was last asked to do this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RumbleRequest {
    /// Start this effect now, replacing what the slot plays.
    Play(RumbleEffect),
    /// Turn the slot's motors off.
    Stop,
}

/// Rumble requests for this frame: `ctx.rumble`.
///
/// Requests apply after the frame, in no particular order between slots. The
/// last request for a slot in a frame wins, so a game that replays ticks may
/// ask again freely. Each request that reaches the host starts its effect
/// over, so ask once when the event happens: asking every frame restarts it
/// every frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Rumble {
    pub(crate) requests: [Option<RumbleRequest>; MAX_CONTROLLERS],
}

impl Default for Rumble {
    fn default() -> Self {
        Self {
            requests: [None; MAX_CONTROLLERS],
        }
    }
}

impl Rumble {
    /// Rumble the slot with `effect` from the end of this frame, replacing
    /// what it plays. A silent effect stops it. Slots past
    /// [`MAX_CONTROLLERS`], empty slots, and pads without motors ignore it.
    pub fn play(&mut self, slot: ControllerSlot, effect: RumbleEffect) {
        let request = if effect.is_silent() {
            RumbleRequest::Stop
        } else {
            RumbleRequest::Play(effect)
        };
        self.request(slot, request);
    }

    /// Stop the slot's rumble at the end of this frame.
    pub fn stop(&mut self, slot: ControllerSlot) {
        self.request(slot, RumbleRequest::Stop);
    }

    /// Stop every slot's rumble at the end of this frame, for example when
    /// the game pauses.
    pub fn stop_all(&mut self) {
        self.requests = [Some(RumbleRequest::Stop); MAX_CONTROLLERS];
    }

    /// The request waiting for a slot this frame, if any.
    #[cfg(test)]
    pub(crate) fn pending(&self, slot: ControllerSlot) -> Option<RumbleRequest> {
        self.requests.get(slot.index()).copied().flatten()
    }

    fn request(&mut self, slot: ControllerSlot, request: RumbleRequest) {
        if let Some(entry) = self.requests.get_mut(slot.index()) {
            *entry = Some(request);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_millis(120);

    fn slot(index: usize) -> ControllerSlot {
        ControllerSlot::from_index(index)
    }

    #[test]
    fn strengths_are_clamped_to_the_unit_range() {
        let effect = RumbleEffect::dual(1.5, -0.25, SHORT);
        assert_eq!(effect.strong(), 1.0);
        assert_eq!(effect.weak(), 0.0);
        assert_eq!(RumbleEffect::uniform(f32::NAN, SHORT).strong(), 0.0);
        let uniform = RumbleEffect::uniform(0.4, SHORT);
        assert_eq!((uniform.strong(), uniform.weak()), (0.4, 0.4));
    }

    #[test]
    fn durations_are_capped() {
        let long = RumbleEffect::uniform(1.0, Duration::from_secs(60));
        assert_eq!(long.duration(), MAX_RUMBLE_DURATION);
        assert_eq!(RumbleEffect::uniform(1.0, SHORT).duration(), SHORT);
    }

    #[test]
    fn silent_effects_stop_the_slot() {
        let mut rumble = Rumble::default();
        rumble.play(slot(0), RumbleEffect::uniform(0.0, SHORT));
        rumble.play(slot(1), RumbleEffect::uniform(1.0, Duration::ZERO));
        assert_eq!(rumble.pending(slot(0)), Some(RumbleRequest::Stop));
        assert_eq!(rumble.pending(slot(1)), Some(RumbleRequest::Stop));
    }

    #[test]
    fn the_last_request_for_a_slot_in_a_frame_wins() {
        let mut rumble = Rumble::default();
        let first = RumbleEffect::dual(1.0, 0.0, SHORT);
        let second = RumbleEffect::dual(0.0, 1.0, SHORT);
        rumble.play(slot(0), first);
        rumble.play(slot(0), second);
        assert_eq!(rumble.pending(slot(0)), Some(RumbleRequest::Play(second)));

        rumble.stop(slot(0));
        assert_eq!(rumble.pending(slot(0)), Some(RumbleRequest::Stop));

        rumble.stop_all();
        rumble.play(slot(2), first);
        assert_eq!(rumble.pending(slot(1)), Some(RumbleRequest::Stop));
        assert_eq!(rumble.pending(slot(2)), Some(RumbleRequest::Play(first)));
    }

    #[test]
    fn slots_out_of_range_are_ignored() {
        let mut rumble = Rumble::default();
        rumble.play(slot(MAX_CONTROLLERS), RumbleEffect::uniform(1.0, SHORT));
        assert_eq!(rumble.pending(slot(MAX_CONTROLLERS)), None);
        assert_eq!(rumble, Rumble::default());
    }
}
