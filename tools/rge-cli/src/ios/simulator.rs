//! Choosing one iOS Simulator and running the app in it.
//!
//! The device list comes from `xcrun simctl list devices available -j`. A
//! run resolves one simulator to its UDID ([`choose`]) and names that UDID
//! in every later `simctl` command, never the `booted` alias, which is
//! ambiguous when several simulators run and empty when none does:
//!
//! - `--simulator UDID` picks that simulator;
//! - `--simulator NAME` picks the simulator with that name, on the newest
//!   iOS runtime when several runtimes have one;
//! - by default, the first iPhone (by device type, not by name) of the
//!   newest iOS runtime installed, so a Mac with any Xcode works without
//!   naming a model.
//!
//! A runtime older than the app's minimum iOS version is refused either way,
//! before the build.
//!
//! [`launch_steps`] then boots it and waits until it is ready
//! (`simctl bootstatus -b`, which also accepts a simulator already booted),
//! installs the app and launches it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use super::tools::Step;

/// The prefix of iOS runtime identifiers, before `<major>-<minor>`.
const IOS_RUNTIME_PREFIX: &str = "com.apple.CoreSimulator.SimRuntime.iOS-";
/// What iPhones' device type identifiers contain
/// (`com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro`).
const IPHONE_TYPE: &str = "iPhone";

/// `simctl list devices -j`.
#[derive(Debug, Deserialize)]
struct DeviceList {
    devices: BTreeMap<String, Vec<Device>>,
}

/// One entry of [`DeviceList`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    udid: String,
    name: String,
    #[serde(default)]
    device_type_identifier: String,
    #[serde(default = "available")]
    is_available: bool,
}

fn available() -> bool {
    true
}

/// One available iOS simulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Simulator {
    pub(crate) udid: String,
    pub(crate) name: String,
    /// The iOS version of its runtime, as `[major, minor]`.
    pub(crate) runtime: Vec<u32>,
    pub(crate) device_type: String,
}

impl Simulator {
    /// `iPhone 17 (iOS 26.4, <udid>)`.
    pub(crate) fn describe(&self) -> String {
        let version: Vec<String> = self.runtime.iter().map(u32::to_string).collect();
        format!("{} (iOS {}, {})", self.name, version.join("."), self.udid)
    }
}

/// The available iOS simulators in `json` (other platforms' are left out),
/// newest runtime first, keeping `simctl`'s order within a runtime.
pub(crate) fn parse(json: &str) -> Result<Vec<Simulator>> {
    let list: DeviceList =
        serde_json::from_str(json).context("reading `xcrun simctl list devices` output")?;
    let mut runtimes: Vec<(Vec<u32>, Vec<Device>)> = list
        .devices
        .into_iter()
        .filter_map(|(runtime, devices)| Some((ios_version(&runtime)?, devices)))
        .collect();
    runtimes.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(runtimes
        .into_iter()
        .flat_map(|(runtime, devices)| {
            devices
                .into_iter()
                .filter(|device| device.is_available)
                .map(move |device| Simulator {
                    udid: device.udid,
                    name: device.name,
                    runtime: runtime.clone(),
                    device_type: device.device_type_identifier,
                })
        })
        .collect())
}

/// `com.apple.CoreSimulator.SimRuntime.iOS-26-4` → `[26, 4]`.
fn ios_version(runtime: &str) -> Option<Vec<u32>> {
    runtime
        .strip_prefix(IOS_RUNTIME_PREFIX)?
        .split('-')
        .map(|part| part.parse().ok())
        .collect()
}

