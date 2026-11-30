//! Installing and launching a device app.
//!
//! Two installers reach different iOS versions: `xcrun devicectl`
//! (CoreDevice) serves iOS 17 and newer, `ios-deploy` (MobileDevice) also
//! iOS 15 and 16. [`choose`] looks `IOS_DEVICE` up in `devicectl list
//! devices --json-output`, by CoreDevice identifier, hardware UDID or name:
//!
//! - one record that CoreDevice can pair with: `devicectl`, given that
//!   record's identifier;
//! - one record whose `connectionProperties.pairingState` is
//!   `unsupported` (a device on iOS 16 or older, which devicectl lists
//!   sparsely, often without a UDID): `ios-deploy` with the record's
//!   hardware UDID, or an error asking for the UDID when it has none;
//! - several records (two devices with one name): an error listing them;
//! - none, or no `devicectl`: `ios-deploy` with `IOS_DEVICE` as given.
//!
//! Without `IOS_DEVICE`, `ios-deploy` picks the connected device. Being
//! installed is no reason to prefer `ios-deploy` for a device CoreDevice
//! serves. All of this runs before the build.
//!
//! The fields are the `result.devices[]` layout Xcode 15 to 26 write
//! (`identifier`, `hardwareProperties.udid`, `deviceProperties.name`,
//! `connectionProperties.pairingState`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde_json::Value;

use super::tools::Step;

/// The device identifier variable.
pub(crate) const DEVICE_VARIABLE: &str = "IOS_DEVICE";
/// The pairing state of a device CoreDevice cannot serve.
const UNSUPPORTED: &str = "unsupported";
/// What to install for iOS 15 and 16.
const IOS_DEPLOY_HINT: &str = "install ios-deploy (brew install ios-deploy)";

/// The tool that installs and launches on a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Installer {
    /// With the device's CoreDevice identifier.
    Devicectl { device: String },
    /// With the device's UDID, or the connected device.
    IosDeploy {
        program: PathBuf,
        device: Option<String>,
    },
}

/// One `devicectl` device record.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    identifier: String,
    udid: Option<String>,
    name: Option<String>,
    pairing: Option<String>,
}

impl Record {
    fn matches(&self, device: &str) -> bool {
        [
            Some(&self.identifier),
            self.udid.as_ref(),
            self.name.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|value| value.eq_ignore_ascii_case(device))
    }

    fn describe(&self) -> String {
        format!(
            "{} (identifier {}, UDID {})",
            self.name.as_deref().unwrap_or("unnamed"),
            self.identifier,
            self.udid.as_deref().unwrap_or("unknown")
        )
    }
}

/// See the module comment. `listed` is `devicectl`'s device list (its
/// `--json-output`), `None` when `devicectl` is missing or failed.
pub(crate) fn choose(
    device: Option<&str>,
    listed: Option<&str>,
    ios_deploy: Option<&Path>,
) -> Result<Installer> {
    let ios_deploy_for = |udid: Option<String>, why: String| match ios_deploy {
        Some(program) => Ok(Installer::IosDeploy {
            program: program.to_path_buf(),
            device: udid,
        }),
        None => bail!("{why}, {IOS_DEPLOY_HINT}"),
    };
    let Some(device) = device else {
        return ios_deploy_for(
            None,
            format!(
                "no way to install on the device: for iOS 17 and newer, set {DEVICE_VARIABLE} to an identifier `xcrun devicectl list devices` shows; for iOS 15 and 16"
            ),
        );
    };
    let records = listed.map(records).unwrap_or_default();
    let matching: Vec<&Record> = records
        .iter()
        .filter(|record| record.matches(device))
        .collect();
    match matching.as_slice() {
        [record] if record.pairing.as_deref() != Some(UNSUPPORTED) => Ok(Installer::Devicectl {
            device: record.identifier.clone(),
        }),
        [record] => {
            let Some(udid) = record.udid.clone() else {
                bail!(
                    "{} runs an iOS that devicectl cannot install on, and devicectl does not report its UDID; set {DEVICE_VARIABLE} to the device's UDID (Finder or `ios-deploy --detect` shows it)",
                    record.describe()
                );
            };
            ios_deploy_for(
                Some(udid),
                format!(
                    "{} needs ios-deploy (devicectl serves iOS 17 and newer)",
                    record.describe()
                ),
            )
        }
        [] => ios_deploy_for(
            Some(device.to_string()),
            match listed {
                Some(_) => format!(
                    "no way to install on {DEVICE_VARIABLE}={device}: for iOS 17 and newer, `xcrun devicectl list devices` does not list it (connect and unlock it, or use an identifier it shows); for iOS 15 and 16"
                ),
                None => "no way to install on the device: for iOS 17 and newer, `xcrun devicectl` is not available (it comes with Xcode 15 and newer); for iOS 15 and 16".to_string(),
            },
        ),
        several => {
            let listed: Vec<String> = several.iter().map(|record| record.describe()).collect();
            bail!(
                "{DEVICE_VARIABLE}={device} matches several devices: {}; set it to one identifier",
                listed.join("; ")
            )
        }
    }
}

