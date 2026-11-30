//! `cargo rge ios`: the game as an iOS app bundle, for the Simulator or a
//! device, without an Xcode project (ADR 0103, ADR 0027).
//!
//! The export folder, by default `<target dir>/rge-ios/<package>/`, is owned
//! by the tool like a web export (`export_dir.rs`) and holds one bundle:
//!
//! ```text
//! <package>.app/<bin>                    the game's executable (`engine::run!`)
//! <package>.app/Info.plist               plist.rs
//! <package>.app/assets/…                 each asset folder at its content-root-relative path
//! <package>.app/app/…                    app:// files, when app-dir is set (ADR 0074)
//! <package>.app/embedded.mobileprovision a signed device build's profile
//! <package>.*.plist                      the decoded profile and its entitlements
//! ```
//!
//! The iOS host reads content from the bundle, beside the executable, and
//! `app://` from its `app/` folder, so the asset paths a game loads on the
//! desktop name the same files in the app. No index is written: the host
//! lists the bundle's folders itself.
//!
//! A run checks everything it can before building (the platform, the
//! settings, the binary, the export folder, and with `--run` the simulator
//! or the device tools), builds the binary with `--features native` for
//! `aarch64-apple-ios-sim` or, with `--device`, `aarch64-apple-ios`, at the
//! deployment target iOS 15.0, under the build lock, assembles and signs the
//! bundle in the export folder's stage (`sign.rs`), releases the build
//! lock, and with `--run` installs and launches it (`simulator.rs`,
//! `install.rs`) while still holding the export folder's lock, so another
//! run cannot replace the bundle an installer is reading. A binary whose
//! name the bundle already uses (`app`, or an asset folder's) gets
//! `-bin` appended in the bundle.

mod entitlements;
mod install;
mod plist;
pub(crate) mod settings;
mod sign;
mod simulator;
mod tools;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use self::install::Installer;
use self::plist::{info_plist, Platform, MINIMUM_OS, MINIMUM_OS_VERSION};
use self::settings::{AppSettings, IosFlags};
use self::sign::{Signing, EMBEDDED_PROFILE, SIGNATURE_FOLDER};
use self::simulator::Simulator;
use self::tools::Step;
use crate::artifact::{CargoBuild, TargetSelection};
use crate::assets::{self, CopyPolicy, Hidden};
use crate::export_dir::ExportDir;
use crate::lock::BuildLock;
use crate::project::{AssetDir, PackageChoice, Project, APP_FOLDER};

/// The folder of Cargo's target directory that holds iOS exports.
pub(crate) const IOS_FOLDER_IN_TARGET: &str = "rge-ios";
/// The variable that sets the deployment target of Rust's Apple targets.
const DEPLOYMENT_TARGET_VARIABLE: &str = "IPHONEOS_DEPLOYMENT_TARGET";
/// The game's feature that turns `engine::run!` into the native `main`.
const NATIVE_FEATURE: &str = "native";
/// The bundle's property list.
const INFO_PLIST: &str = "Info.plist";
/// Appended to a binary's name when it would take a name the bundle uses.
const EXECUTABLE_SUFFIX: &str = "-bin";

/// What `cargo rge ios` was asked for.
#[derive(Debug, Clone, Default)]
pub(crate) struct IosOptions {
    pub(crate) package: PackageChoice,
    pub(crate) release: bool,
    /// Features besides `native`.
    pub(crate) features: Vec<String>,
    pub(crate) bin: Option<String>,
    pub(crate) assets: Vec<String>,
    pub(crate) out: Option<PathBuf>,
    pub(crate) flags: IosFlags,
    pub(crate) device: bool,
    /// A simulator's name or UDID.
    pub(crate) simulator: Option<String>,
    pub(crate) run: bool,
}

