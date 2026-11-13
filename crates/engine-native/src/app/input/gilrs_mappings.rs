//! The pad mapping database the desktop host gives gilrs.
//!
//! gilrs maps a pad's elements to the standard layout with an SDL-format
//! mapping chosen by the pad's GUID. Its own bundled database is
//! SDL_GameControllerDB as of its release, which lacks pads that SDL itself
//! maps from its built-in list, so a pad like that arrives with gilrs's
//! default mapping and only some of its buttons work. The host turns the
//! bundled database off and loads the tables in `controller-mappings/`
//! instead: both sources merged, one table per desktop platform, generated
//! by `scripts/update_controller_mappings.py` (its docstring has the merge
//! rule; the directory's README has the sources and how to update them).
//!
//! `SDL_GAMECONTROLLERCONFIG` still applies, and over these tables: gilrs
//! loads it after the builder's mappings, and a later mapping for a GUID
//! replaces an earlier one. A player whose pad is missing or wrong can fix it
//! that way without a new build.
//!
//! gilrs gives each of a pad's axes and buttons one target and keeps no axis
//! ranges, so the script fits every entry to that: a D-pad reported on two
//! axes becomes the left stick, and a binding gilrs would apply with another
//! meaning (a button on a negative half axis, an inverted axis, half of an
//! axis target) is left out. The tests below check the compiled table for
//! those shapes.
//!
//! Only the table for the target platform is compiled in, by the same
//! platform split gilrs uses for `platform:` fields. gilrs runs on no other
//! host here (Android and iOS read pads themselves, ADRs 0054 and 0065).

use gilrs::GilrsBuilder;

#[cfg(any(target_os = "linux", target_os = "dragonfly", target_os = "freebsd"))]
const MAPPINGS: &str = include_str!("../../../controller-mappings/linux.txt");
#[cfg(target_os = "macos")]
const MAPPINGS: &str = include_str!("../../../controller-mappings/macos.txt");
#[cfg(windows)]
const MAPPINGS: &str = include_str!("../../../controller-mappings/windows.txt");
/// gilrs names any other platform `Unknown`, which no mapping is for.
#[cfg(not(any(
    target_os = "linux",
    target_os = "dragonfly",
    target_os = "freebsd",
    target_os = "macos",
    windows
)))]
const MAPPINGS: &str = "";

/// A gilrs builder with the host's mapping tables in place of gilrs's own.
pub(super) fn gilrs_builder() -> GilrsBuilder {
    GilrsBuilder::new()
        .add_included_mappings(false)
        .add_mappings(MAPPINGS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(table: &str) -> impl Iterator<Item = &str> {
        table
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
    }

    /// Every entry has a GUID gilrs can match, names this platform, and
    /// appears once, so which entry a pad gets never depends on line order.
    #[test]
    fn every_entry_is_keyed_by_a_guid_once_and_names_its_platform() {
        let platform = match () {
            _ if cfg!(target_os = "macos") => Some("platform:Mac OS X,"),
            _ if cfg!(windows) => Some("platform:Windows,"),
            _ if cfg!(any(
                target_os = "linux",
                target_os = "dragonfly",
                target_os = "freebsd"
            )) =>
            {
                Some("platform:Linux,")
            }
            _ => None,
        };
        let mut guids = std::collections::HashSet::new();
        for entry in entries(MAPPINGS) {
            let guid = &entry[..32];
            assert!(
                guid.bytes().all(|byte| byte.is_ascii_hexdigit()) && entry.as_bytes()[32] == b',',
                "{entry}"
            );
            assert!(guids.insert(guid), "duplicate GUID {guid}");
            assert!(platform.is_some_and(|name| entry.contains(name)), "{entry}");
        }
    }

    /// The SDL element names gilrs reads as axes; every other name is a
    /// button.
    const GILRS_AXIS_NAMES: [&str; 7] =
        ["leftx", "lefty", "leftz", "rightx", "righty", "rightz", "z"];

    fn bindings(entry: &str) -> impl Iterator<Item = (&str, &str)> {
        entry
            .split(',')
            .skip(2)
            .filter_map(|field| field.split_once(':'))
    }

    /// gilrs presses a button bound to an axis at the axis's positive end, and
    /// drops `~` and `+`/`-` halves. A table binding in one of those shapes
    /// would press something other than what it names: a D-pad split over an
    /// axis's halves loses two directions, and one of the others answers the
    /// opposite direction.
    #[test]
    fn no_binding_needs_an_axis_range_gilrs_drops() {
        for entry in entries(MAPPINGS) {
            for (key, value) in bindings(entry) {
                if !value.contains('a') || key == "platform" {
                    continue;
                }
                let target = key.trim_start_matches(['+', '-']);
                let is_axis_target = GILRS_AXIS_NAMES.contains(&target);
                assert!(!value.ends_with('~'), "inverted {key}:{value} in {entry}");
                assert!(
                    is_axis_target || !value.starts_with('-'),
                    "button on a negative half axis {key}:{value} in {entry}"
                );
                assert!(
                    !is_axis_target || key == target,
                    "half of an axis target {key}:{value} in {entry}"
                );
            }
        }
    }

    /// A PlayStation Classic pad reports its D-pad on two axes. Its upstream
    /// entry splits them into D-pad halves, which gilrs can't apply; read as
    /// the left stick, all four directions work.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_dpad_on_two_axes_reads_as_the_left_stick() {
        let entry = entries(MAPPINGS)
            .find(|entry| entry.starts_with("030000004c050000da0c000011010000,"))
            .expect("PlayStation Classic entry");
        let bindings: Vec<_> = bindings(entry).collect();
        assert!(bindings.contains(&("leftx", "a0")), "{entry}");
        assert!(bindings.contains(&("lefty", "a1")), "{entry}");
        assert!(
            !bindings.iter().any(|(key, _)| key.starts_with("dp")),
            "{entry}"
        );
    }

    /// The pad that showed the gap: an 8BitDo pad on the M30 2.4G receiver
    /// (USB 0ca3:0024, version 0111), mapped on Linux only by SDL's
    /// built-in list.
    #[cfg(target_os = "linux")]
    #[test]
    fn sdl_built_in_entries_fill_gaps_in_the_community_database() {
        assert!(entries(MAPPINGS)
            .any(|entry| entry
                .starts_with("03000000a30c00002400000011010000,8BitDo M30 2.4G Gamepad,")));
    }
}
