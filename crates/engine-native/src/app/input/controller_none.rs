//! Controller adapter for hosts without a controller backend yet (iOS).
//!
//! gilrs has no iOS backend and winit does not expose Apple's GameController
//! devices, so player input on iOS comes from touch (the pointer) and hardware
//! keyboards only. GameController support is backlog work ("Apple Mobile Host
//! Follow-ups"). The API mirrors the other adapters so the input facade stays
//! platform-neutral.

use engine_core::ValidatedInputConfig;

use super::PLAYER_BUTTON_COUNT;

pub(super) struct NativeControllerInput;

impl NativeControllerInput {
    pub(super) fn new(_config: &ValidatedInputConfig) -> anyhow::Result<Self> {
        Ok(Self)
    }

    pub(super) fn accumulate(
        &mut self,
        _player_previous_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
        _player_current_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
    ) {
    }

    pub(super) fn advance_frame(&mut self) {}

    pub(super) fn invalidate_current(&mut self) {}
}