pub(crate) fn run(options: &IosOptions) -> Result<()> {
    if std::env::consts::OS != "macos" {
        bail!("cargo rge ios runs on macOS with Xcode: iOS apps are built and signed with Apple's tools");
    }
    let project = Project::load(&options.package)?;
    let app = AppSettings::resolve(
        &project.name,
        &project.version,
        project.settings.ios.as_ref(),
        &options.flags,
    )?;
    let bin = project.executable(options.bin.as_deref())?;
    let asset_dirs = project.asset_dirs(&options.assets)?;
    check_reserved(&asset_dirs)?;
    let executable = bundle_executable(&bin, &asset_dirs);
    let app_dir = project.app_dir()?;
    let platform = if options.device {
        Platform::Device
    } else {
        Platform::Simulator
    };
    let signing = Signing::choose(
        options.device,
        std::env::var(sign::IDENTITY_VARIABLE).ok(),
        std::env::var_os(sign::PROFILE_VARIABLE).map(PathBuf::from),
    );
    if options.device && options.run && signing == Signing::Unsigned {
        bail!(
            "--device --run needs a signed app: set {} and {}",
            sign::IDENTITY_VARIABLE,
            sign::PROFILE_VARIABLE
        );
    }
    if let Signing::Device { profile, .. } = &signing {
        if !profile.is_file() {
            bail!(
                "{} {} is not a file",
                sign::PROFILE_VARIABLE,
                profile.display()
            );
        }
    }
    // The game's entitlements, checked against the profile before the build.
    let declared_path = project
        .settings
        .ios
        .as_ref()
        .and_then(|ios| ios.entitlements.as_deref())
        .map(|path| project.manifest_dir.join(path));
    let prepared = signing.prepare(&app.bundle_id, declared_path.as_deref())?;
    // A missing simulator or installer should not cost a build.
    let target = match (options.run, options.device) {
        (false, _) => None,
        (true, false) => Some(RunTarget::Simulator(choose_simulator(
            options.simulator.as_deref(),
        )?)),
        (true, true) => {
            let device = std::env::var(install::DEVICE_VARIABLE)
                .ok()
                .filter(|id| !id.is_empty());
            let listed = device.as_ref().and_then(|_| install::devicectl_devices());
            let ios_deploy = tools::find_on_path("ios-deploy");
            Some(RunTarget::Device(install::choose(
                device.as_deref(),
                listed.as_deref(),
                ios_deploy.as_deref(),
            )?))
        }
    };
    eprintln!(
        "{}: {} for {}; content root {}; assets: {}",
        project.name,
        executable,
        platform.rust_target(),
        project.content_root.display(),
        if asset_dirs.is_empty() {
            "none".to_string()
        } else {
            asset_dirs
                .iter()
                .map(|dir| dir.relative.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    );

    let out = options.out.clone().unwrap_or_else(|| {
        project
            .target_dir
            .join(IOS_FOLDER_IN_TARGET)
            .join(&project.name)
    });
    let default_assets = project.default_asset_path(&options.assets);
    let mut sources: Vec<&Path> = asset_dirs.iter().map(|dir| dir.source.as_path()).collect();
    sources.extend(app_dir.as_deref());
    sources.extend(default_assets.as_deref());
    // Promotion would delete a profile or entitlements kept in the export
    // folder.
    if let Signing::Device { profile, .. } = &signing {
        sources.push(profile);
    }
    sources.extend(declared_path.as_deref());
    let out = ExportDir::check(
        &out,
        &sources,
        Some(&project.target_dir),
        IOS_FOLDER_IN_TARGET,
    )?;

    let mut features = vec![NATIVE_FEATURE.to_string()];
    features.extend(options.features.iter().cloned());
    let env = [(
        DEPLOYMENT_TARGET_VARIABLE.to_string(),
        MINIMUM_OS_VERSION.into(),
    )];
    // Held until the executable is copied: another run's build would
    // overwrite Cargo's copy. Always before the export folder's lock.
    let build_lock = BuildLock::acquire(&project.target_dir)?;
    let files = CargoBuild {
        project: &project,
        target: Some(platform.rust_target()),
        release: options.release,
        features: &features,
        selection: TargetSelection::Bin(bin.clone()),
        env: &env,
        rustc_flags: &[],
    }
    // A missing standard library ends in `MissingStd`, which names the
    // `rustup target add` line for this target.
    .run()?;
    let built = files
        .iter()
        .find(|file| file.file_name().is_some_and(|name| name == bin.as_str()))
        .with_context(|| format!("the build of {} produced no executable {bin}", project.name))?;

    let export = ExportDir::open(out)?;
    let avoid = export.avoid();
    let bundle_name = format!("{}.app", project.name);
    export.replace_with(|stage| {
        let bundle = stage.join(&bundle_name);
        fs::create_dir(&bundle).with_context(|| format!("creating {}", bundle.display()))?;
        let to = bundle.join(&executable);
        fs::copy(built, &to)
            .with_context(|| format!("copying {} to {}", built.display(), to.display()))?;
        assets::stage(&asset_dirs, &bundle, &avoid)?;
        if let Some(app_dir) = &app_dir {
            let policy = CopyPolicy {
                hidden: Hidden::Skip,
                avoid: &avoid,
            };
            assets::copy_tree(app_dir, &bundle.join(APP_FOLDER), policy)?;
        }
        let plist = bundle.join(INFO_PLIST);
        fs::write(&plist, info_plist(&app, &executable, platform))
            .with_context(|| format!("writing {}", plist.display()))?;
        signing.sign(&bundle, stage, &project.name, prepared.as_ref())
    })?;
    // The build lock is for Cargo's artifact, now copied. The export lock is
    // held until the installer has read the bundle, so another run cannot
    // replace it mid-install.
    drop(build_lock);
    let bundle = export.out.join(&bundle_name);
    if signing == Signing::Unsigned {
        eprintln!(
            "built {} unsigned; set {} and {} to sign it for a device",
            bundle.display(),
            sign::IDENTITY_VARIABLE,
            sign::PROFILE_VARIABLE
        );
    } else {
        eprintln!("built {}", bundle.display());
    }

    match target {
        None => {}
        Some(RunTarget::Simulator(simulator)) => {
            run_in_simulator(&simulator, &bundle, &app.bundle_id)?
        }
        Some(RunTarget::Device(installer)) => {
            for step in install::steps(&installer, &bundle, &app.bundle_id) {
                step.run()?;
            }
        }
    }
    export.finish();
    Ok(())
}

/// Where `--run` installs.
enum RunTarget {
    Simulator(Simulator),
    Device(Installer),
}

/// Boots `simulator`, installs `bundle` and launches `bundle_id`.
fn run_in_simulator(simulator: &Simulator, bundle: &Path, bundle_id: &str) -> Result<()> {
    eprintln!("simulator: {}", simulator.describe());
    let window = simulator::open_window(simulator);
    if let Err(error) = window.run() {
        eprintln!(
            "warning: could not open the Simulator window ({error:#}); the app runs without it"
        );
    }
    for step in simulator::launch_steps(simulator, bundle, bundle_id) {
        step.run()?;
    }
    eprintln!("Host reports go to stderr; to see them, relaunch with:");
    eprintln!(
        "  xcrun simctl launch --console --terminate-running-process {} {bundle_id}",
        simulator.udid
    );
    Ok(())
}

/// The simulator `wanted` names, or the default one, from `simctl`.
fn choose_simulator(wanted: Option<&str>) -> Result<Simulator> {
    let list = Step::new(
        "xcrun",
        vec![
            "simctl".into(),
            "list".into(),
            "devices".into(),
            "available".into(),
            "-j".into(),
        ],
    )
    .output()?;
    simulator::choose(&simulator::parse(&list)?, wanted, &MINIMUM_OS)
}

/// The names the bundle's root holds besides the asset folders and the
/// executable, compared without case, since a case-insensitive volume would
/// merge them.
const RESERVED: [&str; 4] = [INFO_PLIST, EMBEDDED_PROFILE, SIGNATURE_FOLDER, APP_FOLDER];

/// Refuses asset folders that would take one of the [`RESERVED`] names.
fn check_reserved(dirs: &[AssetDir]) -> Result<()> {
    for dir in dirs {
        let top = dir.relative.split('/').next().unwrap_or_default();
        if RESERVED.iter().any(|name| name.eq_ignore_ascii_case(top)) {
            bail!(
                "asset directory {:?}: `{top}` is reserved in an iOS app; rename the folder",
                dir.relative
            );
        }
    }
    Ok(())
}

/// The executable's name in the bundle (`CFBundleExecutable`): the binary's
/// own, unless that is a [`RESERVED`] name or an asset folder's (a binary
/// named `app` beside `app/`), then with [`EXECUTABLE_SUFFIX`] until free.
fn bundle_executable(bin: &str, dirs: &[AssetDir]) -> String {
    let taken = |name: &str| {
        RESERVED
            .iter()
            .any(|reserved| reserved.eq_ignore_ascii_case(name))
            || dirs.iter().any(|dir| {
                dir.relative
                    .split('/')
                    .next()
                    .is_some_and(|top| top.eq_ignore_ascii_case(name))
            })
    };
    let mut name = bin.to_string();
    while taken(&name) {
        name.push_str(EXECUTABLE_SUFFIX);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(relative: &str) -> AssetDir {
        AssetDir {
            relative: relative.into(),
            source: PathBuf::from(relative),
        }
    }

    #[test]
    fn the_bundles_own_names_are_reserved_in_any_case() {
        assert!(check_reserved(&[dir("assets"), dir("music/x")]).is_ok());
        for taken in [
            "App/x",
            "info.plist",
            "_codesignature",
            "Embedded.mobileprovision",
        ] {
            let error = check_reserved(&[dir(taken)]).unwrap_err().to_string();
            assert!(error.contains("reserved"), "{error}");
        }
    }

    #[test]
    fn the_executable_never_takes_a_name_the_bundle_uses() {
        assert_eq!(bundle_executable("game", &[dir("assets")]), "game");
        assert_eq!(bundle_executable("app", &[]), "app-bin");
        assert_eq!(bundle_executable("App", &[]), "App-bin");
        assert_eq!(
            bundle_executable("assets", &[dir("assets/x")]),
            "assets-bin"
        );
        assert_eq!(
            bundle_executable("music", &[dir("music"), dir("music-bin")]),
            "music-bin-bin"
        );
    }
}
