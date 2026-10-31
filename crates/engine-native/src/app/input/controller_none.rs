//! Controller adapter for hosts without a controller backend yet (iOS).
//!
//! gilrs has no iOS backend and winit does not expose Apple's GameController
//! devices, so player input on iOS comes from touch (the pointer) and hardware
//! keyboards only. GameController support is backlog work ("Apple Mobile Host
//! Follow-ups"). The API mirrors the other adapters so the input facade stays
//! platform-neutral.

use engine_core::host::input::HostInput;

use super::NativeClock;

pub(super) struct NativeControllerInput;

impl NativeControllerInput {
    pub(super) fn new() -> anyhow::Result<Self> {
        Ok(Self)
    }

    pub(super) fn poll(&mut self, _host: &mut HostInput, _clock: &NativeClock) {}
}
