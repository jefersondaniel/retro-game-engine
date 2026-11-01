#!/usr/bin/env bash
# Package one game crate as an iOS app and run it in the Simulator (ADR 0027).
#
#   scripts/ios/build_app.sh -p bouncing-sprite --assets examples/assets --run
#
# Runs on macOS with Xcode. The app is the game's own `main` binary (built with
# `--features native`; `engine::run!` starts the iOS host) plus an Info.plist.
# Each `--assets DIR` is copied into the bundle at the same workspace-relative
# path, so asset paths resolve unchanged. Simulator builds are signed ad hoc
# and need no Apple account. Physical devices (`--device`) need a signing
# identity and a provisioning profile from your team; the profile is embedded
# and its entitlements are signed into the app. `--device --run` installs and
# launches over USB with ios-deploy (any iOS version; `brew install
# ios-deploy`), or with `xcrun devicectl` on iOS 17 and newer when ios-deploy
# is missing. Signing reads the login keychain, so run device builds from a
# Terminal in the Mac's desktop session; over SSH, codesign fails with
# errSecInternalComponent. See docs/content/advanced/ios.md.
#
# The deployment target is iOS 15.0 so the app also runs on an iPhone 8
# (iOS 16.7).
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: scripts/ios/build_app.sh -p CRATE [options]

  -p, --package CRATE     game crate to package (required)
  --assets DIR            workspace-relative asset directory to bundle (repeatable)
  --release               build with the release profile
  --bundle-id ID          bundle identifier (default dev.retrogameengine.<crate>)
  --label TEXT            home-screen name (default: the crate name)
  --orientation VALUE     landscape (default) or portrait
  --simulator NAME        Simulator device name (default "iPhone 17")
  --device                build for a physical device (aarch64-apple-ios) and
                          sign with IOS_SIGN_IDENTITY and
                          IOS_PROVISIONING_PROFILE
  --out DIR               output directory (default target/ios)
  --run                   install and launch the app: in the Simulator, or with
                          --device on the connected device (ios-deploy, or
                          devicectl with IOS_DEVICE on iOS 17 and newer)
USAGE
}

package=""
assets=()
profile="debug"
bundle_id=""
label=""
orientation="landscape"
simulator="iPhone 17"
device=0
out="target/ios"
run=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    -p|--package) package="$2"; shift 2 ;;
    --assets) assets+=("$2"); shift 2 ;;
    --release) profile="release"; shift ;;
    --bundle-id) bundle_id="$2"; shift 2 ;;
    --label) label="$2"; shift 2 ;;
    --orientation) orientation="$2"; shift 2 ;;
    --simulator) simulator="$2"; shift 2 ;;
    --device) device=1; shift ;;
    --out) out="$2"; shift 2 ;;
    --run) run=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [[ -z "$package" ]]; then
  usage >&2
  exit 2
fi
if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "iOS apps are built on macOS with Xcode." >&2
  exit 1
fi
if [[ "$device" -eq 1 && "$run" -eq 1 ]] \
  && [[ -z "${IOS_SIGN_IDENTITY:-}" || -z "${IOS_PROVISIONING_PROFILE:-}" ]]; then
  echo "--device --run needs a signed app: set IOS_SIGN_IDENTITY and IOS_PROVISIONING_PROFILE." >&2
  exit 2
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

bundle_id="${bundle_id:-dev.retrogameengine.${package//-/_}}"
bundle_id="${bundle_id//_/-}"
label="${label:-$package}"
case "$orientation" in
  landscape) orientations="<string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string>" ;;
  portrait) orientations="<string>UIInterfaceOrientationPortrait</string>" ;;
  *) echo "--orientation must be landscape or portrait" >&2; exit 2 ;;
esac
if [[ "$device" -eq 1 ]]; then
  target="aarch64-apple-ios"
  platform="iPhoneOS"
else
  target="aarch64-apple-ios-sim"
  platform="iPhoneSimulator"
fi

cargo_profile_args=()
if [[ "$profile" == "release" ]]; then
  cargo_profile_args=(--release)
