# rge-cli

Builds and packages games made with
[`rge-engine`](https://crates.io/crates/rge-engine). It installs a Cargo
subcommand, `cargo rge`:

```sh
cargo install rge-cli --locked  # needs Rust 1.91 or newer
cargo rge web --serve          # build for the browser and open http://127.0.0.1:3000/
cargo rge apk --run            # build an Android APK, install it and start it
cargo rge ios --run            # build an iOS app and run it in the Simulator (macOS)
cargo rge asset-index site/    # write site/asset-index.txt for content you deploy yourself
```

Run it from the game's folder, or name the game with `--manifest-path` and
`-p`. Desktop and libretro builds need no tool: `cargo run --features native`
and `cargo build --features libretro --lib`.

## The game's settings

```toml
[package.metadata.rge]
# The folders the game loads from, relative to the content root (default:
# `assets`, when it exists). `--assets DIR` replaces the list.
assets = ["assets"]
# The directory asset paths are relative to, relative to this manifest's
# folder (default: this folder, where `cargo run` reads from).
# content-root = "."
# Files the game loads through `app://`, relative to this folder.
# app-dir = "app"

[package.metadata.rge.android]
# The application id (default: dev.retrogameengine.<package>, a placeholder).
app-id = "com.example.my_game"
# label = "My Game"                    # default: the package name
# orientation = "sensorLandscape"
# targets = ["thumbv7neon-linux-androideabi", "aarch64-linux-android"]
# no-compress = ["pak"]                # endings stored uncompressed
# version-code = 1                     # raise it for each release
# permissions = ["android.permission.INTERNET"]  # what the app may do
# icon = "icons/icon.png"              # a square PNG, 192x192; default: Android's own
# icon-foreground = "icons/front.png"  # 432x432, for the adaptive icon of Android 8 and newer
# icon-background = "#1e2933"          # the color behind the foreground

[package.metadata.rge.ios]
# bundle-id = "com.example.game"  # default: dev.retrogameengine.<package>, a placeholder
# label = "My Game"               # the home-screen name; default: the package name
# orientation = "landscape"       # or "portrait"
# build-number = 1                # CFBundleVersion; raise it for each upload
# local-network = "Finds the other player"  # shown when iOS asks the player
# entitlements = "ios/entitlements.plist"  # capabilities a device build signs (push, iCloud)
```

## `cargo rge web`

Builds the game's library for `wasm32-unknown-unknown`, runs `wasm-bindgen`
and writes one directory, by default `target/rge-web/<package>/`:

| Path | What |
|---|---|
| `index.html` | the page; a game's own `web/index.html` replaces it |
| `pkg/game.js` | wasm-bindgen's output, with `game_bg.wasm` and `snippets/` |
| `assets/…` | each asset folder at its content-root-relative path |
| `asset-index.txt` | the listing of those assets |
| `app/…` | the `app://` files, with their own `asset-index.txt` |
| anything else in `web/` | copied as it is, dotfiles too: the page's styles, icons and scripts |

rge owns the export folder: it empties and rewrites it, so don't keep your
own files in it. A folder that holds other files is refused the first time.
The next export is assembled in `.rge-stage/` inside it and replaces the
current contents only when the whole build succeeded, so a failed build
leaves the last good export in place. Concurrent runs take turns: one
build at a time per target directory (Cargo writes the `.wasm` to one
path) and one export at a time per folder.

The directory works at any URL path. A game's own page must import
`./pkg/game.js` and set `<meta name="rge-asset-base" content="./">` and
`<meta name="rge-app-base" content="./app/">`.

`wasm-bindgen` must be exactly the version the game links (from its
`Cargo.lock`). If it is not, the command stops before building and prints the
`cargo install wasm-bindgen-cli --version '=X' --locked` line to run; it never
downloads anything. `--wasm-bindgen PATH` picks another executable.

`--serve` serves the directory on 127.0.0.1 (`--host`, `--port`), with the
byte ranges the engine's browser host reads.

## `cargo rge apk`

Builds the game's library with `--features native` for each Android target
and writes a development-signed APK, by default
`target/rge-android/<package>.apk`. It needs the Android SDK (build-tools and
a platform), an NDK, a JDK and the Rust targets
(`rustup target add thumbv7neon-linux-androideabi aarch64-linux-android`).
It finds the SDK through `ANDROID_HOME` or `ANDROID_SDK_ROOT`, else Android
Studio's folder, and the NDK through `ANDROID_NDK_HOME` or
`ANDROID_NDK_ROOT`, else the newest in the SDK; the NDK must still link for
Android 5.1 (API 22), the minimum.

By default the APK holds both a 32-bit (`thumbv7neon-linux-androideabi`) and
a 64-bit (`aarch64-linux-android`) library, so it installs on older phones
and on 64-bit-only ones such as a Pixel 7, as Google Play requires. That
builds the game twice; pass one `--target` (or set `targets`) for a faster
build while testing on a phone you know.

| Flag | |
|---|---|
| `--target TRIPLE` | repeatable, replaces the default pair; `thumbv7neon-linux-androideabi` (32-bit, NEON), `aarch64-linux-android` (64-bit) or `armv7-linux-androideabi` (32-bit without NEON); one 32-bit triple per APK |
| `--no-compress EXT` | repeatable; store files with that ending uncompressed, so the engine can seek in them and map them |
| `--app-id`, `--label`, `--orientation`, `--version-code` | override the settings above |
| `--icon PNG`, `--icon-foreground PNG`, `--icon-background '#RRGGBB'` | replace the three icon settings together; paths are from the current folder, and the quotes keep the shell from reading `#` as a comment |
| `--release`, `-F FEATURES` | the profile, and features besides `native` |
| `--assets DIR` | replaces the `assets` list |
| `--out PATH` | the `.apk` to write |
| `--install`, `--run`, `--device SERIAL` | `adb install -r`, then start the app; `--device` picks the device |

The APK holds the asset folders under its `assets/` at the same paths as in
the content root, the `app-dir` files under `assets/app/`, one
`asset-index.txt`, and `lib/<abi>/lib<name>.so` named after the game's
`[lib]`, with the shared libraries it needs that Android lacks: the NDK's
`libc++_shared.so` when the game or a dependency builds C++. The build happens in `target/rge-android/<package>/`, a folder rge
owns (it empties and rewrites it, so keep nothing of yours there); only when
every step succeeded is the APK copied to `--out`, replacing an earlier
`.apk` file and touching nothing else beside it. It is always signed with the development key
(`~/.android/debug.keystore`, or `ANDROID_DEBUG_KEYSTORE`, created with
`keytool` when missing), `--release` included: it is for testing on your own
devices, not for a store.

`cargo rge android-cargo <cargo arguments>` runs any Cargo command with the
same NDK compilers and linker configured (`ANDROID_API` changes the API
level, default 22), for builds the APK command does not cover.
## `cargo rge ios`

On macOS with Xcode and the `aarch64-apple-ios-sim` (Simulator) or
`aarch64-apple-ios` (`--device`) Rust target, builds the game's binary with
its `native` feature for iOS 15.0 and writes an app bundle, by default
`target/rge-ios/<package>/<package>.app`, holding the executable, an
`Info.plist` and the asset folders at their content-root-relative paths
(`app-dir` goes to `app/`). The binary is `--bin`, else `default-run`, else
the package's only one. The version shown is the package version; the build
number is `build-number`. The export folder is owned like the web one.

Simulator apps are signed ad hoc. `--run` picks one simulator, by default
the newest iOS runtime's first iPhone (`--simulator NAME` or a UDID picks
another), boots it, installs and launches the app.

`--device` builds for a phone. With `IOS_SIGN_IDENTITY` (a signing identity
from `security find-identity -v -p codesigning`) and
`IOS_PROVISIONING_PROFILE` (a `.mobileprovision` for the bundle id) set, the
profile is embedded and the app signed with the entitlements it allows for
the bundle id (a wildcard profile works); otherwise the app is left
unsigned. `--device --run` installs and launches with `xcrun devicectl`
when `IOS_DEVICE` names a device it serves (iOS 17 and newer), else with
`ios-deploy` (iOS 15 and 16). Sign from a Terminal in the Mac's
desktop session: over SSH, `codesign` cannot read the login keychain.

The [documentation](https://jefersondaniel.com/retro-game-engine) covers the
engine. The source is on
[GitHub](https://github.com/jefersondaniel/retro-game-engine).

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
