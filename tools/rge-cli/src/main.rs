//! `cargo-rge`: builds and packages games made with `rge-engine`
//! (ADR 0103).
//!
//! Installed with `cargo install rge-cli`, it runs as `cargo rge <command>`
//! (Cargo then passes `rge` as the first argument, which is dropped here) or
//! as `cargo-rge <command>`. Commands:
//!
//! - `web`: a browser build in one directory, optionally served (`web.rs`);
//! - `apk`: a development-signed Android APK, optionally installed and
//!   started (`android/apk.rs`);
//! - `android-cargo`: Cargo with the Android NDK's tools configured
//!   (`android/cargo_wrapper.rs`);
//! - `ios`: an iOS app bundle for the Simulator or a device, optionally run
//!   (`ios/`);
//! - `asset-index`: writes `asset-index.txt` for a content directory
//!   (`asset_index.rs`).
//!
//! Choosing the game, its content root and metadata is `project.rs`; copying
//! assets is `assets.rs`; running Cargo and reading what it built is
//! `artifact.rs`. Those are shared by every packaging command. The tool
//! depends on no engine crate: it drives Cargo, wasm-bindgen, the Android
//! SDK's tools and Xcode's as programs.

mod android;
mod artifact;
mod asset_index;
mod assets;
mod export_dir;
mod ios;
mod lock;
mod project;
mod serve;
mod wasm_bindgen;
mod web;

#[cfg(test)]
mod test_dir;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use crate::android::apk::ApkOptions;
use crate::android::icon::IconFlags;
use crate::android::settings::ApkFlags;
use crate::ios::settings::IosFlags;
use crate::project::PackageChoice;

/// The name Cargo puts before the arguments of `cargo rge …`.
const CARGO_SUBCOMMAND: &str = "rge";

#[derive(Debug, Parser)]
#[command(name = "cargo-rge", bin_name = "cargo rge", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build the game for the browser into one directory, and optionally serve it.
    Web(WebArgs),
    /// Build the game as a development-signed Android APK, and optionally
    /// install and start it.
    Apk(ApkArgs),
    /// Run cargo with the Android NDK's compilers and linker configured,
    /// passing every argument on (for example `build --target
    /// aarch64-linux-android --lib`).
    AndroidCargo {
        /// The cargo command and its arguments.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        arguments: Vec<OsString>,
    },
    /// Build the game as an iOS app (on macOS with Xcode), and optionally run it.
    Ios(IosArgs),
    /// Write asset-index.txt at the root of a content directory.
    AssetIndex {
        /// The directory to index (the web asset root, for example).
        dir: PathBuf,
    },
}

/// Which package of which workspace.
#[derive(Debug, Args)]
struct PackageArgs {
    /// The game's Cargo.toml, or its workspace's.
    #[arg(long, value_name = "PATH")]
    manifest_path: Option<PathBuf>,
    /// The game's package, when the workspace has several.
    #[arg(short, long, value_name = "NAME")]
    package: Option<String>,
}

#[derive(Debug, Args)]
struct WebArgs {
    #[command(flatten)]
    package: PackageArgs,
    /// Build with the release profile.
    #[arg(long)]
    release: bool,
    /// Features of the game to enable (none by default).
    #[arg(long, short = 'F', value_name = "FEATURES")]
    features: Vec<String>,
    /// The export folder [default: <target dir>/rge-web/<package>]. rge
    /// empties and rewrites this folder; don't keep your own files in it.
    #[arg(long, value_name = "DIR")]
    out: Option<PathBuf>,
    /// A content-root-relative directory to bundle, instead of the
    /// manifest's `assets` (repeatable).
    #[arg(long = "assets", value_name = "DIR")]
    assets: Vec<String>,
    /// The wasm-bindgen executable [default: wasm-bindgen on the PATH].
    #[arg(long, value_name = "PATH")]
    wasm_bindgen: Option<PathBuf>,
    /// Serve the export after building it.
    #[arg(long)]
    serve: bool,
    /// The port to serve on.
    #[arg(long, default_value_t = 3000, requires = "serve")]
    port: u16,
    /// The address to serve on.
    #[arg(long, default_value = "127.0.0.1", requires = "serve")]
    host: String,
}