fi
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build --target "$target" -p "$package" \
  --features native --bin "$package" ${cargo_profile_args[@]+"${cargo_profile_args[@]}"}

app="$out/$package.app"
rm -rf "$app"
mkdir -p "$app"
cp "target/$target/$profile/$package" "$app/$package"

for dir in ${assets[@]+"${assets[@]}"}; do
  dir="${dir%/}"
  if [[ ! -d "$dir" || "$dir" == /* || "$dir" == *..* ]]; then
    echo "--assets must name a workspace-relative directory: $dir" >&2
    exit 2
  fi
  mkdir -p "$app/$(dirname "$dir")"
  cp -R "$dir" "$app/$dir"
done

# UILaunchScreen keeps iOS from running the app in its legacy small-screen
# compatibility mode; the status bar is hidden from launch on.
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>${bundle_id}</string>
  <key>CFBundleExecutable</key><string>${package}</string>
  <key>CFBundleName</key><string>${label}</string>
  <key>CFBundleDisplayName</key><string>${label}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>UIFileSharingEnabled</key><true/>
  <key>LSSupportsOpeningDocumentsInPlace</key><true/>
  <key>CFBundleSupportedPlatforms</key><array><string>${platform}</string></array>
  <key>MinimumOSVersion</key><string>15.0</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
  <key>UILaunchScreen</key><dict/>
  <key>UIRequiresFullScreen</key><true/>
  <key>UIStatusBarHidden</key><true/>
  <key>UIViewControllerBasedStatusBarAppearance</key><true/>
  <key>UISupportedInterfaceOrientations</key><array>${orientations}</array>
  <key>UISupportedInterfaceOrientations~ipad</key><array>${orientations}</array>
</dict>
</plist>
PLIST

if [[ "$device" -eq 1 ]]; then
  if [[ -z "${IOS_SIGN_IDENTITY:-}" || -z "${IOS_PROVISIONING_PROFILE:-}" ]]; then
    echo "Built $app (unsigned). Set IOS_SIGN_IDENTITY and IOS_PROVISIONING_PROFILE to sign it for a device." >&2
    exit 0
  fi
  # A device installs only apps whose signature carries the profile's
  # entitlements (application identifier and team), with the profile inside.
  cp "$IOS_PROVISIONING_PROFILE" "$app/embedded.mobileprovision"
  entitlements="$out/$package.entitlements.plist"
  security cms -D -i "$IOS_PROVISIONING_PROFILE" > "$out/$package.profile.plist"
  plutil -extract Entitlements xml1 -o "$entitlements" "$out/$package.profile.plist"
  codesign --force --sign "$IOS_SIGN_IDENTITY" --entitlements "$entitlements" "$app"
else
  codesign --force --sign - "$app"
fi
echo "App: $app"

if [[ "$run" -eq 1 && "$device" -eq 1 ]]; then
  if command -v ios-deploy >/dev/null 2>&1; then
    # ios-deploy talks to the device through MobileDevice, which also serves
    # iOS 16 and older; devicectl (CoreDevice) needs iOS 17.
    ios-deploy --bundle "$app" --justlaunch ${IOS_DEVICE:+--id "$IOS_DEVICE"}
  elif [[ -n "${IOS_DEVICE:-}" ]]; then
    xcrun devicectl device install app --device "$IOS_DEVICE" "$app"
    xcrun devicectl device process launch --device "$IOS_DEVICE" "$bundle_id"
  else
    echo "Install ios-deploy (brew install ios-deploy) to run on a device, or on iOS 17" >&2
    echo "and newer set IOS_DEVICE to an identifier from xcrun devicectl list devices." >&2
    exit 2
  fi
elif [[ "$run" -eq 1 ]]; then
  if ! xcrun simctl list devices booted | grep -Fq "$simulator ("; then
    xcrun simctl boot "$simulator"
  fi
  open -a Simulator >/dev/null 2>&1 || true
  xcrun simctl install booted "$app"
  xcrun simctl launch booted "$bundle_id"
  echo "Host reports go to stderr; to see them, relaunch with:"
  echo "  xcrun simctl launch --console --terminate-running-process booted $bundle_id"
fi
