# 0103. `rge-cli` builds and packages games, from the game's own folder

- Status: Accepted
- Date: 2026-11-29
- Amends: [0102](0102-crates-io-and-github-pages.md) (one tool is published), [0039](0039-asset-sources-and-queries.md) (the index writer), the Android packaging of [0024](0024-android-app-host.md) as kept by [0027](0027-ios-app-host.md): where 0024, 0031, 0048, 0089 and 0098 name `build_apk.sh`, `cargo rge apk` now holds that contract; and the iOS packaging of 0027: `cargo rge ios` replaces `scripts/ios/build_app.sh`, with asset paths relative to the content root instead of the workspace

## Context

Games now depend on `rge-engine` from crates.io instead of living in a clone
of this repository. Browser builds were three commands against
`examples/wasm/`, and Android and iOS packaging are bash scripts that `cd` to
the repository root, take the content root to be that root, and guess build
outputs from the package name ([0027](0027-ios-app-host.md)). A game in its
own folder has neither. bevy_cli (`64f04b5`) builds and serves web bundles
from the package's `assets/` and `web/` folders and checks wasm-bindgen's
exact version; trunk and wasm-pack download wasm-bindgen; cargo-apk and
cargo-quad-apk read `[package.metadata.*]` and resolve assets against the
manifest's folder; Godot's and LÖVE's content root is the project folder.

## Decision

- **The tool.** `tools/rge-cli`, published as `rge-cli` with the workspace
  version (same release train as the engine), installs the Cargo subcommand
  `cargo-rge` (`cargo rge <command>`, or `cargo-rge <command>`). It depends
  on no engine crate: it runs Cargo and wasm-bindgen as programs. Inside this
  repository `.cargo/config.toml` aliases `cargo rge` to the workspace's copy,
  built for the host (`--target host-tuple`) whatever `build.target` says.
- **The game.** `cargo metadata` with `--manifest-path` and `-p`: `-p`, else
  the member whose manifest `--manifest-path` names; for a virtual manifest
  or none, the member whose folder holds the current directory, else the only
  member depending on `rge-engine`; several are an error that lists them.
  Every later Cargo run names that manifest and package.
- **Content root.** The selected package's folder, where `cargo run
  --features native` reads from when started there. `[package.metadata.rge]
  content-root = "<path from the manifest's folder>"` moves it; this
  repository's examples set it to the repository root, so their
  `examples/assets/...` paths keep working.
- **Metadata.** `[package.metadata.rge]`: `assets` (content-root-relative
  folders to bundle, default `assets` when it exists; `--assets DIR`
  replaces the list), `content-root`, `app-dir` (the `app://` folder,
  relative to the manifest's folder, [0074](0074-program-files-app-source.md)).
  Asset paths may not be absolute, contain `..`, or start with `app/`. Unknown
  keys are warned about, not refused.
- **Built files** come from Cargo's `compiler-artifact` messages
  (`--message-format=json`, with rustc's renderings printed as they
  arrive), so `[lib] name`, `[[bin]]` names and target directories need no
  guessing.
- **wasm-bindgen.** Before compiling, the version the game links is read from
  `cargo metadata --filter-platform wasm32-unknown-unknown` with the build's
  `--features`; the executable
  (`--wasm-bindgen PATH`, else the `PATH`) must report exactly that version,
  or the command stops with both versions and `cargo install
  wasm-bindgen-cli --version X --locked`. The tool never downloads or
  installs anything.
