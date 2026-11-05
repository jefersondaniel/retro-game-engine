//! Host side of controller rumble: taking a frame's requests, converting
//! strengths and durations to each platform's units, and holding motors for
//! platforms whose rumble call has no duration.
//!
//! Games fill `ctx.rumble` (`crate::Rumble`); after the frame a host calls
//! [`take_requests`] and drives its devices. What the device calls are lives
//! in the host crates. Everything here is plain arithmetic over numbers, so
//! its tests run on every host.

use std::time::Duration;

use crate::{ControllerSlot, Rumble, MAX_CONTROLLERS};

pub use crate::input::RumbleRequest;

/// The frame's requests, one per slot that has any, in slot order. The table
/// is left empty for the next frame.
pub fn take_requests(
    rumble: &mut Rumble,
) -> impl Iterator<Item = (ControllerSlot, RumbleRequest)> + '_ {
    rumble
        .requests
        .iter_mut()
        .enumerate()
        .filter_map(|(index, request)| {
            request
                .take()
                .map(|request| (ControllerSlot::from_index(index), request))
        })
}

/// A strength in `0.0..=1.0` as a 16-bit motor level, as libretro, gilrs and
/// Linux force feedback take it.
pub fn motor_level(strength: f32) -> u16 {
    (strength.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16
}

/// A strength in `0.0..=1.0` as an Android vibration amplitude: `0` is off,
/// and any other strength is at least `1`, so a faint request still plays.
pub fn amplitude_255(strength: f32) -> i32 {
    const FULL: f32 = 255.0;
    if strength <= 0.0 || strength.is_nan() {
        return 0;
    }
    ((strength.min(1.0) * FULL).round() as i32).max(1)
}

/// Whole milliseconds, rounded up so a short request still plays.
pub fn whole_millis(duration: Duration) -> u32 {
    let millis = duration.as_nanos().div_ceil(1_000_000);
    u32::try_from(millis).unwrap_or(u32::MAX)
}

/// Both motors' 16-bit levels.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MotorLevels {
    pub strong: u16,
    pub weak: u16,
}

impl MotorLevels {
    pub const OFF: Self = Self { strong: 0, weak: 0 };
}

/// Motor levels per slot, for hosts whose rumble call sets a level and has no
/// duration (libretro). The host feeds it each request and calls
/// [`HeldRumble::update`] once a frame; it reports a slot only when its
/// levels change, so a held rumble costs nothing per frame.
#[derive(Debug, Clone)]
pub struct HeldRumble {
    /// Levels each slot should have, and when they end.
    wanted: [(MotorLevels, Duration); MAX_CONTROLLERS],
    /// Levels last reported to the host.
    applied: [MotorLevels; MAX_CONTROLLERS],
}

impl Default for HeldRumble {
    fn default() -> Self {
        Self {
            wanted: [(MotorLevels::OFF, Duration::ZERO); MAX_CONTROLLERS],
            applied: [MotorLevels::OFF; MAX_CONTROLLERS],
        }
    }
}

impl HeldRumble {
    /// Apply one request at `now`, on the host's frame clock.
    pub fn request(&mut self, slot: ControllerSlot, request: RumbleRequest, now: Duration) {
        let Some(wanted) = self.wanted.get_mut(slot.index()) else {
            return;
        };
        *wanted = match request {
            RumbleRequest::Play(effect) => (
                MotorLevels {
                    strong: motor_level(effect.strong()),
                    weak: motor_level(effect.weak()),
                },
                now + effect.duration(),
            ),
            RumbleRequest::Stop => (MotorLevels::OFF, now),
        };
    }

    /// End rumbles whose time is up at `now`, and call `set` for every slot
    /// whose levels differ from what it last reported.
    pub fn update(&mut self, now: Duration, mut set: impl FnMut(ControllerSlot, MotorLevels)) {
        for (index, (wanted, end)) in self.wanted.iter_mut().enumerate() {
            if now >= *end {
                *wanted = MotorLevels::OFF;
            }
            if self.applied[index] != *wanted {
                self.applied[index] = *wanted;
                set(ControllerSlot::from_index(index), *wanted);
            }
        }
    }