#[derive(Debug, Args)]
struct ApkArgs {
    #[command(flatten)]
    package: PackageArgs,
    /// Build with the release profile. The APK is still signed with the
    /// development key.
    #[arg(long)]
    release: bool,
    /// Features of the game to enable besides `native`.
    #[arg(long, short = 'F', value_name = "FEATURES")]
    features: Vec<String>,
    /// A Rust target to build, one per ABI (repeatable; replaces the
    /// default) [default: thumbv7neon-linux-androideabi and
    /// aarch64-linux-android; also armv7-linux-androideabi].
    #[arg(long = "target", value_name = "TRIPLE")]
    targets: Vec<String>,
    /// A content-root-relative directory to bundle, instead of the
    /// manifest's `assets` (repeatable).
    #[arg(long = "assets", value_name = "DIR")]
    assets: Vec<String>,
    /// Store assets ending in EXT uncompressed, so the engine can seek and
    /// map them (repeatable; replaces the manifest's list).
    #[arg(long = "no-compress", value_name = "EXT")]
    no_compress: Vec<String>,
    /// The application id [default: dev.retrogameengine.<package>, a
    /// placeholder].
    #[arg(long, value_name = "ID")]
    app_id: Option<String>,
    /// The launcher label [default: the package name].
    #[arg(long, value_name = "TEXT")]
    label: Option<String>,
    /// The activity's screen orientation [default: sensorLandscape].
    #[arg(long, value_name = "VALUE")]
    orientation: Option<String>,
    /// android:versionCode, an integer raised per release [default: 1].
    #[arg(long, value_name = "N")]
    version_code: Option<u32>,
    /// The launcher icon, a square PNG such as 192x192. An icon flag
    /// replaces all the manifest's icon settings [default: Android's own].
    #[arg(long, value_name = "PNG")]
    icon: Option<PathBuf>,
    /// The adaptive icon's foreground for Android 8 and newer, a square PNG
    /// such as 432x432, transparent around the picture.
    #[arg(long, value_name = "PNG")]
    icon_foreground: Option<PathBuf>,
    /// The color behind the adaptive icon's foreground.
    #[arg(long, value_name = "#RRGGBB")]
    icon_background: Option<String>,
    /// The APK to write [default: <target dir>/rge-android/<package>.apk].
    #[arg(long, value_name = "PATH")]
    out: Option<PathBuf>,
    /// Install the APK with adb (replacing an installed copy).
    #[arg(long)]
    install: bool,
    /// Install the APK and start it.
    #[arg(long)]
    run: bool,
    /// The adb serial of the device to use.
    #[arg(long, value_name = "SERIAL")]
    device: Option<String>,
}