- **`cargo rge web`** writes `<target dir>/rge-web/<package>/` (`--out`
  replaces it). The tool owns the export folder, as trunk owns `dist/`
  and Cargo `target/`: rge empties and rewrites it, and nothing beside it
  is created, renamed or deleted. First use is unambiguous: the folder must
  be missing, empty, or hold the marker `.rge-export` as a regular
  file; a folder with other files is refused before anything is written.
  Cargo writes a package's `.wasm` to one path for every build, so two
  runs could export each other's code: a run holds the build lock
  `<target>/rge/.build-lock` from before `cargo build` until
  wasm-bindgen has read the artifact. It then locks `<out>/.rge-lock`,
  always after the build lock, so runs never wait on each other in a
  cycle; both are released before `--serve`, and `cargo rge apk` and
  `cargo rge ios` take the same build lock. A run assembles
  the next export in `<out>/.rge-stage/`, and only
  when every step succeeded removes the folder's other entries and moves
  the stage's in. A failure before that leaves the current export as it
  was; a failure while replacing names the path and the next run finishes
  the job. Removal never follows links (a link or Windows junction is
  removed as a link; folders go to std's `remove_dir_all`, which does not
  follow links even when one is swapped in mid-walk) and refuses a
  top-level entry on another filesystem; a mount deeper inside, or a bind
  mount of the same filesystem, is outside the guarantee. All checks on
  `<out>` run before the wasm-bindgen preflight and write nothing.
  `<out>` is resolved following symbolic links before each `..` and used as
  resolved for every write; it may not overlap the asset, `app-dir` or
  `web/` folders, or the default `assets/` when discovery applies
  (existing or not), or lie in Cargo's target directory
  outside a folder under `<target>/rge-web/`, where Cargo writes its own
  files. Paths are compared component by component without regard to
  case, since on a case-insensitive volume `Assets/dist` is inside a
  missing `assets/`; on a case-sensitive filesystem that only also refuses
  a name differing from an input's in case. The export
  holds:
  `index.html`, wasm-bindgen's complete `--target web` output in `pkg/`
  (`game.js`, `game_bg.wasm`, `snippets/`), the asset folders at their
  content-root-relative paths, an `asset-index.txt` of those assets only, and
  `app/` with its own index when `app-dir` is set. A game's `web/` folder
  is copied into the export root with its dotfiles (styles, icons,
  `.well-known/`; a name the export holds or generates, `app` included, is
  refused without regard to case, as a case-insensitive volume would merge
  them), and its `web/index.html` replaces the default
  page; that page must import `./pkg/game.js`
  and set `<meta name="rge-asset-base" content="./">` and `<meta
  name="rge-app-base" content="./app/">`, so the export works under any URL
  path. Without `app-dir` the base still points at the missing `app/`, so
  `app://` loads fail as missing instead of reading the content.
