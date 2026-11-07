//! Which gilrs pad elements press which `ControllerButton`, on desktop.
//!
//! gilrs applies an SDL-format mapping from its bundled database (or the
//! `SDL_GAMECONTROLLERCONFIG` variable) and names each element it maps. An
//! element the mapping leaves out still reaches gilrs's state, as
//! `Button::Unknown` with its native code. Two cases lose real buttons that
//! way:
//!
//! - A database entry chosen by vendor, product and version can belong to a
//!   different pad that shares those ids. One that maps the triggers to axes
//!   leaves a pad with digital trigger buttons (`BTN_TL2`/`BTN_TR2`) with no
//!   triggers at all.
//! - Six-button pads report C and Z, which the standard layout has no place
//!   for, so they were dropped.
//!
//! The rule here, in [`button_down`]: a button is down when an element the
//! mapping gives it is down, or when the platform's own element for that
//! button is down and the mapping gives that element to nothing else. SDL
//! reads a gamepad button the same way, as any of its bindings being down,
//! and its automatic Linux mapping falls back to `BTN_TL2`/`BTN_TR2` when a
//! pad has no trigger axis. C and Z press the shoulders, where the default
//! mapping puts the fighter buttons C and Z, as the Android host does
//! (ADR 0054).
//!
//! Only Linux names its elements by function: gilrs's native codes there are
//! the kernel's evdev codes (`BTN_TL2` is the left trigger). On Windows and
//! macOS they number buttons by position, so a free element counts there only
//! when the mapping has none for the button, which is gilrs's own fallback.
//! Unlike gilrs's `Gamepad::is_pressed`, an element the mapping gives to
//! another button never counts, so a pad whose entry puts its C on a
//! shoulder does not press both shoulders.
//!
//! Reading the pad and slots live in `controller.rs`. The rule takes plain
//! values, so its tests need no pad.

use engine_core::{host::controller::HostControllerFrame, ControllerButton};
use gilrs::{ev::AxisOrBtn, Button, Gamepad};

/// Whether native codes name elements by function rather than by position.
pub(super) const NATIVE_CODES_NAME_ELEMENTS: bool = cfg!(target_os = "linux");

/// gilrs calls the shoulders `LeftTrigger`/`RightTrigger` and the triggers
/// `LeftTrigger2`/`RightTrigger2`. C and Z come last and add to the
/// shoulders.
pub(super) const GILRS_BUTTONS: [(Button, ControllerButton); 18] = [
    (Button::South, ControllerButton::South),
    (Button::East, ControllerButton::East),
    (Button::West, ControllerButton::West),
    (Button::North, ControllerButton::North),
    (Button::LeftTrigger, ControllerButton::LeftShoulder),
    (Button::RightTrigger, ControllerButton::RightShoulder),
    (Button::LeftTrigger2, ControllerButton::LeftTrigger),
    (Button::RightTrigger2, ControllerButton::RightTrigger),
    (Button::Select, ControllerButton::Select),
    (Button::Start, ControllerButton::Start),
    (Button::LeftThumb, ControllerButton::LeftStick),
    (Button::RightThumb, ControllerButton::RightStick),
    (Button::DPadUp, ControllerButton::DpadUp),
    (Button::DPadDown, ControllerButton::DpadDown),
    (Button::DPadLeft, ControllerButton::DpadLeft),
    (Button::DPadRight, ControllerButton::DpadRight),
    (Button::C, ControllerButton::LeftShoulder),
    (Button::Z, ControllerButton::RightShoulder),
];

/// What one gilrs button's elements look like on one pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ButtonSources {
    /// Whether the element the mapping gives this button is down, or `None`
    /// when the mapping gives it none.
    pub mapped: Option<bool>,
    /// The platform's own element for this button, if it has one.
    pub native: Option<NativeElement>,
}

/// The platform's own element for a button: what the pad's mapping makes of
/// it, and whether it is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NativeElement {
    pub mapped_as: Option<AxisOrBtn>,
    pub down: bool,
}

/// Whether `button` is down, from its sources on one pad.
pub(super) fn button_down(
    button: Button,
    sources: ButtonSources,
    native_codes_name_elements: bool,
) -> bool {
    if sources.mapped == Some(true) {
        return true;
    }
    let Some(native) = sources.native else {
        return false;
    };
    match native.mapped_as {
        // The mapping gives this element to the button too (gilrs's default
        // mapping gives a trigger both its axis and its button).
        Some(AxisOrBtn::Btn(mapped)) if mapped == button => native.down,
        // A free element: trusted by name on Linux, and everywhere when the
        // mapping has nothing else for the button.
        None => native.down && (native_codes_name_elements || sources.mapped.is_none()),
        // The mapping gives it to another button or axis.
        Some(_) => false,
    }
}

