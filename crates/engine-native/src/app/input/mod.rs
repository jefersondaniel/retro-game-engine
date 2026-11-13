//! Native input sampling facade for desktop, Android, and iOS.
//!
//! Winit keyboard events, pointer and touch events, and host controllers
//! (gilrs on desktop) are translated into raw transitions for
//! `engine_core::host::input::HostInput`, stamped on one monotonic clock. Each
//! engine frame the collector writes `SampledInputs`: bindings, controller
//! assignment, ordered events, and raw device snapshots all come from there,
//! not from this crate.
//!
//! On Android the host reads the input queue itself, for keys, touches, and
//! controllers alike (`controller_android.rs`, ADR 0054).
//!
//! Rumble requests from `ctx.rumble` go back out through the same controller
//! adapter: gilrs force feedback on desktop, each pad's vibrator on Android,
//! nothing on iOS yet (ADR 0055). iOS reads pads from Apple's GameController
//! framework (`controller_ios.rs`).

use std::time::{Duration, Instant, SystemTime};

use engine_core::{
    host::input::HostInput, InputBindings, Rumble, SampledInputs, UVec2, ValidatedInputConfig,
    ViewportConfig,
};
use winit::event::WindowEvent;

#[cfg(target_os = "android")]
mod android_devices;
#[cfg(any(target_os = "android", test))]
mod android_pads;
#[cfg(target_os = "android")]
mod android_rumble;
#[cfg(any(target_os = "ios", test))]
mod apple_pads;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod controller;
#[cfg(target_os = "android")]
#[path = "controller_android.rs"]
mod controller;
#[cfg(target_os = "ios")]
#[path = "controller_ios.rs"]
mod controller;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod gilrs_buttons;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod gilrs_mappings;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod gilrs_rumble;
mod keyboard;
#[cfg(target_os = "android")]
mod keyboard_android;
mod pointer;

use controller::NativeControllerInput;
use pointer::NativePointerInput;

/// Event timestamps for the input collector: time since input startup.
pub(super) struct NativeClock {
    start: Instant,
    start_wall: SystemTime,
}

impl NativeClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            start_wall: SystemTime::now(),
        }
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    /// Place a wall-clock event time (gilrs stamps events with
    /// `SystemTime`) on this clock, never later than now.
    #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
    fn from_wall(&self, time: SystemTime) -> Duration {
        time.duration_since(self.start_wall)
            .unwrap_or(Duration::ZERO)
            .min(self.now())
    }
}

pub(crate) struct NativeInput {
    host: HostInput,
    clock: NativeClock,
    pointer: NativePointerInput,
    controller: NativeControllerInput,
}

impl NativeInput {
    pub(crate) fn new(config: &ValidatedInputConfig) -> anyhow::Result<Self> {
        Ok(Self {
            host: HostInput::new(config),
            clock: NativeClock::new(),
            pointer: NativePointerInput::new(),
            controller: NativeControllerInput::new()?,
        })
    }

    pub(crate) fn handle_window_event(&mut self, event: &WindowEvent) {
        let now = self.clock.now();
        match event {
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                if let Some((key, down)) = keyboard::key_transition(event) {
                    self.host.key(key, down, now);
                }
            }
            WindowEvent::Focused(false) => self.host.release_all(now),
            _ => {}
        }
        self.pointer.handle_window_event(event);
        #[cfg(target_os = "android")]
        self.controller.handle_window_event(event);
    }

    /// Start of a loop iteration: take Android's input queue from winit, and
    /// read what is waiting, whether or not this iteration draws a frame.
    #[cfg(target_os = "android")]
    pub(crate) fn begin_loop_iteration(&mut self) {
        self.controller.hold_queue();
        self.controller
            .drain_queue(&mut self.pointer, &mut self.host, &self.clock);
    }

    /// End of a loop iteration: Android may replace the queue while polling.
    #[cfg(target_os = "android")]
    pub(crate) fn end_loop_iteration(&mut self) {
        self.controller.release_queue();
    }

    pub(crate) fn sample_into_for_viewport(
        &mut self,
        viewport: ViewportConfig,
        physical_output_size: UVec2,
        bindings: &InputBindings,
        out: &mut SampledInputs,
    ) {
        #[cfg(target_os = "android")]
        self.controller
            .drain_queue(&mut self.pointer, &mut self.host, &self.clock);
        self.controller.poll(&mut self.host, &self.clock);
        let pointer = self.pointer.sample(viewport, physical_output_size);
        self.host
            .sample_into(self.clock.now(), pointer, bindings, out);
    }

    /// Hand the frame's rumble requests to the controllers, after the game's
    /// frame. Hosts without rumble drop them.
    pub(crate) fn apply_rumble(&mut self, rumble: &mut Rumble) {
        self.controller.apply_rumble(rumble);
    }
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    use super::*;
    use engine_core::{
        ControllerButton, ControllerSlot, InputConfig, KeyboardBinding, KeyboardKey, PlayerButton,
        PlayerId,
    };

    #[test]
    fn keyboard_and_controller_share_a_player_and_focus_loss_releases_both() {
        static BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
            KeyboardKey::Space,
            PlayerId::P1,
            PlayerButton::A,
        )];
        let config = InputConfig::default()
            .with_keyboard(BINDINGS)
            .validate()
            .unwrap();
        let mut input = NativeInput {
            host: HostInput::new(&config),
            clock: NativeClock::new(),
            pointer: NativePointerInput::new(),
            controller: NativeControllerInput::new_for_test(),
        };
        let mut out = SampledInputs::empty_for_host_config(&config);
        let bindings = InputBindings::for_host_config(&config);
        let slot = ControllerSlot::from_index(0);
        let sample = |input: &mut NativeInput, out: &mut SampledInputs| {
            input.sample_into_for_viewport(ViewportConfig::default(), UVec2::ZERO, &bindings, out)
        };

        input.host.key(KeyboardKey::Space, true, input.clock.now());
        input
            .controller
            .set_button_for_test(slot, ControllerButton::South, true);
        sample(&mut input, &mut out);
        assert!(out.players().p1().a().pressed());

        input.host.key(KeyboardKey::Space, false, input.clock.now());
        sample(&mut input, &mut out);
        assert!(out.players().p1().a().is_down(), "the pad still holds A");

        input.handle_window_event(&WindowEvent::Focused(false));
        sample(&mut input, &mut out);
        assert!(out.players().p1().a().released());
        sample(&mut input, &mut out);
        assert!(!out.players().p1().a().is_down(), "held through focus loss");

        input
            .controller
            .set_button_for_test(slot, ControllerButton::South, false);
        sample(&mut input, &mut out);
        input
            .controller
            .set_button_for_test(slot, ControllerButton::South, true);
        sample(&mut input, &mut out);
        assert!(out.players().p1().a().pressed());
    }
}
