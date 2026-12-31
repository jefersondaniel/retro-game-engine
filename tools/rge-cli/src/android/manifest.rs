//! `AndroidManifest.xml` for a game's APK (ADR 0024, ADR 0031).
//!
//! The app is a `NativeActivity` with no Java code (`hasCode="false"`): the
//! activity loads `lib<name>.so`, named by `android.app.lib_name`, and
//! `engine::run!` provides its `android_main`. `minSdkVersion` is API 22
//! (Android 5.1). Libraries are extracted at install (`extractNativeLibs`),
//! which API 22 needs for compressed ones. `configChanges` keeps the
//! activity, and with it the GL context, alive across rotation, keyboard and
//! density changes; winit reports them as resizes. GLES 2.0 is required, the
//! renderer's baseline. The settings come from `settings.rs`; an app with
//! no icon of its own gets Android's default one.

use super::ndk_env::MIN_API;
use super::settings::ApkSettings;

/// The changes the activity handles itself instead of being recreated.
const CONFIG_CHANGES: &str = "orientation|screenSize|screenLayout|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|density";

/// The activity every APK starts, from the platform.
pub(crate) const ACTIVITY: &str = "android.app.NativeActivity";

/// The manifest for `settings`, loading `lib<lib_name>.so`, targeting
/// `target_api`. `icon` names the launcher icon's resource, if the app has
/// one.
pub(crate) fn render(
    settings: &ApkSettings,
    lib_name: &str,
    target_api: u32,
    icon: Option<&str>,
) -> String {
    let icon = icon
        .map(|resource| format!("\n        android:icon=\"{resource}\""))
        .unwrap_or_default();
    let app_id = escape(&settings.app_id);
    let version_code = settings.version_code;
    let version_name = escape(&settings.version_name);
    let label = escape(&literal(&settings.label));
    let orientation = escape(&settings.orientation);
    let lib_name = escape(lib_name);
    let permissions: String = settings
        .permissions
        .iter()
        .map(|name| {
            format!(
                "\n    <uses-permission android:name=\"{}\" />",
                escape(name)
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{app_id}"
    android:versionCode="{version_code}"
    android:versionName="{version_name}">
    <uses-sdk android:minSdkVersion="{MIN_API}" android:targetSdkVersion="{target_api}" />
    <uses-feature android:glEsVersion="0x00020000" android:required="true" />{permissions}
    <application
        android:label="{label}"{icon}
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
        let manifest = render(&settings, "runtime", 35, None);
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
        assert!(!manifest.contains("android:icon"));
        assert!(!manifest.contains("uses-permission"));
        settings.permissions = vec!["android.permission.INTERNET".into()];
        assert!(render(&settings, "runtime", 35, None)
            .contains(r#"<uses-permission android:name="android.permission.INTERNET" />"#));
        assert!(
            render(&settings, "runtime", 35, Some("@mipmap/ic_launcher"))
                .contains(r#"android:icon="@mipmap/ic_launcher""#)
        );
        settings.label = "@string/name".into();
        assert!(render(&settings, "runtime", 35, None).contains(r#"android:label="\@string/name""#));
    }
}
