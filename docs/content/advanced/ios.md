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
  Xcode project is needed), [`rge-cli`](https://crates.io/crates/rge-cli)
  (`cargo install rge-cli --locked`) and the Rust targets:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

## Build and run in the Simulator

Your game needs the same local `native` feature that forwards to
`engine/native` on desktop, and the one-line `src/main.rs` the
[Quick Start](@/quick-start/_index.md) gives it: an iOS app is that program.
Then, in the game's folder:

```bash
cargo rge ios --run
```

`cargo rge ios` builds the game's binary for the Simulator, writes an
`Info.plist`, copies the game's asset folders (`assets/`, or the `assets`
list in `[package.metadata.rge]`) into the app bundle at the same paths, and
signs the app ad hoc. The app is
`target/rge-ios/<package>/<package>.app`. With `--run` it boots a
Simulator, installs the app, and launches it. A game that loads
`assets/player.png` on desktop loads the same path from the bundle.

The app's settings live in the game's `Cargo.toml`. Most have a flag of the same
name that overrides them for one build (`cargo rge ios --help` lists them):

```toml
[package.metadata.rge.ios]
bundle-id = "com.example.mygame"  # default: dev.retrogameengine.<package>, a placeholder
label = "My Game"                 # the home-screen name; default: the package name
orientation = "landscape"         # the default; or "portrait"
build-number = 1                  # raise it for each upload
local-network = "Finds the other player"  # shown when iOS asks the player
# entitlements = "ios/entitlements.plist"  # only for capabilities; see Capabilities below
```

The version the app shows is your package's `version`.

Useful options:

| Option | Default |
|---|---|
| `--orientation portrait` | landscape |
| `--bundle-id com.example.mygame` | `dev.retrogameengine.<package>` |
| `--label "My Game"` | the package name |
| `--build-number 2` | `1` |
| `--simulator "iPhone 16"` or a UDID | the newest iOS runtime's first iPhone |
| `--bin my-game` | the package's `default-run`, or its only binary |
| `--release` | debug profile |

Host reports and panic messages go to stderr. To read them, relaunch the
installed app with its console attached: after launching, `cargo rge ios --run`
prints the exact command, with your Simulator and bundle id filled in. Copy
it from the terminal; it looks like this:

```text
Host reports go to stderr; to see them, relaunch with:
  xcrun simctl launch --console --terminate-running-process <simulator UDID> <bundle id>
```

## Run on a device

The current `cargo rge ios` command has launched an app in the Simulator.
An earlier packaging script signed and launched an app on an iPhone.
Signing, installing and launching through `cargo rge ios --device` still
need a physical-device check.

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
3. With the device connected and unlocked, build, sign, install, and launch
   it in one step. The bundle identifier must be the one in the profile. How
   the app gets onto the device depends on its iOS version.

**iOS 17 and newer:** Xcode's own `devicectl` installs the app, with nothing
else to install. List the connected devices, and set `IOS_DEVICE` to your
device's identifier, UDID or name from that list:

```bash
xcrun devicectl list devices
```

```bash
IOS_SIGN_IDENTITY="Apple Development: you@example.com (TEAMID)" \
IOS_PROVISIONING_PROFILE=path/to/profile.mobileprovision \
IOS_DEVICE=00008110-000A1B2C3D4E5F60 \
  cargo rge ios --device --bundle-id com.example.mygame --run
```

**iOS 15 and 16:** `devicectl` cannot install on them, so install
`ios-deploy` first (`brew install ios-deploy`). Then run the same command;
leave out `IOS_DEVICE` when one device is connected, or set it to the
device's UDID.

`cargo rge ios` embeds the profile and signs the app with the entitlements the
profile allows for your bundle identifier (a wildcard profile works). You can
also leave out `--run` and install `target/rge-ios/my-game/my-game.app` from
Xcode's Devices and Simulators window.

### Capabilities

A device build is signed with the entitlements every app needs, derived from
the profile and the bundle identifier. Capabilities such as push
notifications, iCloud or app groups must be enabled for the app identifier
in your developer account, which puts them in the profile, and then
declared by the game in a property list named in `Cargo.toml`. A game that
uses no such capability needs no file and no `entitlements` line.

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

Every value must be one the profile allows: each string equal to one of its
choices or matching one of its wildcards, each boolean equal. For the keys
games commonly use (keychain and app groups, iCloud, push, associated
domains, Wallet pass types, NFC formats, Game Center), `cargo rge ios` also checks
the type Apple documents, and the value must be concrete: where the profile says
`TEAMID.*` or `*`, write `TEAMID.com.example.game` or `CloudKit`, never the
pattern. The exceptions are Apple's own: associated domains may hold `*`
(`applinks:*.example.com`), and Wallet pass types are declared as the
profile's `TEAMID.*`. Other keys are checked against the profile only: their
value may be a string, a boolean, or a non-empty array of those, and the
profile must allow it; integers, dictionaries and empty arrays are refused. A
declared `keychain-access-groups` replaces the app's default group,
so list the app's own group in it too when it shares a keychain. A key the
profile lacks or a value it does not cover stops the build and names the
key.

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

The host reads `GCController` pads with an extended gamepad profile.
This code has been type-checked only. It has not been linked or tried
in the Simulator or on a device. Controller rumble is unavailable.
Hardware keyboard input also needs a device check.

Multi-touch, app icons and App Store packaging are not covered yet.