#[derive(Debug, Args)]
struct IosArgs {
    #[command(flatten)]
    package: PackageArgs,
    /// Build with the release profile.
    #[arg(long)]
    release: bool,
    /// Features of the game to enable besides `native`.
    #[arg(long, short = 'F', value_name = "FEATURES")]
    features: Vec<String>,
    /// The binary to package [default: the package's default-run, or its
    /// only binary].
    #[arg(long, value_name = "NAME")]
    bin: Option<String>,
    /// A content-root-relative directory to bundle, instead of the
    /// manifest's `assets` (repeatable).
    #[arg(long = "assets", value_name = "DIR")]
    assets: Vec<String>,
    /// The bundle identifier [default: dev.retrogameengine.<package>, a
    /// placeholder].
    #[arg(long, value_name = "ID")]
    bundle_id: Option<String>,
    /// The home-screen name [default: the package name].
    #[arg(long, value_name = "TEXT")]
    label: Option<String>,
    /// landscape or portrait [default: landscape].
    #[arg(long, value_name = "VALUE")]
    orientation: Option<String>,
    /// CFBundleVersion, an integer raised per upload [default: 1].
    #[arg(long, value_name = "N")]
    build_number: Option<u32>,
    /// Build for a physical device (aarch64-apple-ios), signed with
    /// IOS_SIGN_IDENTITY and IOS_PROVISIONING_PROFILE when both are set.
    #[arg(long)]
    device: bool,
    /// The simulator for --run, by name or UDID [default: the newest iOS
    /// runtime's first iPhone].
    #[arg(long, value_name = "NAME|UDID", conflicts_with = "device")]
    simulator: Option<String>,
    /// The export folder [default: <target dir>/rge-ios/<package>]. rge
    /// empties and rewrites this folder; don't keep your own files in it.
    #[arg(long, value_name = "DIR")]
    out: Option<PathBuf>,
    /// Install and launch the app: in the Simulator, or with --device on the
    /// connected device (ios-deploy, or devicectl with IOS_DEVICE).
    #[arg(long)]
    run: bool,
}

/// The process arguments without the `rge` Cargo adds for `cargo rge`.
fn arguments(mut arguments: Vec<OsString>) -> Vec<OsString> {
    if arguments
        .get(1)
        .is_some_and(|first| first == CARGO_SUBCOMMAND)
    {
        arguments.remove(1);
    }
    arguments
}

