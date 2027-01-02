+++
title = "Sign and install an iOS app on a device"
weight = 101
+++

Start with the [Simulator game](@/advanced/ios.md). To run it on a
connected device you need a different executable and a signature
the device trusts.

| Check | Evidence |
| --- | --- |
| CLI tests | Tests cover signing choices, entitlement checks and installer commands. |
| Earlier hardware run | An app from an earlier packaging tool ran on an A11 CPU. |
| Current CLI on hardware | No Mac or device was available here. Signing with a real identity, installation and launch remain unverified. |

## Choose a build

On the Mac, add the device target once.

```bash
rustup target add aarch64-apple-ios
```

1. **Only need to see the game?** Stay with the Simulator. It needs no account.
2. **Need to check device compilation?** Run the command below. With
   either signing variable missing or empty the CLI exports an unsigned
   app. Look for `unsigned` in the terminal. Adding `--run` in that case
   stops the command before compilation.
3. **Need to install it?** Set both variables as described below.
   Use the same command to inspect the signed app first. Add `--run`
   once you have chosen a device.

```bash
cargo rge ios --device --out target/rge-ios/device-check
```

Reserve that folder for the CLI. It replaces the contents on each
export. For the Quick Start package the result is
`target/rge-ios/device-check/my-game.app`. Without `--out`, device and Simulator
exports replace each other. The `--release` flag changes the build
profile only. The CLI has no App Store packaging step.

## Match the app to your team

Sign in to Xcode, connect and unlock the device and complete pairing.
Enable Developer Mode on iOS 16 and later. Use Terminal in your Mac
desktop session so signing can access the login keychain.

A signing identity includes the certificate and its private key. A
development provisioning profile says which app, certificates,
devices and capabilities are allowed. One way to get a matching pair
is to run an empty app from Xcode with your team and the same bundle
ID. Use your own identifier in the game's `bundle-id` setting. Keep
the profile outside your assets and export folder.

```bash
security find-identity -v -p codesigning
```

Replace the quoted values with the full identity name from that list
and the path to the matching profile. Keep this terminal open for
the install step.

```bash
export IOS_SIGN_IDENTITY="your development identity"
export IOS_PROVISIONING_PROFILE="path to your development profile"
cargo rge ios --device --out target/rge-ios/device-check
```

The CLI checks the profile against the bundle ID before compiling.
A wildcard profile can cover several IDs. If the error names a different
ID, check for a `--bundle-id` override and compare the manifest with
the profile. For `errSecInternalComponent` over SSH, retry locally
with the login keychain unlocked.

## Inspect the signature

```bash
app=target/rge-ios/device-check/my-game.app
test -f "$app/embedded.mobileprovision" && echo "Profile present"
codesign --verify --verbose "$app"
codesign -d --entitlements :- "$app"
```

Check that the signed `application-identifier` contains the profile
prefix followed by your bundle ID. Compare the signed values with
`my-game.entitlements.plist` beside the app. The CLI also writes
`my-game.profile.plist` there. This decoded profile can contain device
identifiers. Keep the export private. A valid local signature still
leaves device eligibility and trust to check at installation.

## Add a capability only if needed

For an ordinary game, leave out the `entitlements` setting. The CLI
derives the app identifier and basic permissions from the profile.
An entitlement is a permission in the signature. The profile limits
which permissions you can request.

For example, to request push notifications during development, enable
push for the app identifier in your developer account and download an
updated profile. Point `IOS_PROVISIONING_PROFILE` at that file. Add the
line below to your existing iOS table and save the XML as
`ios/entitlements.plist` relative to `Cargo.toml`. Only a signed device
build reads this file. You still need code to handle notifications.

```toml
[package.metadata.rge.ios]
entitlements = "ios/entitlements.plist"
```

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>aps-environment</key><string>development</string>
</dict>
</plist>
```

Rebuild and inspect the signature again. Look for `aps-environment`
with the string `development`. If the profile lacks that key or only
allows production, the CLI stops before compilation and names the key.

When adding other capabilities, check these rules.

- Each string must match an allowed value or pattern. Booleans must
  match exactly. Arrays must contain at least one allowed item and
  every item must pass. Integers and dictionaries are refused.
- For known keys such as push, iCloud and app groups, the CLI also
  checks the type. Supply concrete values where the profile allows
  wildcards. Associated domains can include a wildcard such as
  `applinks:*.example.com`. Wallet pass types can use `TEAMID.*`.
  For unfamiliar keys, check the required type yourself.
- Declaring `keychain-access-groups` replaces the default list.
  Include the app's own group if it still needs access.

## Pick the installer

On **iOS 17 and newer**, list devices with Xcode's tool. Replace the
quoted value with one identifier from the list. A name also works if
it matches just one entry.

```bash
xcrun devicectl list devices
export IOS_DEVICE="identifier from the list"
cargo rge ios --device --out target/rge-ios/device-check --run
```

Set `IOS_DEVICE` even with one device for this route. Without it the
CLI skips the lookup and looks for `ios-deploy`. If the command asks
for that tool unexpectedly, check that the device is unlocked and
listed and that the identifier matches.

On **iOS 15 or 16**, install `ios-deploy` and put it on your shell's
search path. With only one device connected, run the following.
For several, set `IOS_DEVICE` to the chosen device's UDID instead
of unsetting it.

```bash
unset IOS_DEVICE
cargo rge ios --device --out target/rge-ios/device-check --run
```

You can also install the signed bundle through Xcode's Devices and
Simulators window. If you see **Untrusted Developer**, verify the team
before trusting its profile in Settings under General, VPN & Device
Management. Then launch again.

## Record a physical run separately

Record the CPU, iOS version and installer. Mark signing, installation
and launch separately. Compare the first frame with the desktop build.
Send the app to the background, return and check for missing pictures.
With a game that uses touch, hold one button and lift your finger.
Check that the action stops. If the game plays sound, listen for
silence in the background and playback on return. Record any features
you didn't try.
