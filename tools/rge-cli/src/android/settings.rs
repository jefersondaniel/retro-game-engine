//! What an APK is: `[package.metadata.rge.android]`, the `cargo rge apk`
//! flags over it, and the defaults (ADR 0103).
//!
//! [`AndroidSettings`] is the manifest table as written; [`ApkSettings`] is
//! the checked result [`ApkSettings::resolve`] builds from it, the flags and
//! the package. Flags replace a setting, lists included (`--target`,
//! `--no-compress`), as `--assets` replaces `assets`. Writing the manifest
//! from the result is `manifest.rs`; the launcher icon is `icon.rs`'s.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::Deserialize;

use super::target::AndroidTarget;

/// The application id prefix when the game sets none. It is a placeholder
/// for development builds: a game that is shared should set its own.
pub(crate) const DEFAULT_APP_ID_PREFIX: &str = "dev.retrogameengine";
/// The activity orientation when the game sets none.
const DEFAULT_ORIENTATION: &str = "sensorLandscape";
/// `android:versionCode` when the game sets none.
const DEFAULT_VERSION_CODE: u32 = 1;
/// The largest version code Google Play accepts.
const MAX_VERSION_CODE: u32 = 2_100_000_000;

/// The values `android:screenOrientation` takes.
const ORIENTATIONS: [&str; 16] = [
    "unspecified",
    "behind",
    "landscape",
    "portrait",
    "reverseLandscape",
    "reversePortrait",
    "sensorLandscape",
    "sensorPortrait",
    "userLandscape",
    "userPortrait",
    "sensor",
    "fullSensor",
    "nosensor",
    "user",
    "fullUser",
    "locked",
];

/// `[package.metadata.rge.android]`.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct AndroidSettings {
    /// The application id (`package` in the manifest).
    pub(crate) app_id: Option<String>,
    /// The launcher label.
    pub(crate) label: Option<String>,
    /// `android:screenOrientation`.
    pub(crate) orientation: Option<String>,
    /// Rust targets, one per ABI.
    pub(crate) targets: Option<Vec<String>>,
    /// Asset file endings stored uncompressed (ADR 0048).
    pub(crate) no_compress: Option<Vec<String>>,
    /// `android:versionCode`, an integer the game raises per release.
    pub(crate) version_code: Option<u32>,
    /// What the app may do (`uses-permission`), by full name.
    pub(crate) permissions: Option<Vec<String>>,
    /// The launcher icon, a PNG relative to the manifest's folder; it and
    /// the next two are resolved by `icon.rs`.
    pub(crate) icon: Option<String>,
    /// The adaptive icon's foreground, a PNG relative to the same folder.
    pub(crate) icon_foreground: Option<String>,
    /// The adaptive icon's background, `#RRGGBB`.
    pub(crate) icon_background: Option<String>,
    /// Keys this version does not know, reported once.
    #[serde(flatten)]
    pub(crate) unknown: BTreeMap<String, serde_json::Value>,
}

/// The `cargo rge apk` flags that override [`AndroidSettings`].
#[derive(Debug, Default, Clone)]
pub(crate) struct ApkFlags {
    pub(crate) app_id: Option<String>,
    pub(crate) label: Option<String>,
    pub(crate) orientation: Option<String>,
    pub(crate) targets: Vec<String>,
    pub(crate) no_compress: Vec<String>,
    pub(crate) version_code: Option<u32>,
}

/// The checked settings of one APK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApkSettings {
    pub(crate) app_id: String,
    /// Whether the id is the placeholder default.
    pub(crate) app_id_is_default: bool,
    pub(crate) label: String,
    pub(crate) orientation: String,
    pub(crate) targets: Vec<AndroidTarget>,
    pub(crate) no_compress: Vec<String>,
    pub(crate) version_code: u32,
    pub(crate) permissions: Vec<String>,
    /// `android:versionName`: the package version.
    pub(crate) version_name: String,
}

impl ApkSettings {
    /// Flags over the manifest's settings over the defaults, for the package
    /// `package` at `version`.
    pub(crate) fn resolve(
        package: &str,
        version: &str,
        manifest: Option<&AndroidSettings>,
        flags: &ApkFlags,
    ) -> Result<Self> {
        let manifest = manifest.cloned().unwrap_or_default();
        let (app_id, app_id_is_default) = match flags.app_id.clone().or(manifest.app_id) {
            Some(id) => (id, false),
            None => (default_app_id(package)?, true),
        };
        check_app_id(&app_id)?;
        let orientation = flags
            .orientation
            .clone()
            .or(manifest.orientation)
            .unwrap_or_else(|| DEFAULT_ORIENTATION.to_string());
        if !ORIENTATIONS.contains(&orientation.as_str()) {
            bail!(
                "orientation {orientation:?} is not an android:screenOrientation value; use one of: {}",
                ORIENTATIONS.join(", ")
            );
        }
        let triples = if flags.targets.is_empty() {
            manifest.targets.unwrap_or_else(|| {
                AndroidTarget::DEFAULTS
                    .map(|target| target.triple().to_string())
                    .to_vec()
            })
        } else {
            flags.targets.clone()
        };
        let targets = AndroidTarget::parse_list(&triples)?;
        let no_compress = if flags.no_compress.is_empty() {
            manifest.no_compress.unwrap_or_default()
        } else {
            flags.no_compress.clone()
        };
        for ending in &no_compress {
            if ending.trim_start_matches('.').is_empty() {
                bail!("no-compress needs a file ending such as `pak`, not {ending:?}");
            }
        }
        let version_code = flags
            .version_code
            .or(manifest.version_code)
            .unwrap_or(DEFAULT_VERSION_CODE);
        if !(1..=MAX_VERSION_CODE).contains(&version_code) {
            bail!("version-code must be between 1 and {MAX_VERSION_CODE}, not {version_code}");
        }
        let permissions = manifest.permissions.unwrap_or_default();
        for name in &permissions {
            // Android ignores a name it does not know, so a short one would go unnoticed.
            if check_app_id(name).is_err() {
                bail!(
                    "permission {name:?} needs its full name, such as android.permission.INTERNET"
                );
            }
        }
        Ok(Self {
            app_id,
            app_id_is_default,
            label: flags
                .label
                .clone()
                .or(manifest.label)
                .unwrap_or_else(|| package.to_string()),
            orientation,
            targets,
            no_compress,
            version_code,
            permissions,
            version_name: version.to_string(),
        })
    }
}