fn main() -> ExitCode {
    let cli = Cli::parse_from(arguments(std::env::args_os().collect()));
    let result = match cli.command {
        Command::AndroidCargo { arguments } => android::cargo_wrapper::run(&arguments),
        Command::Apk(args) => android::apk::run(&apk_options(args)).map(|()| ExitCode::SUCCESS),
        Command::Web(args) => web::run(&web::WebOptions {
            package: PackageChoice {
                manifest_path: args.package.manifest_path,
                package: args.package.package,
            },
            release: args.release,
            features: args.features,
            out: args.out,
            assets: args.assets,
            wasm_bindgen: args.wasm_bindgen,
            serve: args.serve.then_some((args.host, args.port)),
        })
        .map(|()| ExitCode::SUCCESS),
        Command::Ios(args) => ios::run(&ios::IosOptions {
            package: PackageChoice {
                manifest_path: args.package.manifest_path,
                package: args.package.package,
            },
            release: args.release,
            features: args.features,
            bin: args.bin,
            assets: args.assets,
            out: args.out,
            flags: IosFlags {
                bundle_id: args.bundle_id,
                label: args.label,
                orientation: args.orientation,
                build_number: args.build_number,
            },
            device: args.device,
            simulator: args.simulator,
            run: args.run,
        })
        .map(|()| ExitCode::SUCCESS),
        Command::AssetIndex { dir } => asset_index::run(&dir).map(|()| ExitCode::SUCCESS),
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn apk_options(args: ApkArgs) -> ApkOptions {
    ApkOptions {
        package: PackageChoice {
            manifest_path: args.package.manifest_path,
            package: args.package.package,
        },
        release: args.release,
        features: args.features,
        assets: args.assets,
        flags: ApkFlags {
            app_id: args.app_id,
            label: args.label,
            orientation: args.orientation,
            targets: args.targets,
            no_compress: args.no_compress,
            version_code: args.version_code,
        },
        icon: IconFlags {
            icon: args.icon,
            foreground: args.icon_foreground,
            background: args.icon_background,
        },
        out: args.out,
        install: args.install,
        run: args.run,
        device: args.device,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn parse(line: &[&str]) -> Result<Cli, clap::Error> {
        let line: Vec<OsString> = line.iter().map(OsString::from).collect();
        Cli::try_parse_from(arguments(line))
    }

    #[test]
    fn runs_as_a_cargo_subcommand_and_directly() {
        for line in [
            &["cargo-rge", "rge", "asset-index", "site"][..],
            &["cargo-rge", "asset-index", "site"][..],
        ] {
            let cli = parse(line).unwrap();
            assert!(matches!(cli.command, Command::AssetIndex { dir } if dir == Path::new("site")));
        }
    }

    #[test]
    fn ios_options_parse() {
        let cli = parse(&[
            "cargo-rge",
            "rge",
            "ios",
            "-p",
            "game",
            "--bin",
            "game-main",
            "--simulator",
            "iPhone 17",
            "--build-number",
            "12",
            "--orientation",
            "portrait",
            "--run",
        ])
        .unwrap();
        let Command::Ios(args) = cli.command else {
            panic!("not ios");
        };
        assert_eq!(args.bin.as_deref(), Some("game-main"));
        assert_eq!(args.simulator.as_deref(), Some("iPhone 17"));
        assert_eq!(args.build_number, Some(12));
        assert!(args.run && !args.device);
        // A simulator means nothing for a device build.
        assert!(parse(&["cargo-rge", "ios", "--device", "--simulator", "x"]).is_err());
        assert!(parse(&["cargo-rge", "ios", "--build-number", "x"]).is_err());
    }

    #[test]
    fn web_options_parse() {
        let cli = parse(&[
            "cargo-rge",
            "rge",
            "web",
            "-p",
            "game",
            "--release",
            "--assets",
            "a",
            "--assets",
            "b",
            "--serve",
            "--port",
            "8080",
        ])
        .unwrap();
        let Command::Web(args) = cli.command else {
            panic!("not web");
        };
        assert_eq!(args.package.package.as_deref(), Some("game"));
        assert!(args.release && args.serve);
        assert_eq!(args.assets, ["a", "b"]);
        assert_eq!((args.host.as_str(), args.port), ("127.0.0.1", 8080));
        // A port means nothing without --serve.
        assert!(parse(&["cargo-rge", "web", "--port", "8080"]).is_err());
        assert!(parse(&["cargo-rge", "web"]).is_ok());
    }

    #[test]
    fn apk_options_parse() {
        let cli = parse(&[
            "cargo-rge",
            "rge",
            "apk",
            "-p",
            "game",
            "--target",
            "aarch64-linux-android",
            "--target",
            "thumbv7neon-linux-androideabi",
            "--no-compress",
            "pak",
            "--version-code",
            "4",
            "--icon",
            "icon.png",
            "--icon-foreground",
            "front.png",
            "--icon-background",
            "#1e2933",
            "--run",
            "--device",
            "emulator-5554",
        ])
        .unwrap();
        let Command::Apk(args) = cli.command else {
            panic!("not apk");
        };
        let options = apk_options(args);
        assert_eq!(options.package.package.as_deref(), Some("game"));
        assert_eq!(options.flags.targets.len(), 2);
        assert_eq!(options.flags.no_compress, ["pak"]);
        assert_eq!(options.flags.version_code, Some(4));
        assert_eq!(options.icon.icon.as_deref(), Some(Path::new("icon.png")));
        assert_eq!(
            options.icon.foreground.as_deref(),
            Some(Path::new("front.png"))
        );
        assert_eq!(options.icon.background.as_deref(), Some("#1e2933"));
        assert!(options.run && !options.install);
        assert_eq!(options.device.as_deref(), Some("emulator-5554"));
    }

    #[test]
    fn android_cargo_passes_every_argument_on() {
        let cli = parse(&[
            "cargo-rge",
            "rge",
            "android-cargo",
            "build",
            "--target",
            "aarch64-linux-android",
            "-p",
            "clear-color",
            "--features",
            "native",
            "--help",
        ])
        .unwrap();
        let Command::AndroidCargo { arguments } = cli.command else {
            panic!("not android-cargo");
        };
        assert_eq!(
            arguments,
            [
                "build",
                "--target",
                "aarch64-linux-android",
                "-p",
                "clear-color",
                "--features",
                "native",
                "--help"
            ]
        );
        assert!(parse(&["cargo-rge", "android-cargo"]).is_err());
    }
}