    /// Turn every motor still on off, for shutdown.
    pub fn stop_all(&mut self, set: impl FnMut(ControllerSlot, MotorLevels)) {
        for wanted in &mut self.wanted {
            *wanted = (MotorLevels::OFF, Duration::ZERO);
        }
        self.update(Duration::ZERO, set);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RumbleEffect;

    const MS: Duration = Duration::from_millis(1);

    fn slot(index: usize) -> ControllerSlot {
        ControllerSlot::from_index(index)
    }

    fn collect(held: &mut HeldRumble, now: Duration) -> Vec<(usize, MotorLevels)> {
        let mut changes = Vec::new();
        held.update(now, |slot, levels| changes.push((slot.index(), levels)));
        changes
    }

    #[test]
    fn taking_requests_empties_the_table() {
        let mut rumble = Rumble::default();
        let effect = RumbleEffect::uniform(0.5, 100 * MS);
        rumble.play(slot(3), effect);
        rumble.stop(slot(1));
        let taken: Vec<_> = take_requests(&mut rumble).collect();
        assert_eq!(
            taken,
            [
                (slot(1), RumbleRequest::Stop),
                (slot(3), RumbleRequest::Play(effect))
            ]
        );
        assert_eq!(take_requests(&mut rumble).count(), 0);
    }

    #[test]
    fn strengths_map_to_each_hosts_units() {
        assert_eq!(motor_level(0.0), 0);
        assert_eq!(motor_level(1.0), u16::MAX);
        assert_eq!(motor_level(0.5), 32768);
        assert_eq!(amplitude_255(0.0), 0);
        assert_eq!(amplitude_255(1.0), 255);
        assert_eq!(amplitude_255(0.5), 128);
        assert_eq!(amplitude_255(0.0001), 1, "a faint request still plays");
        assert_eq!(amplitude_255(f32::NAN), 0);
    }

    #[test]
    fn durations_round_up_to_whole_milliseconds() {
        assert_eq!(whole_millis(Duration::ZERO), 0);
        assert_eq!(whole_millis(Duration::from_micros(1)), 1);
        assert_eq!(whole_millis(Duration::from_micros(16_667)), 17);
        assert_eq!(whole_millis(Duration::from_secs(5)), 5000);
    }

    #[test]
    fn held_rumble_reports_changes_and_ends_on_time() {
        let mut held = HeldRumble::default();
        held.request(
            slot(1),
            RumbleRequest::Play(RumbleEffect::dual(1.0, 0.5, 50 * MS)),
            100 * MS,
        );
        let on = MotorLevels {
            strong: u16::MAX,
            weak: 32768,
        };
        assert_eq!(collect(&mut held, 100 * MS), [(1, on)]);
        assert_eq!(
            collect(&mut held, 140 * MS),
            [],
            "a held level is not resent"
        );
        assert_eq!(collect(&mut held, 150 * MS), [(1, MotorLevels::OFF)]);
        assert_eq!(collect(&mut held, 160 * MS), []);
    }

    #[test]
    fn a_new_request_replaces_the_one_playing() {
        let mut held = HeldRumble::default();
        let strong = RumbleEffect::dual(1.0, 0.0, 100 * MS);
        held.request(slot(0), RumbleRequest::Play(strong), Duration::ZERO);
        collect(&mut held, Duration::ZERO);

        // The same effect again restarts its time without resending levels.
        held.request(slot(0), RumbleRequest::Play(strong), 80 * MS);
        assert_eq!(collect(&mut held, 150 * MS), []);
        assert_eq!(collect(&mut held, 180 * MS), [(0, MotorLevels::OFF)]);

        held.request(slot(0), RumbleRequest::Play(strong), 200 * MS);
        held.request(
            slot(0),
            RumbleRequest::Play(RumbleEffect::dual(0.0, 1.0, 10 * MS)),
            200 * MS,
        );
        let weak = MotorLevels {
            strong: 0,
            weak: u16::MAX,
        };
        assert_eq!(collect(&mut held, 200 * MS), [(0, weak)]);
        held.request(slot(0), RumbleRequest::Stop, 205 * MS);
        assert_eq!(collect(&mut held, 205 * MS), [(0, MotorLevels::OFF)]);
    }

    #[test]
    fn a_frame_of_requests_allocates_nothing() {
        let mut rumble = Rumble::default();
        let mut held = HeldRumble::default();
        let effect = RumbleEffect::dual(0.75, 0.25, 100 * MS);
        let allocations = crate::allocation_counter::count_allocations(|| {
            for tick in 0..8 {
                rumble.play(slot(tick % 2), effect);
            }
            rumble.stop(slot(3));
            for (slot, request) in take_requests(&mut rumble) {
                held.request(slot, request, Duration::ZERO);
            }
            held.update(Duration::ZERO, |_, _| {});
        });
        assert_eq!(allocations, 0);
    }

    #[test]
    fn stop_all_turns_off_only_running_motors() {
        let mut held = HeldRumble::default();
        held.request(
            slot(2),
            RumbleRequest::Play(RumbleEffect::uniform(1.0, 100 * MS)),
            Duration::ZERO,
        );
        collect(&mut held, Duration::ZERO);
        let mut stopped = Vec::new();
        held.stop_all(|slot, levels| stopped.push((slot.index(), levels)));
        assert_eq!(stopped, [(2, MotorLevels::OFF)]);
    }
}
