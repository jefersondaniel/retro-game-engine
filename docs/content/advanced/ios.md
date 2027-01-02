+++
title = "Build and run in the iOS Simulator"
weight = 100
+++

Put the [Quick Start](@/quick-start/_index.md) game in an iOS app,
inspect its files and launch it without a developer account. For a
connected phone, follow [Sign and install on a device](@/advanced/ios-device.md).

| Check | Evidence |
| --- | --- |
| CLI tests | Settings, generated property lists, Simulator selection and launch commands passed unit tests. |
| Simulator | An earlier CLI run launched an app. No Mac was available to repeat this walkthrough or capture a screenshot. |
| Physical device | The [device guide](@/advanced/ios-device.md) separates earlier hardware evidence from the current signing path. |

## Requirements

Use an Apple silicon Mac with Xcode, its command-line tools and an
iOS Simulator runtime for iOS 15.0 or later. A runtime is the copy
of iOS that the Simulator boots. Install one through Xcode if the
list below has no available iOS devices.

```bash
cargo install rge-cli --locked
rustup target add aarch64-apple-ios-sim
cargo rge ios --help
xcrun simctl list devices available
```

Work in the folder containing the game's `Cargo.toml`. Keep the desktop
launcher in `src/main.rs` and the local `native` feature that enables
`engine/native`. The CLI enables it for you when building. You don't
need an Xcode project. If the package has several programs, use
`--bin` with the binary name or set the package's `default-run`.

## Build and run in the Simulator

Add this table to the game's `Cargo.toml`. Leave the last two lines
commented out for the Quick Start. For a game that talks to other
players on the local network, give a reason the player will understand.
The text supplies the system's permission explanation. Your game still
needs to [handle a refusal](@/concepts/networking.md).

```toml
[package.metadata.rge.ios]
bundle-id = "com.example.mygame"  # default: dev.retrogameengine.<package>, a placeholder
label = "My Game"                 # the home-screen name; default: the package name
orientation = "landscape"         # the default; or "portrait"
build-number = 1                  # raise it for each upload
# local-network = "Finds the other player"  # shown when iOS asks the player
# entitlements = "ios/entitlements.plist"  # only for capabilities; see the device guide
```

A bundle ID identifies an installed app. Keep it stable when testing
updates. Use dot-separated parts made of ASCII letters, digits and
hyphens. In the default ID the CLI changes package underscores to
hyphens. The label can contain spaces and must contain visible text.

Build once without launching. For the Quick Start with Cargo's usual
target folder, inspect the result like this.

```bash
cargo rge ios
app=target/rge-ios/my-game/my-game.app
plutil -lint "$app/Info.plist"
plutil -p "$app/Info.plist"
ls "$app/assets/characters/beige_idle.png"
```

If you changed Cargo's target folder, use the bundle path printed by
the CLI. An app bundle is a directory. Its name follows the package,
even when you change the label. The CLI signs it ad hoc for the
Simulator. Change the source settings and rebuild to make corrections.
Editing the bundle directly can invalidate the signature.

| Look in `Info.plist` | Expected with these settings |
| --- | --- |
| `CFBundleIdentifier` and `CFBundleDisplayName` | `com.example.mygame` and `My Game` |
| `CFBundleShortVersionString` | The package version's major, minor and patch numbers, without pre-release or build suffixes |
| `CFBundleVersion` | The build number as a string, here `1` |
| `CFBundleSupportedPlatforms` and `MinimumOSVersion` | `iPhoneSimulator` and `15.0` |
| `UISupportedInterfaceOrientations` | Both landscape directions |
| `NSLocalNetworkUsageDescription` | Absent until you set `local-network` |

If the picture is missing, read the content root and asset list in
the build output. The default folder is `assets/`. A configured
`assets` list in `[package.metadata.rge]` replaces that default.
Repeated `--assets` options replace the list for one build. Keep the
same relative path and capital letters that the game loads.

```bash
cargo rge ios --run
```

The CLI chooses the first available phone on the newest eligible
iOS runtime with a phone. It waits for boot, installs the bundle and
launches by bundle ID. Check for the same character against blue sky
as on desktop. If the window shows another app, check the selected
Simulator. Copy its unique identifier (UDID) from the device list
and replace the quoted text below. A name shared by several runtimes
selects the newest match.

```bash
cargo rge ios --run --simulator "UDID from the list"
```

## Try a one-build change

```bash
cargo rge ios --run --orientation portrait --label "Portrait test" --build-number 2
plutil -p "$app/Info.plist"
```

Look for a single portrait orientation, the temporary label and build
number `2`. Check whether the whole picture fits. Orientation controls
what iOS allows. Your game still chooses its logical drawing size.
Run again without the overrides and check that the manifest values
return. See the [CLI guide](@/advanced/cli.md) for build options.

## If the app closes or stays blank

Host reports and panic messages go to stderr. To read them, relaunch the
installed app with its console attached: after launching, `cargo rge ios --run`
prints the exact command, with your Simulator and bundle id filled in. Copy
it from the terminal; it looks like this:

```text
Host reports go to stderr; to see them, relaunch with:
  xcrun simctl launch --console --terminate-running-process <simulator UDID> <bundle id>
```

Look for a panic or a missing asset path. Compare the path with
the file inside the bundle. Relaunching starts a fresh process, so
repeat the steps that triggered the failure.

## Run on a device

Use the [device signing guide](@/advanced/ios-device.md) to choose
between an unsigned build and an installable development app.

### Capabilities

See the [entitlements example](@/advanced/ios-device.md#add-a-capability-only-if-needed)
before requesting extra permissions.

## What the host does for you

- **Graphics:** an OpenGL ES 3.0 context through EAGL, falling back to
  ES 2.0, running the same GLES2-baseline renderer as the other hosts. Apple
  has deprecated OpenGL ES but still ships it; the engine has no Metal path.
- **Full screen:** the host requests a hidden status bar and home indicator.
  Check the edges of the viewport on your target screen.
- **Background and foreground:** when the app leaves the foreground, the host
  stops frames and pauses audio. Check that the picture returns when you resume.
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
