//! Controller adapter for hosts without a controller backend yet (iOS).
//! Without pads there is nothing to rumble, so rumble requests are dropped.
//!
//! gilrs has no iOS backend and winit does not expose Apple's GameController
//! devices, so player input on iOS comes from touch (the pointer) and hardware
//! keyboards only. GameController support is backlog work ("Apple Mobile Host
//! Follow-ups"). The API mirrors the other adapters so the input facade stays
//! platform-neutral.

use engine_core::{host::input::HostInput, Rumble};

use super::NativeClock;

pub(super) struct NativeControllerInput;

impl NativeControllerInput {
    pub(super) fn new() -> anyhow::Result<Self> {
        Ok(Self)
    }

    pub(super) fn poll(&mut self, _host: &mut HostInput, _clock: &NativeClock) {}

    /// No pads, so nothing rumbles; the requests are dropped.
    pub(super) fn apply_rumble(&mut self, rumble: &mut Rumble) {
        engine_core::host::rumble::take_requests(rumble).for_each(drop);
    }
}
