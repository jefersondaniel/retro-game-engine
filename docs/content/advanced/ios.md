+++
title = "iOS app support"
weight = 100
+++

On iOS, your game runs as a regular app. The engine's native desktop runtime
runs inside UIKit, so the game crate, `Game` implementation, and
`engine::run!(MyGame)` line are the same ones you use on desktop. Only the
packaging differs.

## Requirements

- iOS 15.0 or newer on a 64-bit device (iPhone 8 and later can run it), or the
  iOS Simulator on an Apple silicon Mac.
- On the build machine: macOS with Xcode (its SDK and command-line tools; no
  Xcode project is needed) and the Rust targets:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

## Build and run in the Simulator

Your game binary needs the same local `native` feature that forwards to
`engine/native` on desktop. Then:

```bash
scripts/ios/build_app.sh -p my-game --assets assets --run
```

The script builds the game's binary for the Simulator, writes an
`Info.plist`, copies each `--assets` directory into the app bundle, signs the
app ad hoc, and with `--run` boots the Simulator, installs the app, and
launches it. Asset paths stay workspace-relative: a game that loads
`assets/player.png` on desktop loads the same path from the bundle.

Useful options:

| Option | Default |
|---|---|
| `--orientation portrait` | landscape |
| `--bundle-id com.example.mygame` | `dev.retrogameengine.<crate>` |
| `--label "My Game"` | the crate name |
| `--simulator "iPhone SE (3rd generation)"` | `iPhone 17` |
| `--release` | debug profile |

Host reports and panic messages go to stderr. To read them, launch the
installed app with its console attached:

```bash
xcrun simctl launch --console --terminate-running-process booted dev.retrogameengine.my-game
```

## Run on a device

`--device` builds for `aarch64-apple-ios` instead. A device only runs apps
signed by a team it trusts:

1. Sign in to Xcode with an Apple ID (a free account works for your own
   devices) and connect the device by cable once. Enable Developer Mode on
   the device (iOS 16 and later).
2. Get a development certificate and a provisioning profile for your bundle
   identifier, for example by creating and running an empty app with that
   identifier from Xcode once. `security find-identity -v -p codesigning`
   lists the certificate's name; Xcode keeps profiles under
   `~/Library/Developer/Xcode/UserData/Provisioning Profiles` (older Xcode:
   `~/Library/MobileDevice/Provisioning Profiles`).
3. Install `ios-deploy` (`brew install ios-deploy`), which installs and
   launches apps over USB on every iOS version. Xcode's own `devicectl` only
   works with iOS 17 and newer.
4. With the device connected and unlocked, build, sign, install, and launch
   it in one step. The bundle identifier must be the one in the profile:

```bash
IOS_SIGN_IDENTITY="Apple Development: you@example.com (TEAMID)" \
IOS_PROVISIONING_PROFILE=path/to/profile.mobileprovision \
  scripts/ios/build_app.sh -p my-game --assets assets --device \
  --bundle-id com.example.mygame --run
```

The script embeds the profile, signs the app with the profile's
entitlements, and hands it to `ios-deploy`. With several devices connected,
set `IOS_DEVICE` to the one to use. Without `ios-deploy`, set `IOS_DEVICE` to
an identifier from `xcrun devicectl list devices` (iOS 17 and newer), or
leave out `--run` and install `target/ios/my-game.app` from Xcode's Devices
and Simulators window.

If the phone says **Untrusted Developer** the first time, trust your
developer profile in Settings > General > VPN & Device Management and launch
the app again.

Run device builds from Terminal on the Mac itself. Signing reads your login
keychain, which an SSH session cannot use: `codesign` then fails with
`errSecInternalComponent` even after `security unlock-keychain`. Installing
and launching with `ios-deploy` work over SSH.

## What the host does for you

- **Graphics:** an OpenGL ES 3.0 context through EAGL, falling back to
  ES 2.0, running the same GLES2-baseline renderer as the other hosts. Apple
  has deprecated OpenGL ES but still ships it; the engine has no Metal path.
- **Full screen:** the status bar and home indicator are hidden, and the
  game's logical viewport fits the whole screen.
- **Background and foreground:** when the app leaves the foreground, the host
  stops frames and pauses audio. The GL context and every loaded texture
  survive, so nothing reloads on return.
- **Input:** the first finger down is the pointer, and its primary button is
  held until that finger lifts.
- **Storage:** `ctx.storage` saves under `Library/Application Support` inside
  the app's sandbox.

## Policies your game owns

- **Quitting.** `engine::HostEffect::RequestQuit` saves pending data and ends the
  process. Apple's guidelines discourage apps that quit themselves, so a game
  for the App Store should not offer a quit action on iOS.
- **Touch controls.** There is no on-screen gamepad. Design for the pointer, or
  draw your own touch buttons and read the pointer position.

Not covered yet: game controllers, multi-touch, app icons, and App Store
packaging.
