//! Desktop rumble through gilrs force feedback.
//!
//! gilrs already runs a force-feedback thread for every `Gilrs` (its default),
//! waking every 50 ms to sum the effects playing on each pad and send one
//! strong and one weak level to it: an evdev `FF_RUMBLE` effect on Linux, and
//! `Gamepad.SetVibration` (Windows.Gaming.Input) on Windows. Its macOS and
//! fallback (BSD) backends have no force feedback and report no pad as
//! supporting it.
//!
//! A pad gets two effects the first time it rumbles, one per motor, each a
//! constant full-level base effect. A request then only sets each effect's
//! gain to the motor's strength, its play time, and plays it: a few messages
//! to the force-feedback thread, whose channel allocates a block for every 31
//! or so messages, and no new effect. gilrs counts time in 50 ms ticks,
//! rounding a duration up and then playing one tick past it, so a rumble
//! lasts up to 100 ms longer than asked and starts within one tick. It also
//! skips an effect whose gain is under 0.05, so a motor asked for less than
//! that stays still. Dropping the effects, when the pad leaves its slot,
//! stops them.

use engine_core::{log, RumbleEffect};
use gilrs::ff::{self, BaseEffect, BaseEffectType, EffectBuilder, Repeat, Ticks};
use gilrs::{GamepadId, Gilrs};

/// The two effects of one pad.
pub(super) struct PadMotors {
    strong: ff::Effect,
    weak: ff::Effect,
}

impl PadMotors {
    pub(super) fn new(gilrs: &mut Gilrs, pad: GamepadId) -> Result<Self, ff::Error> {
        let mut motor = |kind| {
            EffectBuilder::new()
                .add_effect(BaseEffect {
                    kind,
                    ..BaseEffect::default()
                })
                .gamepads(&[pad])
                .finish(gilrs)
        };
        Ok(Self {
            strong: motor(BaseEffectType::Strong {
                magnitude: u16::MAX,
            })?,
            weak: motor(BaseEffectType::Weak {
                magnitude: u16::MAX,
            })?,
        })
    }

    pub(super) fn play(&self, effect: RumbleEffect) {
        let time = Repeat::For(Ticks::from(effect.duration()));
        for (motor, strength) in [(&self.strong, effect.strong()), (&self.weak, effect.weak())] {
            let sent = if strength > 0.0 {
                motor
                    .set_gain(strength)
                    .and_then(|()| motor.set_repeat(time))
                    .and_then(|()| motor.play())
            } else {
                motor.stop()
            };
            if let Err(error) = sent {
                log::warn!("controller rumble failed: {error}");
            }
        }
    }

    pub(super) fn stop(&self) {
        for motor in [&self.strong, &self.weak] {
            if let Err(error) = motor.stop() {
                log::warn!("controller rumble failed to stop: {error}");
            }
        }
    }
}
