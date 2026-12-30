//! The app's `Info.plist`.
//!
//! The keys are those an app bundle without an Xcode project needs to
//! install and run full screen: `UILaunchScreen` keeps iOS from running the
//! app in its legacy small-screen compatibility mode, the status bar is
//! hidden from launch on (ADR 0027), and file sharing lets the Files app
//! reach the game's documents folder. Values are escaped as XML text.

use super::settings::AppSettings;

/// The minimum iOS version, which is also the deployment target the game is
/// compiled for (`IPHONEOS_DEPLOYMENT_TARGET`): an iPhone 8 runs iOS 16.
pub(crate) const MINIMUM_OS_VERSION: &str = "15.0";
/// [`MINIMUM_OS_VERSION`] as numbers, to compare with simulator runtimes.
pub(crate) const MINIMUM_OS: [u32; 2] = [15, 0];

/// Where the app runs: `CFBundleSupportedPlatforms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Platform {
    Simulator,
    Device,
}

impl Platform {
    /// The Rust target.
    pub(crate) fn rust_target(self) -> &'static str {
        match self {
            Self::Simulator => "aarch64-apple-ios-sim",
            Self::Device => "aarch64-apple-ios",
        }
    }

    fn plist_name(self) -> &'static str {
        match self {
            Self::Simulator => "iPhoneSimulator",
            Self::Device => "iPhoneOS",
        }
    }
}

/// `Info.plist` for `app`, whose executable is `executable`.
pub(crate) fn info_plist(app: &AppSettings, executable: &str, platform: Platform) -> String {
    let orientations: String = app
        .orientation
        .plist_values()
        .iter()
        .map(|value| format!("<string>{value}</string>"))
        .collect();
    let string =
        |key: &str, value: &str| format!("  <key>{key}</key><string>{}</string>\n", escape(value));
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n",
    );
    out += &string("CFBundleIdentifier", &app.bundle_id);
    out += &string("CFBundleExecutable", executable);
    out += &string("CFBundleName", &app.label);
    out += &string("CFBundleDisplayName", &app.label);
    out += &string("CFBundlePackageType", "APPL");
    out += &string("CFBundleVersion", &app.build_number.to_string());
    out += &string("CFBundleShortVersionString", &app.version);
    if let Some(reason) = &app.local_network {
        out += &string("NSLocalNetworkUsageDescription", reason);
    }
    out += "  <key>UIFileSharingEnabled</key><true/>\n";
    out += "  <key>LSSupportsOpeningDocumentsInPlace</key><true/>\n";
    out += &format!(
        "  <key>CFBundleSupportedPlatforms</key><array><string>{}</string></array>\n",
        platform.plist_name()
    );
    out += &string("MinimumOSVersion", MINIMUM_OS_VERSION);
    out += "  <key>LSRequiresIPhoneOS</key><true/>\n";
    out += "  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>\n";
    out += "  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>\n";
    out += "  <key>UILaunchScreen</key><dict/>\n";
    out += "  <key>UIRequiresFullScreen</key><true/>\n";
    out += "  <key>UIStatusBarHidden</key><true/>\n";
    out += "  <key>UIViewControllerBasedStatusBarAppearance</key><true/>\n";
    out += &format!("  <key>UISupportedInterfaceOrientations</key><array>{orientations}</array>\n");
    out += &format!(
        "  <key>UISupportedInterfaceOrientations~ipad</key><array>{orientations}</array>\n"
    );
    out += "</dict>\n</plist>\n";
    out
}

/// `value` as XML character data.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::super::settings::Orientation;
    use super::*;

    fn app(orientation: Orientation) -> AppSettings {
        AppSettings {
            bundle_id: "dev.example.game".into(),
            label: "Tom & Jerry <2>".into(),
            orientation,
            version: "1.2.3".into(),
            build_number: 42,
            local_network: Some("Finds the other player".into()),
        }
    }

    #[test]
    fn the_plist_carries_every_key() {
        let plist = info_plist(
            &app(Orientation::Landscape),
            "game-bin",
            Platform::Simulator,
        );
        for line in [
            "<key>CFBundleIdentifier</key><string>dev.example.game</string>",
            "<key>CFBundleExecutable</key><string>game-bin</string>",
            "<key>CFBundleName</key><string>Tom &amp; Jerry &lt;2&gt;</string>",
            "<key>CFBundleDisplayName</key><string>Tom &amp; Jerry &lt;2&gt;</string>",
            "<key>CFBundlePackageType</key><string>APPL</string>",
            "<key>CFBundleVersion</key><string>42</string>",
            "<key>CFBundleShortVersionString</key><string>1.2.3</string>",
            "<key>NSLocalNetworkUsageDescription</key><string>Finds the other player</string>",
            "<key>UIFileSharingEnabled</key><true/>",
            "<key>LSSupportsOpeningDocumentsInPlace</key><true/>",
            "<key>CFBundleSupportedPlatforms</key><array><string>iPhoneSimulator</string></array>",
            "<key>MinimumOSVersion</key><string>15.0</string>",
            "<key>LSRequiresIPhoneOS</key><true/>",
            "<key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>",
            "<key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>",
            "<key>UILaunchScreen</key><dict/>",
            "<key>UIRequiresFullScreen</key><true/>",
            "<key>UIStatusBarHidden</key><true/>",
            "<key>UIViewControllerBasedStatusBarAppearance</key><true/>",
            "<key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>",
            "<key>UISupportedInterfaceOrientations~ipad</key><array><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>",
        ] {
            assert!(plist.contains(line), "missing {line} in\n{plist}");
        }
        assert_eq!(plist.matches("<key>").count(), 21);
        assert!(plist.starts_with("<?xml") && plist.ends_with("</plist>\n"));
    }

    #[test]
    fn the_minimum_is_written_once() {
        let numbers: Vec<String> = MINIMUM_OS.iter().map(u32::to_string).collect();
        assert_eq!(numbers.join("."), MINIMUM_OS_VERSION);
    }

    #[test]
    fn device_and_portrait_values() {
        let plist = info_plist(&app(Orientation::Portrait), "game", Platform::Device);
        assert!(plist.contains("<array><string>iPhoneOS</string></array>"));
        assert!(plist.contains(
            "<key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationPortrait</string></array>"
        ));
    }
}