/// The simulator `wanted` names (a UDID or a name), or the default one, on
/// a runtime of at least `minimum` (`[major, minor]`). See the module
/// comment.
pub(crate) fn choose(
    simulators: &[Simulator],
    wanted: Option<&str>,
    minimum: &[u32],
) -> Result<Simulator> {
    let minimum_text = minimum
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    let found = match wanted {
        Some(wanted) => simulators
            .iter()
            .find(|simulator| simulator.udid.eq_ignore_ascii_case(wanted))
            .or_else(|| simulators.iter().find(|simulator| simulator.name == wanted)),
        None => simulators.iter().find(|simulator| {
            simulator.device_type.contains(IPHONE_TYPE) && simulator.runtime.as_slice() >= minimum
        }),
    };
    if let Some(simulator) = found {
        if simulator.runtime.as_slice() < minimum {
            bail!(
                "{} runs iOS older than {minimum_text}, the app's minimum; pick a simulator with a newer runtime",
                simulator.describe()
            );
        }
        return Ok(simulator.clone());
    }
    let mut names: Vec<&str> = simulators
        .iter()
        .map(|simulator| simulator.name.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    match wanted {
        Some(wanted) if !names.is_empty() => bail!(
            "no available iOS simulator is named {wanted:?} or has that UDID; available: {}",
            names.join(", ")
        ),
        Some(wanted) => bail!(
            "no available iOS simulator is named {wanted:?}: no iOS simulator is installed; add an iOS runtime in Xcode's Settings > Components"
        ),
        None => bail!(
            "no available iPhone simulator on iOS {minimum_text} or newer{}; add an iOS runtime in Xcode's Settings > Components, or pass --simulator",
            if names.is_empty() {
                String::new()
            } else {
                format!(" (available: {})", names.join(", "))
            }
        ),
    }
}

/// The commands that boot `simulator`, install `app` and launch
/// `bundle_id`, in order. Opening the Simulator window is separate: it may
/// fail without a desktop session, and the app runs without it.
pub(crate) fn launch_steps(simulator: &Simulator, app: &Path, bundle_id: &str) -> Vec<Step> {
    let simctl = |arguments: Vec<OsString>| {
        let mut all: Vec<OsString> = vec!["simctl".into()];
        all.extend(arguments);
        Step::new("xcrun", all)
    };
    let udid = || OsString::from(&simulator.udid);
    vec![
        simctl(vec!["bootstatus".into(), udid(), "-b".into()]),
        simctl(vec!["install".into(), udid(), app.into()]),
        simctl(vec!["launch".into(), udid(), bundle_id.into()]),
    ]
}

/// `open -a Simulator`, showing `simulator`'s window.
pub(crate) fn open_window(simulator: &Simulator) -> Step {
    Step::new(
        "open",
        vec![
            "-a".into(),
            "Simulator".into(),
            "--args".into(),
            "-CurrentDeviceUDID".into(),
            simulator.udid.clone().into(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from `xcrun simctl list devices available -j` on Xcode 26,
    /// with an older iOS runtime, a watchOS one and an unavailable device.
    const LIST: &str = r#"{
      "devices" : {
        "com.apple.CoreSimulator.SimRuntime.watchOS-11-2" : [
          { "udid" : "W1", "isAvailable" : true, "name" : "Apple Watch Series 10 (46mm)", "state" : "Shutdown" }
        ],
        "com.apple.CoreSimulator.SimRuntime.iOS-14-5" : [
          { "udid" : "OLD", "isAvailable" : true, "name" : "iPhone 8", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPhone-8" }
        ],
        "com.apple.CoreSimulator.SimRuntime.iOS-18-2" : [
          { "udid" : "A182", "isAvailable" : true, "name" : "iPhone 16", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPhone-16" },
          { "udid" : "B182", "isAvailable" : true, "name" : "iPhone 17", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPhone-17" }
        ],
        "com.apple.CoreSimulator.SimRuntime.iOS-26-4" : [
          { "udid" : "X264", "isAvailable" : false, "name" : "iPhone Air", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPhone-Air" },
          { "udid" : "C264", "isAvailable" : true, "name" : "iPad Pro 13-inch (M5)", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPad-Pro-13-inch-M5-12GB" },
          { "udid" : "R264", "isAvailable" : true, "name" : "iPhone-shaped test rig", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPad-mini-A17-Pro" },
          { "udid" : "D264", "isAvailable" : true, "name" : "Work phone", "state" : "Booted",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro" },
          { "udid" : "E264", "isAvailable" : true, "name" : "iPhone 17", "state" : "Shutdown",
            "deviceTypeIdentifier" : "com.apple.CoreSimulator.SimDeviceType.iPhone-17" }
        ],
        "com.apple.CoreSimulator.SimRuntime.iOS-26-10" : []
      }
    }"#;

    const MINIMUM: [u32; 2] = [15, 0];

    fn udid(wanted: Option<&str>) -> String {
        choose(&parse(LIST).unwrap(), wanted, &MINIMUM)
            .unwrap()
            .udid
    }

    #[test]
    fn the_default_is_the_newest_runtimes_first_iphone() {
        let simulators = parse(LIST).unwrap();
        let udids: Vec<&str> = simulators.iter().map(|s| s.udid.as_str()).collect();
        assert_eq!(
            udids,
            ["C264", "R264", "D264", "E264", "A182", "B182", "OLD"]
        );
        // By device type: a renamed iPhone counts, an iPad named "iPhone…"
        // does not.
        assert_eq!(udid(None), "D264");
        assert_eq!(
            choose(&simulators, None, &MINIMUM).unwrap().describe(),
            "Work phone (iOS 26.4, D264)"
        );
    }

    #[test]
    fn a_name_picks_the_newest_runtime_and_a_udid_picks_exactly() {
        assert_eq!(udid(Some("iPhone 17")), "E264");
        assert_eq!(udid(Some("iPhone 16")), "A182");
        assert_eq!(udid(Some("b182")), "B182");
        let error = choose(&parse(LIST).unwrap(), Some("iPhone Air"), &MINIMUM)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("available: ") && error.contains("iPad Pro 13-inch (M5)"),
            "{error}"
        );
    }

    #[test]
    fn runtimes_below_the_minimum_are_refused() {
        let simulators = parse(LIST).unwrap();
        for wanted in ["iPhone 8", "OLD"] {
            let error = choose(&simulators, Some(wanted), &MINIMUM)
                .unwrap_err()
                .to_string();
            assert!(error.contains("older than 15.0"), "{error}");
        }
        let old_only: Vec<Simulator> = simulators
            .into_iter()
            .filter(|simulator| simulator.udid == "OLD")
            .collect();
        let error = choose(&old_only, None, &MINIMUM).unwrap_err().to_string();
        assert!(error.contains("on iOS 15.0 or newer"), "{error}");
    }

    #[test]
    fn no_iphone_is_a_clear_error() {
        let error = choose(&parse(r#"{"devices":{}}"#).unwrap(), None, &MINIMUM)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no available iPhone simulator"), "{error}");
    }

    #[test]
    fn every_command_names_the_udid() {
        let simulator = choose(&parse(LIST).unwrap(), None, &MINIMUM).unwrap();
        let lines: Vec<String> = launch_steps(&simulator, Path::new("/o/game.app"), "dev.x.game")
            .iter()
            .map(Step::line)
            .collect();
        assert_eq!(
            lines,
            [
                "xcrun simctl bootstatus D264 -b",
                "xcrun simctl install D264 /o/game.app",
                "xcrun simctl launch D264 dev.x.game",
            ]
        );
        assert!(!lines.iter().any(|line| line.contains("booted")));
    }
}
