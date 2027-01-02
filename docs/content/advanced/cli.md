+++
title = "The cargo rge command"
weight = 131
+++

Use `cargo rge` to turn a Rust game into a folder you can put on a
website, an Android test package or an iOS app. Start in the folder
with your game's [Cargo.toml](@/advanced/host-integration.md).
For desktop and libretro, use [Cargo directly](@/concepts/host-targets.md#what-will-i-give-players).

Install the tool once, then check which commands your copy understands.

```sh
cargo install rge-cli --locked
cargo rge --version
cargo rge --help
cargo rge help web
```

`-V` also prints the version. Use `-h` or `--help` after a command
to see its options. If Cargo can't find `rge`, check that the folder
where Cargo installs executables is on your PATH. If an option is
missing, check the version and run the install command again.

## Find the result

These paths start in Cargo's build folder, normally `target/` at the
workspace root. If you set `CARGO_TARGET_DIR`, look there instead.
Replace `NAME` with the package name from `Cargo.toml`.

| Command | Default output | What to check before launch |
| --- | --- | --- |
| `cargo rge web` | `rge-web/NAME/` | `index.html`, `pkg/game.js`, `pkg/game_bg.wasm`, asset folders and their `asset-index.txt` |
| `cargo rge apk` | `rge-android/NAME.apk` | Open as a ZIP. Look under `lib/` for each CPU and under `assets/` for the content root. |
| `cargo rge ios` | `rge-ios/NAME/NAME.app` | The bundle contains the executable, `Info.plist` and your asset folders. |

**Keep your originals outside the output.** Web and iOS replace the
contents of their export folders. Give each build you want to keep a
different `--out` path. A release build uses the same default destination
as a debug build.

## Options shared by web, apk and ios

| Option | When to use it |
| --- | --- |
| `--manifest-path PATH` | Point to the game or workspace `Cargo.toml` from another folder. |
| `-p NAME`, `--package NAME` | Pick one game in a workspace. Use the package name, including any hyphens. |
| `--release` | Use Cargo's release profile. Signing rules stay the same. |
| `-F FEATURES`, `--features FEATURES` | Enable game features. Web adds none. Android and iOS already enable `native`. |
| `--assets DIR` | Include a folder under the content root. Repeat for each folder. Together they replace the manifest list. |
| `--out PATH` | Give web or iOS a folder, Android an APK filename. |

Keep Android defaults in `[package.metadata.rge.android]` and iOS defaults
in `[package.metadata.rge.ios]` in the game's `Cargo.toml`. Command options
override the corresponding settings for one build.

For example, to try a new level folder alongside the usual art, create
`levels/` beside `assets/` and put a level file in it. With the
[browser tools installed](@/advanced/web.md), run

```sh
cargo rge web --assets assets --assets levels
```

Look for both folder names in the exported index. If you passed only
`--assets levels`, the build can succeed with all the pictures missing.
Check the content root and folder list printed by the command. To keep
the choice for later builds, [set it in the manifest](@/advanced/host-integration.md#asset-paths).

## Web

```sh
cargo rge web --serve --port 8080
```

Open `http://127.0.0.1:8080/` while the command runs. Stop the server
with Ctrl+C. Rebuild after changing the game.

| Option | Effect |
| --- | --- |
| `--serve` | Serve the finished export over HTTP. Without it the command ends after export. |
| `--host HOST` | Address to listen on with `--serve`. The default `127.0.0.1` keeps it on this computer. |
| `--port PORT` | Change the default port of 3000. Requires `--serve`. Try another port if it's busy. |
| `--wasm-bindgen PATH` | Choose the executable instead of looking on PATH. Its version must match the one the game links. |

If the versions differ, the command stops before export and prints an
install command with the required version. Run that exact line or pass
`--wasm-bindgen` with the path to a matching copy. See
[browser setup](@/advanced/web.md#trying-it-locally).
Keep the whole `pkg/` folder when uploading, including any `snippets/`.

## Android

Install the [Android build tools](@/advanced/android.md#requirements).
Start with `cargo rge apk` to check packaging without a connected device.
Even with `--release` you get a development signature. The command
doesn't produce a store-signed package or an Android App Bundle.

| Option | Effect |
| --- | --- |
| `--target TRIPLE` | Replace the default pair of `thumbv7neon-linux-androideabi` and `aarch64-linux-android`. Repeat once per CPU ABI. For an alternative 32-bit ARM build use `armv7-linux-androideabi` instead of the NEON target. |
| `--no-compress EXT` | Store matching assets uncompressed for seeking. Repeat to replace the manifest list. |
| `--app-id ID`, `--label TEXT` | Replace the generated placeholder ID and the launcher name (defaults to the package name). |
| `--orientation VALUE` | Set the activity orientation. Default is `sensorLandscape`. |
| `--version-code N` | Set the integer Android uses to order updates. Starts at 1. |
| `--icon PNG` | Supply a square launcher image. Any icon flag replaces all manifest icon settings. |
| `--icon-foreground PNG`, `--icon-background '#RRGGBB'` | Supply the adaptive icon's transparent foreground and background color. Quote the color in shells where `#` starts a comment. |
| `--install` | Install with adb, replacing an installed copy. |
| `--run` | Install and start the game. |
| `--device SERIAL` | Choose an adb device for installation or launch. |

For a library build without packaging, `android-cargo` sets up the NDK
compilers and linker and passes the remaining arguments to Cargo.
For example, with the ARM64 Rust target installed, check the game library
with

```sh
cargo rge android-cargo check --target aarch64-linux-android --features native --lib
```

This checks compilation only. Use the [phone walkthrough](@/tutorials/run-on-android.md)
to try an APK.

## iOS

Run on macOS with Xcode. Start with `cargo rge ios --run` for the
Simulator. Read the [signing instructions](@/advanced/ios-device.md) before
switching to a physical device.

| Option | Effect |
| --- | --- |
| `--bin NAME` | Choose the executable. Otherwise the tool uses the package's `default-run` or its only binary. |
| `--bundle-id ID`, `--label TEXT` | Replace the placeholder identifier and the home-screen name (defaults to the package name). |
| `--orientation VALUE` | Choose `landscape` (default) or `portrait`. |
| `--build-number N` | Set the bundle build number. Starts at 1. |
| `--run` | Install and launch after building. |
| `--simulator NAME` | Pick a Simulator by name or UDID for `--run`. By default the tool picks the first phone in the newest iOS runtime. |
| `--device` | Build for physical ARM64 hardware. Omit `--simulator`. Set both `IOS_SIGN_IDENTITY` and `IOS_PROVISIONING_PROFILE` for signing. |

An unsigned device bundle lets you inspect the files. Installation needs
a signed build. Device signing and installation with this tool still
need verification on hardware.

## Index a separate content folder

Web and APK builds already index the files they package. Use
`cargo rge asset-index DIR` when you prepare a separate content tree.
For example, if `content/assets/map.txt` contains exactly three bytes,
run

```sh
cargo rge asset-index content
```

Open `content/asset-index.txt`. Below the header, look for
`3 assets/map.txt`. Each line gives the byte count and the path from
the folder you supplied. Indexing `content/assets` instead would give
`3 map.txt`, a different path for the game.

The command replaces the index. It sorts by path, follows symbolic links,
skips names beginning with a dot and omits files whose names start with
`asset-index.txt`. Check link destinations before sharing a folder.
Run it again after adding, removing or changing files.
