//! When the web host asks the browser for its pads.
//!
//! `navigator.getGamepads()` is the dearest call of the frame's housekeeping
//! on slow browsers even when it returns no pad: 0.2 to 0.45 ms a frame on a
//! smart TV's Chromium 108 on a 32-bit ARM core. Buttons and sticks send no
//! events, so while a pad is connected the host polls every frame, as it
//! always did. While none is, it polls only:
//!
//! - at the first frame;
//! - at the frame after a `gamepadconnected` or `gamepaddisconnected`, for
//!   any index: the poll then reads every slot, as the frame after the event
//!   always did, so `GamepadLayouts` sees the same events at the same polls;
//! - at least every `IDLE_POLL_INTERVAL`, for a browser that sends the
//!   events late or not at all, or that shows a pad only once the page has
//!   asked for pads.
//!
//! A pad that connects is then seen at the frame after its event, and within
//! `IDLE_POLL_INTERVAL` without one. Hidden pages get no animation frames, so
//! they poll nothing either way.

use std::time::Duration;

/// How long the host goes without asking for pads while none is connected.
/// Short enough that a pad whose event never comes still answers within a
/// moment of being plugged in or woken; long enough that at 60 frames a
/// second the TV browser's 0.2 to 0.45 ms poll averages under 0.015 ms a
/// frame.
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Whether this frame polls the pads, from the pads connected and the
/// browser's connection events.
#[derive(Debug, Default)]
pub(super) struct GamepadPolling {
    /// A connection event came since the last poll.
    connection_event: bool,
    /// When the pads were last polled, on the page clock.
    last_poll: Option<Duration>,
}

impl GamepadPolling {
    /// Notes a `gamepadconnected` or `gamepaddisconnected`.
    pub(super) fn note_connection_event(&mut self) {
        self.connection_event = true;
    }

    /// Whether to poll at `now`, given whether the host has a pad connected,
    /// and if so takes it as polled.
    pub(super) fn poll_due(&mut self, now: Duration, pad_connected: bool) -> bool {
        let idle_for_long = self.last_poll.is_none_or(|last| {
            now.checked_sub(last)
                .is_none_or(|idle| idle >= IDLE_POLL_INTERVAL)
        });
        let due = pad_connected || self.connection_event || idle_for_long;
        if due {
            self.connection_event = false;
            self.last_poll = Some(now);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn the_first_frame_polls() {
        let mut polling = GamepadPolling::default();
        assert!(polling.poll_due(at(1_000), false));
    }

    #[test]
    fn with_no_pad_and_no_event_it_polls_twice_a_second() {
        let mut polling = GamepadPolling::default();
        let mut polled_at = Vec::new();
        let mut now = at(0);
        while now < at(2_000) {
            if polling.poll_due(now, false) {
                polled_at.push(now);
            }
            now += FRAME;
        }
        // The first frame, then the first frame half a second after each.
        assert_eq!(polled_at, [at(0), at(512), at(1_024), at(1_536)]);
    }

    #[test]
    fn an_event_polls_at_the_next_frame_only() {
        let mut polling = GamepadPolling::default();
        assert!(polling.poll_due(at(0), false));
        assert!(!polling.poll_due(at(16), false));
        polling.note_connection_event();
        assert!(polling.poll_due(at(32), false));
        // The poll found no pad, so the frames after it go back to waiting.
        assert!(!polling.poll_due(at(48), false));
        // Several events between two frames are one poll.
        polling.note_connection_event();
        polling.note_connection_event();
        assert!(polling.poll_due(at(64), false));
        assert!(!polling.poll_due(at(80), false));
    }

    #[test]
    fn a_connected_pad_polls_every_frame() {
        let mut polling = GamepadPolling::default();
        for frame in 0..10 {
            assert!(polling.poll_due(at(frame * 16), true));
        }
        // Once it left, the wait counts from the last poll.
        assert!(!polling.poll_due(at(160), false));
        assert!(polling.poll_due(at(144 + 500), false));
    }

    #[test]
    fn a_clock_that_goes_back_polls() {
        let mut polling = GamepadPolling::default();
        assert!(polling.poll_due(at(1_000), false));
        assert!(polling.poll_due(at(900), false));
    }
}