- **`cargo rge ios`** (macOS with Xcode; elsewhere it stops with that
  message) builds the game's executable with `--features native` (plus
  `-F`) for `aarch64-apple-ios-sim`, or `aarch64-apple-ios` with
  `--device`, at `IPHONEOS_DEPLOYMENT_TARGET=15.0`. The executable is
  `--bin`, else the package's `default-run`, else its only binary;
  several without either is an error listing them. In the bundle it keeps
  its name unless that is one the bundle uses (`app`, `Info.plist`,
  `embedded.mobileprovision`, `_CodeSignature`, an asset folder's, in any
  case); then `-bin` is appended, and `CFBundleExecutable` says so. The
  export folder,
  `<target dir>/rge-ios/<package>/` by default (`--out`), follows the
  web export's ownership, checks, locks and stage, with the same marker,
  and holds `<package>.app`: the executable, `Info.plist`, the asset
  folders at their content-root-relative paths beside the executable
  (where the iOS host reads content), `app/` for `app-dir` (where it
  reads `app://`, [0074](0074-program-files-app-source.md)), and for a
  signed device build `embedded.mobileprovision`, with the decoded
  profile and its entitlements beside the bundle. No index is written:
  the host lists the bundle's folders. Top-level asset folders may not
  take the bundle's own names (`Info.plist`, `embedded.mobileprovision`,
  `_CodeSignature`, `app`), in any case.
  `[package.metadata.rge.ios]` sets `bundle-id` (default
  `dev.retrogameengine.<package>`, `_` as `-`; a placeholder),
  `label` (default the package name), `orientation` (`landscape`, both
  sides, by default; or `portrait`) and `build-number`
  (`CFBundleVersion`, default 1); the flags of the same names replace
  them. `CFBundleShortVersionString` is the package version's
  `major.minor.patch`, the form Apple accepts. The `Info.plist` keys are
  0027's. Simulator apps are signed ad hoc. Device apps are signed only
  when `IOS_SIGN_IDENTITY` and `IOS_PROVISIONING_PROFILE` are set: the
  profile is decoded (`security cms -D`) before the build and embedded.
  As in Xcode, the profile is a ceiling and the app declares what it
  signs, since profiles carry wildcards a device refuses in a signature
  (`application-identifier = TEAM.*`, `icloud-services = *`). rge signs
  a base it derives: `application-identifier` =
  `<ApplicationIdentifierPrefix>.<bundle id>`, the team identifier,
  `get-task-allow` as the profile has it, and `keychain-access-groups =
  [<that identifier>]` when the profile allows it. A game adds
  capabilities with its own plist, `[package.metadata.rge.ios]
  entitlements = "<path from the manifest's folder>"` (push as
  `aps-environment = development`, iCloud, app groups, shared keychains;
  a declared `keychain-access-groups` replaces the generated one, while
  the app and team identifiers stay rge's). Each declared key must be in
  the profile and be permitted by one of its choices (a profile string is
  one choice, an array's items are the choices, whatever the app-side
  type): each declared string equal to or matching a choice, each boolean
  equal, arrays non-empty. Listed keys, the ones games commonly declare
  (keychain and app groups, iCloud, push, associated domains, Wallet pass
  types, NFC formats, Game Center, `get-task-allow`), are also checked
  for Apple's documented type, and may hold neither a profile wildcard
  itself (`*`, `TEAM.*`) nor `*`, except where Apple defines such values:
  inside associated domains (`applinks:*.example.com`) and Wallet's
  `TEAM.*` pass types. Other keys are checked for permission only, as a
  string, boolean or array of them that may hold `*` only where the
  matching choice does; their shape is the developer's, and `codesign`
  or the install catches a wrong one. Anything else stops the run with the key and what the
  profile allows. Nothing else is taken from the profile, whose bytes are
  read once, decoded and embedded as that one snapshot. The plist, like
  the profile, may not lie in the export folder; it is read only for
  signed device builds. A profile whose
  `application-identifier` (exact, `TEAM.*` or `TEAM.com.example.*`)
  does not cover the bundle id is an error. Without both variables the
  app is left unsigned and the command says so. The profile may not lie
  in the export folder, which promotion empties. Signing happens in the
  stage, so a failed signature leaves the last app in place. The build
  lock is released once the bundle is complete; with `--run` the export
  folder's lock is kept until the installer has read the bundle, so
  another run cannot replace it mid-install. In the Simulator, `--run`
  first resolves one simulator from `xcrun simctl list devices
  available -j` to its UDID (`--simulator UDID`, or a name on the
  newest iOS runtime that has it, or by default the newest runtime's
  first simulator whose device type is an iPhone; a runtime older than
  iOS 15.0 is refused either way, before building) and names that UDID
  in `bootstatus -b`, `install` and `launch`, never `booted`, which is
  ambiguous with several booted simulators and empty with none. On a
  device it looks `IOS_DEVICE` up in `devicectl list devices` (by
  CoreDevice identifier, UDID or name; several matches are an error
  listing them): a device CoreDevice serves (iOS 17 and newer) gets
  `xcrun devicectl` with its identifier; one whose pairing state is
  `unsupported` (iOS 16 and older) gets `ios-deploy` with its hardware
  UDID, or an error asking for the UDID when devicectl reports none; a
  device devicectl does not list, or no `IOS_DEVICE`, gets `ios-deploy`
  when on the `PATH`; otherwise an error names both routes. All of it is
  decided before building;
  `--device --run` without signing is refused before building.
- **`--serve`** serves the export on 127.0.0.1:3000 (`--host`, `--port`)
  with tower-http's `ServeDir` on axum and tokio, the server bevy_cli uses:
  `HEAD`, `application/wasm`, `206` with `Content-Range`, and `416` with
  `bytes */<size>`, which ranged reads need ([0048](0048-honest-ranged-reads.md)).
  A hand-written server would need the same range rules kept correct by us.
- **`cargo rge apk`** replaces `scripts/android/build_apk.sh`. Settings come
  from `[package.metadata.rge.android]`: `app-id` (default
  `dev.retrogameengine.<package>`, reported as a placeholder), `label`
  (the package name), `orientation` (`sensorLandscape`), `targets`
  (`thumbv7neon-linux-androideabi` and `aarch64-linux-android`: 64-bit-only
  phones such as a Pixel 7 cannot install a 32-bit-only APK and Google Play
  requires 64-bit, at the cost of building twice; one triple per
  `lib/<abi>/`, ADR 0089; when Cargo's build fails because a target's
  standard library is missing (rustc's E0463 for `std`/`core`), the error
  after rustc's adds the `rustup target add` line for it and the targets
  not built yet; the tool never guesses which compiler Cargo uses),
  `no-compress` (endings aapt2 stores, ADR 0048) and `version-code` (an
  integer, default 1, never derived from semver; `versionName` is the
  package version). Flags override them and replace lists. The library is
  built with `--lib --features native` per target and taken from Cargo's
  messages, so `android.app.lib_name` follows `[lib] name`. Assets keep
  their content-root-relative paths under the APK's `assets/`, `app-dir`
  goes to `assets/app/` (ADR 0074), and one `asset-index.txt` covers both,
  since the `app://` source is a folder of the APK's content. aapt2 links
  the manifest (NativeActivity, no code, API 22 minimum, the newest
  installed platform, `android-<major>[.<minor>][-ext<N>]` by all three,
  as target), the zip crate adds the libraries (no Unix
  `zip`), then zipalign and apksigner; the signed APK is read back (indexed
  assets and libraries present, no-compress ones stored). The work
  happens in `<target>/rge-android/<package>/`, which the tool owns under
  the web export's rules (marker, lock, stage inside it, checked before
  anything is written), with the shared build lock held from the first
  `cargo build` until the libraries are in the APK. On Windows, aapt2
  names nested assets with `\` (`assets/assets\x.pak`, build-tools 37),
  which the device would not find; the rewrite that adds the libraries
  gives them `/`. Each library's `DT_NEEDED` entries are followed: one
  whose stub the NDK keeps for API 22 (`sysroot/usr/lib/<target>/22/`) is
  Android's; `libc++_shared.so`, which `cc` links for C++, and anything
  else the NDK's `sysroot/usr/lib/<target>/` or the build's output folder
  holds is bundled beside the game's; anything else is an error naming it
  and the ABI, as is any library name (the game's or a needed one) that
  Android 5.1's installer would skip: not `lib<name>.so`, or holding a
  character other than ASCII letters, digits and `+ , - . = _` (its
  `isFilenameSafe` rule; a path with folders is also looked up elsewhere
  by newer linkers). Every arm64-v8a library must have 16 KiB-aligned
  loadable segments, or the build stops naming it. After `aapt2 link`, the
  compiled `android.app.lib_name` is read back with `aapt2 dump xmltree`
  and must be the library name as a string: aapt2 compiles values such
  as `true`, `2048` or `0x1p4` as booleans and numbers, and NativeActivity
  would then load `libmain.so`. The
  APK goes to
  `--out` (default `<target>/rge-android/<package>.apk`) only on success,
  through a temporary file created exclusively in the destination's folder
  and renamed over it: only a regular `.apk` file is replaced, a link or
  folder there is refused, and nothing else beside it is touched.
  APKs are always signed with the development keystore
  (`ANDROID_DEBUG_KEYSTORE`, else `~/.android/debug.keystore`, created
  with `keytool`), `--release` included; release signing stays deferred.
  `--install`/`--run` use the SDK's `adb` (else the `PATH`), `--device`
  passes `-s`.
- **The NDK environment** is one builder shared by `apk` and `cargo rge
  android-cargo <cargo args>`, which runs any Cargo command with it and
  exits with Cargo's status; `scripts/android/cargo.sh` is a thin wrapper
  over the latter for this repository's CI and benchmarks. It is set on the
  Cargo child only and keeps the script's rules: the NDK's clang wrapper at
  API 22 as `CC_<triple>` and the linker, `llvm-ar` as `AR_<triple>`, each
  unless the caller set it; `CXX_<triple>` only when the caller set no C++
  compiler where `cc` reads first (hyphenated, underscored, `TARGET_CXX`,
  `CXX`); `-mthumb -mfpu=neon` last in both spellings of the thumbv7neon
  `CFLAGS`/`CXXFLAGS`. The SDK is `ANDROID_HOME`, `ANDROID_SDK_ROOT`, else
  Android Studio's per-OS folder; the NDK `ANDROID_NDK_HOME`,
  `ANDROID_NDK_ROOT`, else the newest under the SDK, and it must have the
  API 22 wrappers for every target, checked before building. On Windows the
  wrappers are `.cmd` and `apksigner` a `.bat`; every path is an argument,
  never shell text, so spaces work.
- **16 KiB pages.** The 64-bit library is linked with
  `-z max-page-size=16384`, given to the game crate's own rustc through
  `cargo rustc`: NDKs before r28 link aarch64 at 4 KiB, which Android 15+
  devices with 16 KiB pages refuse to load, and the flag costs nothing
  elsewhere. cargo-apk (`c34e836`) sets it through
  `CARGO_ENCODED_RUSTFLAGS`, which would replace the caller's `RUSTFLAGS`
  and config; 32-bit processes never run with 16 KiB pages. `android-cargo`
  passes arguments as given and leaves alignment to the NDK.
- **`cargo rge asset-index <dir>`** replaces `scripts/asset_index.sh`: the
  same lines, sorted by bytes, hidden entries skipped, but symbolic links
  followed (a link back to a folder it is inside is an error).

## Consequences

- A game needs `cargo install rge-cli` and wasm-bindgen for the browser, and
  nothing from this repository. A wasm-bindgen upgrade in a game's lockfile
  asks for a matching install before the next build.
- An export can be replaced partially, not atomically: a failure while
  swapping contents leaves a mixed folder until the next run. Replacing the
  whole folder in one rename was tried and dropped: every review round
  found a rarer case (concurrent runs, look-alike names, crashes mid-swap)
  needing more machinery beside the folder, where the tool does not own
  the files. Owning one folder, as trunk and bevy_cli do, keeps the rules
  checkable.
- Bundles contain only the declared folders: two members with an
  `assets/player.png` each bundle their own.
- The first publish of `rge-cli` needs an API token and then a trusted
  publisher, like any new crate (0102); `publish_crates.py` picks it up.
- The docs gallery keeps its own build (`build_wasm_gallery.sh`): its pages
  load `wasm/<example>/wasm_example.js` and share one asset tree, which an
  export per game would duplicate. Its wasm-bindgen version now comes from
  `Cargo.lock`.
- A game builds an APK with `cargo install rge-cli`, the SDK, an NDK and a
  JDK, on Linux, macOS or Windows. CI packages one on Linux and on Windows
  and checks the signed APK; launching it still needs a device.
- iOS packaging moved into `cargo rge ios`, and `scripts/ios/build_app.sh`
  is gone. Compared with the script, assets are given by the metadata
  (or `--assets`) relative to the content root, the shown version is the
  package's instead of a fixed `0.1.0`, `app-dir` is bundled, and the
  default simulator is whichever iPhone the newest runtime has instead
  of a fixed `iPhone 17`. CI launches a Simulator app; signing for and
  installing on a device are not exercised by CI.
- The docs teach a game in its own folder that depends on the published
  crates and is built with `cargo rge`; only the gallery's pages about the
  repository's own examples show commands for a clone.
