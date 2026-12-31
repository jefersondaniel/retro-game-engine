//! What an iOS app is: `[package.metadata.rge.ios]`, the `cargo rge ios`
//! flags over it, and the defaults (ADR 0103).
//!
//! [`IosSettings`] is the manifest table as written; [`AppSettings`] is the
//! checked result [`AppSettings::resolve`] builds from it, the flags and the
//! package. A flag replaces a setting. Writing `Info.plist` from the result
//! is `plist.rs`.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::Deserialize;

/// The bundle identifier prefix when the game sets none. It is a
/// placeholder for development builds: a game that is shared should set its
/// own.
pub(crate) const DEFAULT_BUNDLE_ID_PREFIX: &str = "dev.retrogameengine";
/// `CFBundleVersion` when the game sets none.
const DEFAULT_BUILD_NUMBER: u32 = 1;

/// `[package.metadata.rge.ios]`.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct IosSettings {
    /// `CFBundleIdentifier`.
    pub(crate) bundle_id: Option<String>,
    /// The home-screen name (`CFBundleName`, `CFBundleDisplayName`).
    pub(crate) label: Option<String>,
    /// `landscape` or `portrait`.
    pub(crate) orientation: Option<String>,
    /// `CFBundleVersion`, an integer the game raises per upload.
    pub(crate) build_number: Option<u32>,
    /// Why the game talks to devices in the player's network, for games that do. iOS
    /// shows it when it asks the player (`NSLocalNetworkUsageDescription`).
    pub(crate) local_network: Option<String>,
    /// The game's entitlements plist for device builds (push, iCloud, app
    /// groups), relative to the manifest's folder (`entitlements.rs`).
    pub(crate) entitlements: Option<String>,
    /// Keys this version does not know, reported once.
    #[serde(flatten)]
    pub(crate) unknown: BTreeMap<String, serde_json::Value>,
}

/// The `cargo rge ios` flags that override [`IosSettings`].
#[derive(Debug, Default, Clone)]
pub(crate) struct IosFlags {
    pub(crate) bundle_id: Option<String>,
    pub(crate) label: Option<String>,
    pub(crate) orientation: Option<String>,
    pub(crate) build_number: Option<u32>,
}

/// The orientations the app supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Orientation {
    /// Both landscape sides, so the device can be turned over.
    Landscape,
    Portrait,
}

impl Orientation {
    fn parse(value: &str) -> Result<Self> {
        match value {
            "landscape" => Ok(Self::Landscape),
            "portrait" => Ok(Self::Portrait),
            _ => bail!("orientation {value:?}: use landscape or portrait"),
        }
    }

    /// `UISupportedInterfaceOrientations` values.
    pub(crate) fn plist_values(self) -> &'static [&'static str] {
        match self {
            Self::Landscape => &[
                "UIInterfaceOrientationLandscapeLeft",
                "UIInterfaceOrientationLandscapeRight",
            ],
            Self::Portrait => &["UIInterfaceOrientationPortrait"],
        }
    }
}

/// The checked settings of one app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppSettings {
    pub(crate) bundle_id: String,
    pub(crate) label: String,
    pub(crate) orientation: Orientation,
    /// `CFBundleShortVersionString`: the package version's
    /// `major.minor.patch`.
    pub(crate) version: String,
    /// `CFBundleVersion`.
    pub(crate) build_number: u32,
    pub(crate) local_network: Option<String>,
}

impl AppSettings {
    /// Flags over `settings` over the defaults for package `name` at
    /// `version`.
    pub(crate) fn resolve(
        name: &str,
        version: &str,
        settings: Option<&IosSettings>,
        flags: &IosFlags,
    ) -> Result<Self> {
        let settings = settings.cloned().unwrap_or_default();
        let bundle_id = flags
            .bundle_id
            .clone()
            .or(settings.bundle_id)
            .unwrap_or_else(|| default_bundle_id(name));
        check_bundle_id(&bundle_id)?;
        let label = flags
            .label
            .clone()
            .or(settings.label)
            .unwrap_or_else(|| name.to_string());
        if label.trim().is_empty() {
            bail!("the label may not be empty");
        }
        let orientation = match flags
            .orientation
            .as_deref()
            .or(settings.orientation.as_deref())
        {
            Some(value) => Orientation::parse(value)?,
            None => Orientation::Landscape,
        };
        let build_number = flags
            .build_number
            .or(settings.build_number)
            .unwrap_or(DEFAULT_BUILD_NUMBER);
        Ok(Self {
            bundle_id,
            label,
            orientation,
            version: short_version(version),
            build_number,
            local_network: settings.local_network,
        })
    }
}

