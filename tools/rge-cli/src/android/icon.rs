//! The launcher icon of an APK: `icon`, `icon-foreground` and
//! `icon-background` in `[package.metadata.rge.android]`, or the flags of
//! the same names (ADR 0104).
//!
//! [`AppIcon::resolve`] checks them before anything is built.
//! [`AppIcon::write_resources`] lays them out as an Android resource folder
//! for `aapt2 compile` (`package.rs`), where `manifest.rs` names the result
//! [`RESOURCE`]:
//!
//! - `icon`, one PNG, is the whole icon on Android 7 and older. It is stored
//!   for the densest screens, and Android scales it down for the others;
//! - `icon-foreground` over the color `icon-background` is the adaptive icon
//!   of Android 8 (API 26) and newer, which each launcher cuts to its own
//!   shape. Without them those versions shrink `icon` onto a white shape.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::settings::AndroidSettings;

/// How the manifest names the icon.
pub(crate) const RESOURCE: &str = "@mipmap/ic_launcher";

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The flags that replace the manifest's icon settings.
#[derive(Debug, Default, Clone)]
pub(crate) struct IconFlags {
    pub(crate) icon: Option<PathBuf>,
    pub(crate) foreground: Option<PathBuf>,
    pub(crate) background: Option<String>,
}

/// The checked icon of one APK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppIcon {
    image: PathBuf,
    adaptive: Option<Adaptive>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Adaptive {
    foreground: PathBuf,
    /// `#RRGGBB`.
    background: String,
}

impl AppIcon {
    /// The flags' icon, else the manifest's with its paths under
    /// `manifest_dir`, else none. Any icon flag replaces all three settings:
    /// a new `icon` beside the old foreground would be two different icons.
    pub(crate) fn resolve(
        manifest_dir: &Path,
        manifest: Option<&AndroidSettings>,
        flags: &IconFlags,
    ) -> Result<Option<Self>> {
        let from_flags =
            flags.icon.is_some() || flags.foreground.is_some() || flags.background.is_some();
        let chosen = if from_flags {
            flags.clone()
        } else {
            let settings = manifest.cloned().unwrap_or_default();
            IconFlags {
                icon: settings.icon.map(|path| manifest_dir.join(path)),
                foreground: settings.icon_foreground.map(|path| manifest_dir.join(path)),
                background: settings.icon_background,
            }
        };
        let adaptive = match (chosen.foreground, chosen.background) {
            (Some(foreground), Some(background)) => Some(Adaptive {
                foreground,
                background,
            }),
            (None, None) => None,
            _ => bail!("icon-foreground and icon-background go together: Android 8 and newer draw the one over the other"),
        };
        let Some(image) = chosen.icon else {
            if adaptive.is_some() {
                bail!("icon-foreground needs icon too: Android 7 and older show that one");
            }
            return Ok(None);
        };
        check_square_png("icon", &image)?;
        if let Some(adaptive) = &adaptive {
            check_square_png("icon-foreground", &adaptive.foreground)?;
            check_color(&adaptive.background)?;
        }
        Ok(Some(Self { image, adaptive }))
    }

    /// Writes the icon under `folder` as Android resources.
    pub(crate) fn write_resources(&self, folder: &Path) -> Result<()> {
        copy(&self.image, &folder.join("mipmap-xxxhdpi/ic_launcher.png"))?;
        let Some(adaptive) = &self.adaptive else {
            return Ok(());
        };
        copy(
            &adaptive.foreground,
            &folder.join("mipmap-xxxhdpi/ic_launcher_foreground.png"),
        )?;
        write(
            &folder.join("values/ic_launcher.xml"),
            &format!(
                r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">{}</color>
</resources>
"#,
                adaptive.background
            ),
        )?;
        write(
            &folder.join("mipmap-anydpi-v26/ic_launcher.xml"),
            r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
</adaptive-icon>
"#,
        )
    }
}

/// aapt2 would refuse other files too, but only after the build, and
/// Android stretches a picture that is not square.
fn check_square_png(setting: &str, path: &Path) -> Result<()> {
    let bytes = fs::read(path).with_context(|| format!("reading {setting} {}", path.display()))?;
    // The signature, then the first chunk: its length, `IHDR`, the width
    // and the height.
    let size = bytes
        .strip_prefix(PNG_SIGNATURE)
        .and_then(|chunk| chunk.get(4..16))
        .and_then(|header| header.strip_prefix(b"IHDR"))
        .map(|size| size.split_at(4));
    let Some((width, height)) = size else {
        bail!("{setting} {} is not a PNG image", path.display());
    };
    if width != height {
        bail!("{setting} {} is not square", path.display());
    }
    Ok(())
}

