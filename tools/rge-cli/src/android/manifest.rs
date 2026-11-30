//! `AndroidManifest.xml` for a game's APK (ADR 0024, ADR 0031).
//!
//! The app is a `NativeActivity` with no Java code (`hasCode="false"`): the
//! activity loads `lib<name>.so`, named by `android.app.lib_name`, and
//! `engine::run!` provides its `android_main`. `minSdkVersion` is API 22
//! (Android 5.1). Libraries are extracted at install (`extractNativeLibs`),
//! which API 22 needs for compressed ones. `configChanges` keeps the
//! activity, and with it the GL context, alive across rotation, keyboard and
//! density changes; winit reports them as resizes. GLES 2.0 is required, the
//! renderer's baseline. The settings come from `settings.rs`.

use super::ndk_env::MIN_API;
use super::settings::ApkSettings;

/// The changes the activity handles itself instead of being recreated.
const CONFIG_CHANGES: &str = "orientation|screenSize|screenLayout|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|density";

/// The activity every APK starts, from the platform.
pub(crate) const ACTIVITY: &str = "android.app.NativeActivity";

/// The manifest for `settings`, loading `lib<lib_name>.so`, targeting
/// `target_api`.
pub(crate) fn render(settings: &ApkSettings, lib_name: &str, target_api: u32) -> String {
    let app_id = escape(&settings.app_id);
    let version_code = settings.version_code;
    let version_name = escape(&settings.version_name);
    let label = escape(&literal(&settings.label));
    let orientation = escape(&settings.orientation);
    let lib_name = escape(lib_name);
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{app_id}"
    android:versionCode="{version_code}"
    android:versionName="{version_name}">
    <uses-sdk android:minSdkVersion="{MIN_API}" android:targetSdkVersion="{target_api}" />
    <uses-feature android:glEsVersion="0x00020000" android:required="true" />
    <application
        android:label="{label}"
        android:hasCode="false"
        android:extractNativeLibs="true"
        android:theme="@android:style/Theme.NoTitleBar.Fullscreen">
        <activity
            android:name="{ACTIVITY}"
            android:exported="true"
            android:screenOrientation="{orientation}"
            android:configChanges="{CONFIG_CHANGES}">
            <meta-data android:name="android.app.lib_name" android:value="{lib_name}" />
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#
    )
}

/// Refuses a library name aapt2 would not keep as text: it compiles
/// `android:value` as a boolean (`true`, `false`, any case), an integer
/// (`2048`, `0x10`) or a float (`1e5`) when it reads as one, and
/// NativeActivity then loads `libmain.so` instead. Checked with aapt2 36:
/// quoting keeps the quotes in the value and escapes are decoded before the
/// type is chosen, so no spelling keeps such a name a string; `12abc`,
/// `nan` and `inf` stay strings. Rust library names hold only letters,
/// digits and `_`, so `@…` and `?…` cannot occur.
pub(crate) fn check_lib_name(name: &str) -> anyhow::Result<()> {
    let boolean = name.eq_ignore_ascii_case("true") || name.eq_ignore_ascii_case("false");
    let hex = name
        .strip_prefix("0x")
        .or_else(|| name.strip_prefix("0X"))
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_hexdigit()));
    let number = name.starts_with(|c: char| c.is_ascii_digit()) && name.parse::<f64>().is_ok();
    if boolean || hex || number {
        anyhow::bail!(
            "the game library is named `{name}`, which the Android manifest would read as a {}, not a name; give [lib] another name",
            if boolean { "boolean" } else { "number" }
        );
    }
    Ok(())
}

/// A label aapt2 reads as text: a leading `@` or `?` would name a
/// resource, so it is escaped.
fn literal(label: &str) -> String {
    if label.starts_with(['@', '?']) {
        format!("\\{label}")
    } else {
        label.to_string()
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::settings::{ApkFlags, ApkSettings};

    #[test]
    fn the_manifest_names_the_library_and_the_settings() {
        let mut settings =
            ApkSettings::resolve("my-game", "0.3.0", None, &ApkFlags::default()).unwrap();
        settings.version_code = 12;
        settings.label = "Tom & Jerry's \"Game\"".into();
        let manifest = render(&settings, "runtime", 35);
        for expected in [
            r#"package="dev.retrogameengine.my_game""#,
            r#"android:versionCode="12""#,
            r#"android:versionName="0.3.0""#,
            r#"android:minSdkVersion="22" android:targetSdkVersion="35""#,
            r#"android:glEsVersion="0x00020000""#,
            r#"android:hasCode="false""#,
            r#"android:extractNativeLibs="true""#,
            r#"android:name="android.app.NativeActivity""#,
            r#"android:screenOrientation="sensorLandscape""#,
            r#"android:name="android.app.lib_name" android:value="runtime""#,
            r#"android:label="Tom &amp; Jerry&apos;s &quot;Game&quot;""#,
            "density\"",
        ] {
            assert!(manifest.contains(expected), "{expected}\n{manifest}");
        }
        assert!(check_lib_name("runtime").is_ok());
        assert!(check_lib_name("true_game").is_ok());
        for name in ["12abc", "9_game", "nan", "inf", "x1"] {
            assert!(check_lib_name(name).is_ok(), "{name}");
        }
        for name in [
            "true", "False", "TRUE", "2048", "0x10", "0XFF", "1e5", "007",
        ] {
            assert!(check_lib_name(name).is_err(), "{name}");
        }
        settings.label = "@string/name".into();
        assert!(render(&settings, "runtime", 35).contains(r#"android:label="\@string/name""#));
    }
}