/// `dev.retrogameengine.<package>`, with `_` turned into `-`, which bundle
/// identifiers do not allow.
fn default_bundle_id(name: &str) -> String {
    format!("{DEFAULT_BUNDLE_ID_PREFIX}.{}", name.replace('_', "-"))
}

/// A bundle identifier is dot-separated parts of ASCII letters, digits and
/// `-`.
fn check_bundle_id(id: &str) -> Result<()> {
    let valid = id.split('.').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
    });
    if !valid {
        bail!("bundle identifier {id:?}: use dot-separated parts of letters, digits and `-`, as in com.example.game");
    }
    Ok(())
}

/// `1.2.3-beta.1+build` → `1.2.3`: Apple's version string is up to three
/// dot-separated integers, so a pre-release or build suffix is dropped.
fn short_version(version: &str) -> String {
    version
        .split(['-', '+'])
        .next()
        .unwrap_or(version)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_package() {
        let app = AppSettings::resolve("my_game", "0.4.2", None, &IosFlags::default()).unwrap();
        assert_eq!(
            app,
            AppSettings {
                bundle_id: "dev.retrogameengine.my-game".into(),
                label: "my_game".into(),
                orientation: Orientation::Landscape,
                version: "0.4.2".into(),
                build_number: 1,
                local_network: None,
            }
        );
    }

    #[test]
    fn flags_replace_settings() {
        let settings = IosSettings {
            bundle_id: Some("com.example.game".into()),
            label: Some("Game".into()),
            orientation: Some("portrait".into()),
            build_number: Some(7),
            local_network: Some("Finds the other player".into()),
            entitlements: None,
            unknown: BTreeMap::new(),
        };
        let app = AppSettings::resolve(
            "game",
            "1.0.0-beta.2+abc",
            Some(&settings),
            &IosFlags::default(),
        )
        .unwrap();
        assert_eq!(app.bundle_id, "com.example.game");
        assert_eq!(app.label, "Game");
        assert_eq!(app.orientation, Orientation::Portrait);
        assert_eq!((app.version.as_str(), app.build_number), ("1.0.0", 7));
        let flags = IosFlags {
            bundle_id: Some("org.example.other".into()),
            label: Some("Other".into()),
            orientation: Some("landscape".into()),
            build_number: Some(9),
        };
        let app = AppSettings::resolve("game", "1.0.0", Some(&settings), &flags).unwrap();
        assert_eq!(app.bundle_id, "org.example.other");
        assert_eq!(app.label, "Other");
        assert_eq!(app.orientation, Orientation::Landscape);
        assert_eq!(app.build_number, 9);
    }

    #[test]
    fn orientations_map_to_uikit_values() {
        assert_eq!(
            Orientation::Landscape.plist_values(),
            [
                "UIInterfaceOrientationLandscapeLeft",
                "UIInterfaceOrientationLandscapeRight"
            ]
        );
        assert_eq!(
            Orientation::Portrait.plist_values(),
            ["UIInterfaceOrientationPortrait"]
        );
        let flags = IosFlags {
            orientation: Some("sideways".into()),
            ..IosFlags::default()
        };
        assert!(AppSettings::resolve("game", "1.0.0", None, &flags).is_err());
    }

    #[test]
    fn bundle_identifiers_are_checked() {
        for wrong in ["", "com..game", "com.game.", "com.my_game", "com.gäme"] {
            let flags = IosFlags {
                bundle_id: Some(wrong.into()),
                ..IosFlags::default()
            };
            assert!(
                AppSettings::resolve("game", "1.0.0", None, &flags).is_err(),
                "{wrong}"
            );
        }
    }
}