fn check_color(color: &str) -> Result<()> {
    let digits = color.strip_prefix('#').unwrap_or_default();
    if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        bail!("icon-background {color:?} is not a color such as #1e2933");
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    let bytes = fs::read(from).with_context(|| format!("reading {}", from.display()))?;
    write_bytes(to, &bytes)
}

fn write(path: &Path, text: &str) -> Result<()> {
    write_bytes(path, text.as_bytes())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    }
    fs::write(path, bytes).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cxx-game")
    }

    fn settings(
        icon: Option<&str>,
        foreground: Option<&str>,
        background: Option<&str>,
    ) -> AndroidSettings {
        AndroidSettings {
            icon: icon.map(Into::into),
            icon_foreground: foreground.map(Into::into),
            icon_background: background.map(Into::into),
            ..AndroidSettings::default()
        }
    }

    fn resolve(settings: &AndroidSettings) -> Result<Option<AppIcon>> {
        AppIcon::resolve(&fixture(), Some(settings), &IconFlags::default())
    }

    const ICON: Option<&str> = Some("icons/icon.png");
    const FOREGROUND: Option<&str> = Some("icons/foreground.png");
    const BACKGROUND: Option<&str> = Some("#1e2933");

    #[test]
    fn paths_are_the_manifests_and_no_setting_is_no_icon() {
        assert_eq!(resolve(&AndroidSettings::default()).unwrap(), None);
        let icon = resolve(&settings(ICON, FOREGROUND, BACKGROUND))
            .unwrap()
            .unwrap();
        assert_eq!(icon.image, fixture().join("icons/icon.png"));
        assert_eq!(icon.adaptive.unwrap().background, "#1e2933");
    }

    #[test]
    fn one_icon_flag_replaces_all_the_settings() {
        let flags = IconFlags {
            icon: Some(fixture().join("icons/foreground.png")),
            ..IconFlags::default()
        };
        let icon = AppIcon::resolve(
            &fixture(),
            Some(&settings(ICON, FOREGROUND, BACKGROUND)),
            &flags,
        )
        .unwrap()
        .unwrap();
        assert_eq!(icon.image, fixture().join("icons/foreground.png"));
        assert_eq!(icon.adaptive, None);
    }

    #[test]
    fn settings_that_make_no_icon_are_refused() {
        for (settings, reason) in [
            (settings(ICON, FOREGROUND, None), "go together"),
            (settings(ICON, None, BACKGROUND), "go together"),
            (settings(None, FOREGROUND, BACKGROUND), "needs icon too"),
            (settings(Some("missing.png"), None, None), "missing.png"),
            (settings(Some("Cargo.toml"), None, None), "not a PNG"),
            (settings(ICON, FOREGROUND, Some("blue")), "not a color"),
            (settings(ICON, FOREGROUND, Some("#1e29")), "not a color"),
        ] {
            let error = resolve(&settings).unwrap_err().to_string();
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn a_picture_that_is_not_square_is_refused() {
        let folder = TestDir::new("icon-shape");
        let mut bytes = PNG_SIGNATURE.to_vec();
        bytes.extend([0, 0, 0, 13]);
        bytes.extend(b"IHDR");
        bytes.extend([0, 0, 0, 192, 0, 0, 0, 96]);
        let error = check_square_png("icon", &folder.write("wide.png", &bytes)).unwrap_err();
        assert!(error.to_string().contains("not square"));
    }

    #[test]
    fn the_adaptive_icon_is_for_the_versions_that_know_it() {
        let folder = TestDir::new("icon-resources");
        let icon = resolve(&settings(ICON, FOREGROUND, BACKGROUND))
            .unwrap()
            .unwrap();
        icon.write_resources(folder.path()).unwrap();
        let read = |path: &str| fs::read_to_string(folder.path().join(path)).unwrap();
        let adaptive = read("mipmap-anydpi-v26/ic_launcher.xml");
        let colors = read("values/ic_launcher.xml");
        let images = ["ic_launcher.png", "ic_launcher_foreground.png"]
            .map(|name| folder.path().join("mipmap-xxxhdpi").join(name).is_file());
        assert!(adaptive.contains("@mipmap/ic_launcher_foreground"));
        assert!(colors.contains(r##"name="ic_launcher_background">#1e2933<"##));
        assert_eq!(images, [true, true]);
    }
}