/// Read one gilrs button's sources from a connected pad.
pub(super) fn button_sources(gamepad: &Gamepad<'_>, button: Button) -> ButtonSources {
    let state = gamepad.state();
    ButtonSources {
        mapped: gamepad
            .button_code(button)
            .map(|code| state.is_pressed(code)),
        native: button.to_nec().map(|code| NativeElement {
            mapped_as: gamepad.axis_or_btn_name(code),
            down: state.is_pressed(code),
        }),
    }
}

/// Set every engine button of `frame` from `gamepad`. Buttons start up and
/// several gilrs buttons may press the same engine button.
pub(super) fn set_buttons(frame: &mut HostControllerFrame, gamepad: &Gamepad<'_>) {
    for (button, host_button) in GILRS_BUTTONS {
        let down = button_down(
            button,
            button_sources(gamepad, button),
            NATIVE_CODES_NAME_ELEMENTS,
        );
        if down {
            frame.set_button(host_button, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gilrs::Axis;

    fn native(mapped_as: Option<AxisOrBtn>, down: bool) -> Option<NativeElement> {
        Some(NativeElement { mapped_as, down })
    }

    #[test]
    fn every_engine_controller_button_has_a_gilrs_button() {
        for button in ControllerButton::ALL {
            assert!(
                GILRS_BUTTONS.iter().any(|(_, mapped)| mapped == button),
                "{button:?}"
            );
        }
    }

    #[test]
    fn six_button_pads_press_the_shoulders_with_c_and_z() {
        let shoulder = |gilrs_button| {
            GILRS_BUTTONS
                .iter()
                .find(|(button, _)| *button == gilrs_button)
                .map(|(_, host)| *host)
        };
        assert_eq!(shoulder(Button::C), Some(ControllerButton::LeftShoulder));
        assert_eq!(shoulder(Button::Z), Some(ControllerButton::RightShoulder));
    }

    #[test]
    fn the_mapped_element_presses_its_button() {
        let sources = ButtonSources {
            mapped: Some(true),
            native: None,
        };
        assert!(button_down(Button::South, sources, true));
        assert!(button_down(Button::South, sources, false));
    }

    /// The case that motivated the rule: a database entry maps the left
    /// trigger to an axis the pad barely moves, and the pad's real trigger
    /// button arrives unmapped.
    #[test]
    fn an_unmapped_trigger_button_presses_a_trigger_mapped_to_an_axis() {
        let sources = ButtonSources {
            mapped: Some(false),
            native: native(None, true),
        };
        assert!(button_down(Button::LeftTrigger2, sources, true));
        // Positional native codes are not trusted while the mapping names
        // another element for the trigger.
        assert!(!button_down(Button::LeftTrigger2, sources, false));
    }

    #[test]
    fn either_element_holds_the_button() {
        let axis_only = ButtonSources {
            mapped: Some(true),
            native: native(None, false),
        };
        let button_only = ButtonSources {
            mapped: Some(false),
            native: native(None, true),
        };
        let neither = ButtonSources {
            mapped: Some(false),
            native: native(None, false),
        };
        assert!(button_down(Button::RightTrigger2, axis_only, true));
        assert!(button_down(Button::RightTrigger2, button_only, true));
        assert!(!button_down(Button::RightTrigger2, neither, true));
    }

    #[test]
    fn a_native_element_given_to_another_button_is_left_to_it() {
        // A Saturn-style entry maps the C button's element to a shoulder and
        // has no C: pressing it must not press both shoulders.
        let sources = ButtonSources {
            mapped: None,
            native: native(Some(AxisOrBtn::Btn(Button::RightTrigger)), true),
        };
        assert!(!button_down(Button::C, sources, true));
        assert!(!button_down(Button::C, sources, false));

        let as_axis = ButtonSources {
            mapped: None,
            native: native(Some(AxisOrBtn::Axis(Axis::LeftZ)), true),
        };
        assert!(!button_down(Button::LeftTrigger2, as_axis, true));
    }

    #[test]
    fn a_native_element_mapped_to_its_own_button_counts() {
        // gilrs's default mapping gives both a trigger axis and the trigger
        // button to `LeftTrigger2`, and reports one of them as its element.
        let sources = ButtonSources {
            mapped: Some(false),
            native: native(Some(AxisOrBtn::Btn(Button::LeftTrigger2)), true),
        };
        assert!(button_down(Button::LeftTrigger2, sources, true));
        assert!(button_down(Button::LeftTrigger2, sources, false));
    }

    #[test]
    fn a_button_the_mapping_leaves_out_falls_back_to_its_native_element_everywhere() {
        // gilrs's own fallback, kept on positional platforms too.
        let sources = ButtonSources {
            mapped: None,
            native: native(None, true),
        };
        assert!(button_down(Button::Z, sources, true));
        assert!(button_down(Button::Z, sources, false));
    }

    #[test]
    fn a_button_without_elements_stays_up() {
        let sources = ButtonSources {
            mapped: None,
            native: None,
        };
        assert!(!button_down(Button::C, sources, true));
    }
}