/// The records of `devicectl`'s JSON device list; none when unreadable.
fn records(listed: &str) -> Vec<Record> {
    let Ok(listed) = serde_json::from_str::<Value>(listed) else {
        return Vec::new();
    };
    let text = |entry: &Value, pointer: &str| {
        entry
            .pointer(pointer)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    listed
        .pointer("/result/devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some(Record {
                identifier: text(entry, "/identifier")?,
                udid: text(entry, "/hardwareProperties/udid"),
                name: text(entry, "/deviceProperties/name"),
                pairing: text(entry, "/connectionProperties/pairingState"),
            })
        })
        .collect()
}

/// `xcrun devicectl list devices --json-output <file>`: the list, or `None`.
pub(crate) fn devicectl_devices() -> Option<String> {
    let file = std::env::temp_dir().join(format!("rge-devicectl-{}.json", std::process::id()));
    let step = Step::new(
        "xcrun",
        vec![
            "devicectl".into(),
            "list".into(),
            "devices".into(),
            "--json-output".into(),
            file.clone().into(),
        ],
    );
    let listed = step
        .output()
        .ok()
        .and_then(|_| std::fs::read_to_string(&file).ok());
    let _ = std::fs::remove_file(&file);
    listed
}

/// The commands that install `app` and launch `bundle_id`.
pub(crate) fn steps(installer: &Installer, app: &Path, bundle_id: &str) -> Vec<Step> {
    match installer {
        Installer::IosDeploy { program, device } => {
            let mut arguments: Vec<OsString> =
                vec!["--bundle".into(), app.into(), "--justlaunch".into()];
            if let Some(device) = device {
                arguments.extend(["--id".into(), device.into()]);
            }
            vec![Step::new(program, arguments)]
        }
        Installer::Devicectl { device } => {
            let devicectl = |arguments: &[&str], last: OsString| {
                let mut all: Vec<OsString> = vec!["devicectl".into()];
                all.extend(arguments.iter().map(OsString::from));
                all.extend(["--device".into(), device.into(), last]);
                Step::new("xcrun", all)
            };
            vec![
                devicectl(&["device", "install", "app"], app.into()),
                devicectl(&["device", "process", "launch"], bundle_id.into()),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from `xcrun devicectl list devices --json-output`: a paired
    /// iOS 18 phone, an older iPad CoreDevice cannot serve (listed sparsely,
    /// without a UDID or name), an older phone it lists with its UDID, and
    /// two phones with one name.
    const LISTED: &str = r#"{
      "info": { "outcome": "success", "jsonVersion": 2 },
      "result": { "devices": [
        { "identifier": "6A1B2C3D-0000-4000-8000-00000000ABCD",
          "connectionProperties": { "pairingState": "paired", "transportType": "wired", "tunnelState": "disconnected" },
          "deviceProperties": { "name": "Test iPhone", "osVersionNumber": "18.1" },
          "hardwareProperties": { "udid": "00008110-000A1B2C3D4E5F60", "platform": "iOS", "reality": "physical" } },
        { "identifier": "7B2C3D4E-0000-4000-8000-00000000BCDE",
          "connectionProperties": { "pairingState": "unsupported", "tunnelState": "unavailable" },
          "deviceProperties": {},
          "hardwareProperties": { "productType": "iPad6,3" } },
        { "identifier": "8C3D4E5F-0000-4000-8000-00000000CDEF",
          "connectionProperties": { "pairingState": "unsupported", "tunnelState": "unavailable" },
          "deviceProperties": { "name": "Old iPhone" },
          "hardwareProperties": { "udid": "0123456789abcdef0123456789abcdef01234567" } },
        { "identifier": "9D4E5F60-0000-4000-8000-00000000DEF0",
          "connectionProperties": { "pairingState": "paired" },
          "deviceProperties": { "name": "Twin" }, "hardwareProperties": { "udid": "00008110-0000000000000001" } },
        { "identifier": "AE5F6071-0000-4000-8000-00000000EF01",
          "connectionProperties": { "pairingState": "unpaired" },
          "deviceProperties": { "name": "Twin" }, "hardwareProperties": { "udid": "00008110-0000000000000002" } }
      ] }
    }"#;

    const DEPLOY: &str = "/opt/homebrew/bin/ios-deploy";

    fn ios_deploy(device: Option<&str>) -> Installer {
        Installer::IosDeploy {
            program: DEPLOY.into(),
            device: device.map(str::to_string),
        }
    }

    #[test]
    fn a_device_coredevice_serves_gets_devicectl_with_its_identifier() {
        for device in [
            "6A1B2C3D-0000-4000-8000-00000000ABCD",
            "00008110-000A1B2C3D4E5F60",
            "test iphone",
        ] {
            assert_eq!(
                choose(Some(device), Some(LISTED), Some(Path::new(DEPLOY))).unwrap(),
                Installer::Devicectl {
                    device: "6A1B2C3D-0000-4000-8000-00000000ABCD".into()
                }
            );
        }
    }

    #[test]
    fn an_unsupported_device_gets_ios_deploy_with_its_udid() {
        assert_eq!(
            choose(Some("Old iPhone"), Some(LISTED), Some(Path::new(DEPLOY))).unwrap(),
            ios_deploy(Some("0123456789abcdef0123456789abcdef01234567"))
        );
        let error = choose(Some("Old iPhone"), Some(LISTED), None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("ios-deploy"), "{error}");
        // Without a UDID in the record, the person must give it.
        let error = choose(
            Some("7B2C3D4E-0000-4000-8000-00000000BCDE"),
            Some(LISTED),
            Some(Path::new(DEPLOY)),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("set IOS_DEVICE to the device's UDID"),
            "{error}"
        );
    }

    #[test]
    fn a_name_two_devices_share_is_an_error_listing_both() {
        let error = choose(Some("Twin"), Some(LISTED), Some(Path::new(DEPLOY)))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("9D4E5F60-0000-4000-8000-00000000DEF0")
                && error.contains("AE5F6071-0000-4000-8000-00000000EF01"),
            "{error}"
        );
    }

    #[test]
    fn ios_deploy_serves_devices_devicectl_does_not_know() {
        let deploy = Some(Path::new(DEPLOY));
        assert_eq!(
            choose(Some("other"), Some(LISTED), deploy).unwrap(),
            ios_deploy(Some("other"))
        );
        assert_eq!(
            choose(Some("other"), None, deploy).unwrap(),
            ios_deploy(Some("other"))
        );
        assert_eq!(
            choose(None, Some(LISTED), deploy).unwrap(),
            ios_deploy(None)
        );
    }

    #[test]
    fn without_either_the_error_explains_both() {
        for (device, listed) in [
            (None, Some(LISTED)),
            (Some("other"), Some(LISTED)),
            (Some("x"), None),
        ] {
            let error = choose(device, listed, None).unwrap_err().to_string();
            assert!(
                error.contains("iOS 17")
                    && error.contains("iOS 15 and 16")
                    && error.contains("ios-deploy"),
                "{error}"
            );
        }
    }

    #[cfg(unix)] // The paths are written with `/`.
    #[test]
    fn install_commands() {
        let app = Path::new("/o/game.app");
        let lines = |installer: &Installer| -> Vec<String> {
            steps(installer, app, "dev.x.game")
                .iter()
                .map(Step::line)
                .collect()
        };
        assert_eq!(
            lines(&ios_deploy(Some("00008"))),
            ["/opt/homebrew/bin/ios-deploy --bundle /o/game.app --justlaunch --id 00008"]
        );
        assert_eq!(
            lines(&Installer::Devicectl {
                device: "00008".into()
            }),
            [
                "xcrun devicectl device install app --device 00008 /o/game.app",
                "xcrun devicectl device process launch --device 00008 dev.x.game",
            ]
        );
    }
}
