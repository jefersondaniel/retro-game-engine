#!/usr/bin/env bash
# Package one game crate as a debug-signed Android APK (ADR 0024).
#
#   scripts/android/build_apk.sh -p bouncing-sprite --assets examples/assets --install --run
#
# The APK is a NativeActivity app with no Java code: the game's cdylib (built
# with `--features native`) is loaded by the activity and `engine::run!`
# provides `android_main`. Each `--assets DIR` is copied into the APK's
# `assets/DIR`, so the game's workspace-relative asset paths resolve unchanged.
#
# Needs the Android SDK (platform jar, build-tools aapt2/zipalign/apksigner),
# an NDK (see scripts/android/cargo.sh), `rustup target add <target>`, a JDK
# runtime for apksigner/keytool, and `zip`. The asset index is written by the
# workspace's rge-cli, built for this machine. The library is taken from
# CARGO_TARGET_DIR when it is set, otherwise from the workspace's target/.
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: scripts/android/build_apk.sh -p CRATE [options]

  -p, --package CRATE     game crate to package (required)
  --assets DIR            workspace-relative asset directory to bundle (repeatable)
  --no-compress EXT       store assets ending in EXT uncompressed (repeatable), so
                          ranged reads of them seek directly (ADR 0048)
  --target TRIPLE         Rust target (repeatable; default thumbv7neon-linux-androideabi)
                          supported: thumbv7neon-linux-androideabi (32-bit, NEON),
                          aarch64-linux-android (64-bit), and
                          armv7-linux-androideabi (32-bit without NEON, ADR 0089);
                          both 32-bit triples go to lib/armeabi-v7a, so pass one
  --release               build with the release profile
  --app-id ID             Android application id (default dev.retrogameengine.<crate>)
  --label TEXT            launcher label (default: the crate name)
  --orientation VALUE     activity screenOrientation (default sensorLandscape)
  --out PATH              output APK (default target/android/<crate>.apk)
  --install               adb install -r the APK
  --run                   start the activity after installing (implies --install)
USAGE
}

package=""
assets=()
no_compress=()
targets=()
profile="debug"
app_id=""
label=""
orientation="sensorLandscape"
out=""
install=0
run=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    -p|--package) package="$2"; shift 2 ;;
    --assets) assets+=("$2"); shift 2 ;;
    --no-compress) no_compress+=(-0 "$2"); shift 2 ;;
    --target) targets+=("$2"); shift 2 ;;
    --release) profile="release"; shift ;;
    --app-id) app_id="$2"; shift 2 ;;
    --label) label="$2"; shift 2 ;;
    --orientation) orientation="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --install) install=1; shift ;;
    --run) install=1; run=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [[ -z "$package" ]]; then
  usage >&2
  exit 2
fi
if [[ ${#targets[@]} -eq 0 ]]; then
  targets=("thumbv7neon-linux-androideabi")
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

lib_name="${package//-/_}"
app_id="${app_id:-dev.retrogameengine.${lib_name}}"
label="${label:-$package}"
out="${out:-target/android/${package}.apk}"

sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
build_tools="$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | sort -V | tail -n 1 || true)"
platform_jar="$(find "$sdk/platforms" -mindepth 2 -maxdepth 2 -name android.jar 2>/dev/null | sort -V | tail -n 1 || true)"
if [[ -z "$build_tools" || -z "$platform_jar" ]]; then
  echo "Android SDK build-tools or platform not found under $sdk (set ANDROID_HOME)." >&2
  exit 1
fi
target_sdk="$(basename "$(dirname "$platform_jar")")"
target_sdk="${target_sdk#android-}"

cargo_profile_args=()
if [[ "$profile" == "release" ]]; then
  cargo_profile_args=(--release)
fi

staging="target/android/${package}"
rm -rf "$staging"
mkdir -p "$staging/lib" "$staging/assets"

# The ABI directory names the instruction set Android installs from, not the
# Rust triple: both 32-bit triples build `armeabi-v7a` code (ADR 0089).
abi_of() {
  case "$1" in
    thumbv7neon-linux-androideabi|armv7-linux-androideabi) echo "armeabi-v7a" ;;
    aarch64-linux-android) echo "arm64-v8a" ;;
    *) echo "unsupported Android target: $1" >&2; return 2 ;;
  esac
}
abis=()
for target in "${targets[@]}"; do
  abi="$(abi_of "$target")" || exit 2
  for seen in ${abis[@]+"${abis[@]}"}; do
    if [[ "$seen" == "$abi" ]]; then
      echo "two targets for lib/$abi: pass one 32-bit triple" >&2
      exit 2
    fi
  done
  abis+=("$abi")