/// `dev.retrogameengine.<package>`, with `-` as `_`.
fn default_app_id(package: &str) -> Result<String> {
    let id = format!("{DEFAULT_APP_ID_PREFIX}.{}", package.replace('-', "_"));
    if check_app_id(&id).is_err() {
        bail!("the package name {package:?} makes no application id; set app-id in [package.metadata.rge.android] or pass --app-id");
    }
    Ok(id)
}

/// Android's rule for an application id: two or more `.`-separated parts,
/// each a letter followed by letters, digits or `_`.
fn check_app_id(id: &str) -> Result<()> {
    let parts: Vec<&str> = id.split('.').collect();
    let valid_part = |part: &&str| {
        let mut characters = part.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    };
    if parts.len() < 2 || !parts.iter().all(valid_part) {
        bail!(
            "application id {id:?} is not valid: it needs two or more parts separated by `.`, each starting with a letter and holding only letters, digits and `_` (for example com.example.my_game)"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(manifest: Option<&AndroidSettings>, flags: &ApkFlags) -> Result<ApkSettings> {
        ApkSettings::resolve("my-game", "1.2.3-beta.1", manifest, flags)
    }

    #[test]
    fn permissions_go_by_their_full_name() {
        let asks = |name: &str| {
            let manifest = AndroidSettings {
                permissions: Some(vec![name.into()]),
                ..AndroidSettings::default()
            };
            resolve(Some(&manifest), &ApkFlags::default()).map(|settings| settings.permissions)
        };
        let internet = "android.permission.INTERNET";
        assert_eq!(asks(internet).unwrap(), [internet]);
        assert!(asks("INTERNET").is_err());
    }

    #[test]
    fn defaults_follow_the_package() {
        let settings = resolve(None, &ApkFlags::default()).unwrap();
        assert_eq!(settings.app_id, "dev.retrogameengine.my_game");
        assert!(settings.app_id_is_default);
        assert_eq!(settings.label, "my-game");
        assert_eq!(settings.orientation, "sensorLandscape");
        assert_eq!(
            settings.targets,
            [AndroidTarget::Thumbv7Neon, AndroidTarget::Aarch64]
        );
        assert!(settings.no_compress.is_empty());
        // The code is an integer of its own, never derived from semver.
        assert_eq!(settings.version_code, 1);
        assert_eq!(settings.version_name, "1.2.3-beta.1");
    }

    #[test]
    fn flags_replace_the_manifest_lists_included() {
        let manifest = AndroidSettings {
            app_id: Some("com.example.game".into()),
            label: Some("Game".into()),
            orientation: Some("portrait".into()),
            targets: Some(vec!["aarch64-linux-android".into()]),
            no_compress: Some(vec!["pak".into(), "ogg".into()]),
            version_code: Some(7),
            ..AndroidSettings::default()
        };
        let from_manifest = resolve(Some(&manifest), &ApkFlags::default()).unwrap();
        assert_eq!(from_manifest.app_id, "com.example.game");
        assert!(!from_manifest.app_id_is_default);
        assert_eq!(from_manifest.targets, [AndroidTarget::Aarch64]);
        assert_eq!(from_manifest.no_compress, ["pak", "ogg"]);
        assert_eq!(from_manifest.version_code, 7);

        let flags = ApkFlags {
            app_id: Some("org.other.app".into()),
            label: Some("Other".into()),
            orientation: Some("sensorPortrait".into()),
            targets: vec![
                "thumbv7neon-linux-androideabi".into(),
                "aarch64-linux-android".into(),
            ],
            no_compress: vec!["bin".into()],
            version_code: Some(9),
        };
        let from_flags = resolve(Some(&manifest), &flags).unwrap();
        assert_eq!(from_flags.app_id, "org.other.app");
        assert_eq!(from_flags.label, "Other");
        assert_eq!(from_flags.orientation, "sensorPortrait");
        assert_eq!(from_flags.targets.len(), 2);
        assert_eq!(from_flags.no_compress, ["bin"]);
        assert_eq!(from_flags.version_code, 9);
    }

    #[test]
    fn bad_values_are_refused_before_building() {
        let with = |flags: ApkFlags| resolve(None, &flags).unwrap_err().to_string();
        for id in ["game", "com..game", "com.1game", "com.my-game", ".com.game"] {
            let error = with(ApkFlags {
                app_id: Some(id.into()),
                ..ApkFlags::default()
            });
            assert!(error.contains("not valid"), "{id}: {error}");
        }
        assert!(with(ApkFlags {
            orientation: Some("sideways".into()),
            ..ApkFlags::default()
        })
        .contains("screenOrientation"));
        assert!(with(ApkFlags {
            version_code: Some(0),
            ..ApkFlags::default()
        })
        .contains("version-code"));
        assert!(with(ApkFlags {
            no_compress: vec![".".into()],
            ..ApkFlags::default()
        })
        .contains("file ending"));
        assert!(
            ApkSettings::resolve("1up", "0.1.0", None, &ApkFlags::default())
                .unwrap_err()
                .to_string()
                .contains("--app-id")
        );
    }
}