done

cargo_target_dir="${CARGO_TARGET_DIR:-target}"
for target in "${targets[@]}"; do
  abi="$(abi_of "$target")"
  "$repo_root/scripts/android/cargo.sh" build --target "$target" -p "$package" \
    --features native --lib ${cargo_profile_args[@]+"${cargo_profile_args[@]}"}
  mkdir -p "$staging/lib/$abi"
  cp "$cargo_target_dir/$target/$profile/lib${lib_name}.so" "$staging/lib/$abi/"
done

for dir in ${assets[@]+"${assets[@]}"}; do
  dir="${dir%/}"
  if [[ ! -d "$dir" || "$dir" == /* || "$dir" == *..* ]]; then
    echo "--assets must name a workspace-relative directory: $dir" >&2
    exit 2
  fi
  mkdir -p "$staging/assets/$(dirname "$dir")"
  cp -R "$dir" "$staging/assets/$dir"
done
# Android cannot list APK subdirectories; the index answers listings,
# probes, and case-insensitive lookups (ADR 0039).
cargo run -q -p rge-cli --target host-tuple -- asset-index "$staging/assets"

# hasCode=false: there is no Java code; NativeActivity loads lib<lib_name>.so.
# API 22 (Android 5.1) is the minimum (ADR 0031).
# configChanges keeps the activity (and the GL context) alive across rotation,
# keyboard, and density changes; winit reports them as resize events instead.
cat > "$staging/AndroidManifest.xml" <<MANIFEST
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="${app_id}"
    android:versionCode="1"
    android:versionName="0.1.0">
    <uses-sdk android:minSdkVersion="22" android:targetSdkVersion="${target_sdk}" />
    <uses-feature android:glEsVersion="0x00020000" android:required="true" />
    <application
        android:label="${label}"
        android:hasCode="false"
        android:extractNativeLibs="true"
        android:theme="@android:style/Theme.NoTitleBar.Fullscreen">
        <activity
            android:name="android.app.NativeActivity"
            android:exported="true"
            android:screenOrientation="${orientation}"
            android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|density">
            <meta-data android:name="android.app.lib_name" android:value="${lib_name}" />
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
MANIFEST

unsigned="$staging/unsigned.apk"
aligned="$staging/aligned.apk"
"$build_tools/aapt2" link -o "$unsigned" \
  --manifest "$staging/AndroidManifest.xml" \
  -I "$platform_jar" \
  ${no_compress[@]+"${no_compress[@]}"} \
  -A "$staging/assets"
(cd "$staging" && zip -qr "$(basename "$unsigned")" lib)
"$build_tools/zipalign" -p -f 4 "$unsigned" "$aligned"

keystore="${ANDROID_DEBUG_KEYSTORE:-$HOME/.android/debug.keystore}"
if [[ ! -f "$keystore" ]]; then
  mkdir -p "$(dirname "$keystore")"
  keytool -genkeypair -keystore "$keystore" -storepass android -keypass android \
    -alias androiddebugkey -dname "CN=Android Debug,O=Android,C=US" \
    -keyalg RSA -keysize 2048 -validity 10000 >/dev/null
fi
mkdir -p "$(dirname "$out")"
"$build_tools/apksigner" sign --ks "$keystore" --ks-pass pass:android \
  --key-pass pass:android --ks-key-alias androiddebugkey --out "$out" "$aligned"
echo "APK: $out"

if [[ "$install" -eq 1 ]]; then
  adb install -r "$out"
fi
if [[ "$run" -eq 1 ]]; then
  adb shell am start -n "${app_id}/android.app.NativeActivity"
  echo "Logs: adb logcat -s engine"
fi
