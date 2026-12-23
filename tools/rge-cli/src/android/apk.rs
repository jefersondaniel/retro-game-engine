//! `cargo rge apk`: the game as a development-signed Android APK (ADR 0103).
//!
//! In order, so that a wrong setting or a missing tool costs no build:
//!
//! 1. the game, its asset folders, its APK settings (`settings.rs`) and its
//!    launcher icon (`icon.rs`);
//! 2. the SDK, the NDK and that the NDK links every target at API 22
//!    (`toolchain.rs`), and the output path;
//! 3. `cargo build --lib --features native` per target, with the NDK
//!    environment (`ndk_env.rs`) on the Cargo child only, taking the `.so`
//!    from Cargo's messages: its name is the manifest's `android.app.lib_name`.
//!    The 64-bit library is linked with 16 KiB page alignment
//!    (`target.rs`), through `cargo rustc` for that one crate. The build
//!    lock (`lock.rs`) is held from here until the libraries are in the APK;
//! 4. in the work folder's stage (`output.rs`), `assets/` with each asset
//!    folder at its content-root-relative path (so `assets/player.png` is
//!    `assets/assets/player.png` in the APK), the `app://` folder at
//!    `assets/app/` (ADR 0074), and one `asset-index.txt` over both, which
//!    the APK source answers listings from (ADR 0039);
//! 5. the manifest (`manifest.rs`), `aapt2`, the libraries, `zipalign`,
//!    `apksigner` and a read-back check (`package.rs`);
//! 6. only then the stage becomes the work folder's contents and a copy of
//!    the signed APK replaces the one at `--out`; a failed run leaves both
//!    as they were.
//!
//! Shared libraries the game library needs are bundled beside it when the
//! NDK ships them (`libc++_shared.so`) and refused when Android does not
//! provide them either (`libraries.rs`).
//!
//! `--install` and `--run` use `adb` on the work folder's copy, while its
//! lock is held, so a concurrent run cannot swap the APK being installed;
//! `--device SERIAL` picks the device.
//! The APK is always signed with the debug key, even with `--release`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::icon::{self, AppIcon, IconFlags};
use super::libraries::{self, LibrarySources};
use super::manifest::{self, ACTIVITY};
use super::ndk_env::{self, MIN_API};
use super::output::{ApkFile, ANDROID_IN_TARGET};
use super::package::{self, Library, APK_ASSETS};
use super::settings::{ApkFlags, ApkSettings, DEFAULT_APP_ID_PREFIX};
use super::target::AndroidTarget;
use super::toolchain::{self, process_env, HostOs, Ndk, Sdk};
use crate::artifact::{CargoBuild, MissingStd, TargetSelection};
use crate::export_dir::ExportDir;
use crate::lock::{self, BuildLock};
use crate::project::{PackageChoice, Project, APP_FOLDER};
use crate::{asset_index, assets};

/// The feature every game turns on for the native hosts.
const NATIVE_FEATURE: &str = "native";
/// The signed APK's name in the work folder.
const SIGNED: &str = "signed.apk";
/// The logcat tag the engine's Android host writes to.
const LOG_TAG: &str = "engine";

/// What `cargo rge apk` was asked for.
#[derive(Debug, Clone)]
pub(crate) struct ApkOptions {
    pub(crate) package: PackageChoice,
    pub(crate) release: bool,
    pub(crate) features: Vec<String>,
    pub(crate) assets: Vec<String>,
    pub(crate) flags: ApkFlags,
    pub(crate) icon: IconFlags,
    pub(crate) out: Option<PathBuf>,
    /// `adb install -r` the APK.
    pub(crate) install: bool,
    /// Start it after installing (implies `install`).
    pub(crate) run: bool,
    /// `adb -s SERIAL`.
    pub(crate) device: Option<String>,
}

pub(crate) fn run(options: &ApkOptions) -> Result<()> {
    let project = Project::load(&options.package)?;
    let settings = ApkSettings::resolve(
        &project.name,
        &project.version,
        project.settings.android.as_ref(),
        &options.flags,
    )?;
    let icon = AppIcon::resolve(
        &project.manifest_dir,
        project.settings.android.as_ref(),
        &options.icon,
    )?;
    let asset_dirs = project.asset_dirs(&options.assets)?;
    let app_dir = project.app_dir()?;
    eprintln!(
        "{} {}: content root {}; assets: {}; targets: {}",
        project.name,
        project.version,
        project.content_root.display(),
        if asset_dirs.is_empty() {
            "none".to_string()
        } else {
            asset_dirs
                .iter()
                .map(|dir| dir.relative.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        },
        settings
            .targets
            .iter()
            .map(|target| target.triple())
            .collect::<Vec<_>>()
            .join(", ")
    );
    if settings.app_id_is_default {
        eprintln!(
            "note: application id {} is the {DEFAULT_APP_ID_PREFIX}.* placeholder; set app-id in [package.metadata.rge.android] before sharing the APK",
            settings.app_id
        );
    }

    // Before compiling: a missing tool or a wrong --out should not cost a build.
    let host = HostOs::current();
    let sdk = Sdk::find(&process_env, host)?;
    let ndk = Ndk::find(&process_env, host)?;
    ndk.check_api(&settings.targets, MIN_API)?;
    let android_dir = project.target_dir.join(ANDROID_IN_TARGET);
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| android_dir.join(format!("{}.apk", project.name)));
    let default_assets = project.default_asset_path(&options.assets);
    let mut sources: Vec<&Path> = asset_dirs.iter().map(|dir| dir.source.as_path()).collect();
    sources.extend(app_dir.as_deref());
    sources.extend(default_assets.as_deref());
    // Checks only, writing nothing. The work folder is the tool's own; the
    // target-directory check still refuses it when a link resolves it
    // elsewhere in Cargo's target directory, such as the lock folder.
    let work_dir = ExportDir::check(
        &android_dir.join(&project.name),
        &sources,
        Some(&project.target_dir),
        ANDROID_IN_TARGET,
    )?;
    let lock_folder = lock::lock_folder(&project.target_dir);
    let apk = ApkFile::new(&out, &[&work_dir, &lock_folder], &sources)?;

    // Held until the libraries are in the APK: another run's build would
    // overwrite the same .so (lock.rs). Always before the work folder's lock.
    let build_lock = BuildLock::acquire(&project.target_dir)?;

    let env = ndk_env::cargo_env(&ndk, MIN_API, &process_env);
    let mut features = vec![NATIVE_FEATURE.to_string()];
    features.extend(options.features.iter().cloned());
    let mut libraries = Vec::new();
    let mut lib_name: Option<String> = None;
    for (index, target) in settings.targets.iter().enumerate() {
        let build = CargoBuild {
            project: &project,
            target: Some(target.triple()),
            release: options.release,
            features: &features,
            selection: TargetSelection::Lib,
            env: &env,
            rustc_flags: target.link_flags(),
        }
        .run();
        let files = match build {
            Ok(files) => files,
            Err(error) => {
                return Err(match error.downcast_ref::<MissingStd>() {
                    Some(missing) => anyhow::anyhow!(missing_std_hint(
                        &missing.triple,
                        &settings.targets[index + 1..]
                    )),
                    None => error,
                })
            }
        };
        let (file, name) = shared_library(&files).with_context(|| {
            format!(
                "the build of {} for {} produced no lib*.so; its [lib] needs crate-type = [\"cdylib\", \"rlib\"]",
                project.name,
                target.triple()
            )
        })?;
        match &lib_name {
            Some(first) if *first != name => {
                bail!("the library is lib{first}.so for one target and lib{name}.so for another")
            }
            _ => lib_name = Some(name.clone()),
        }
        let file_name = format!("lib{name}.so");
        if let Err(rule) = libraries::check_installable_name(&file_name) {
            bail!(
                "the game library {file_name} cannot be installed: {rule}; give [lib] another name"
            );
        }
        let sources = LibrarySources {
            sysroot: ndk.sysroot_lib(*target),
            api: MIN_API,
            abi: target.abi(),
        };
        let needed_libraries = libraries::bundled(&file, &sources)?;
        if target.needs_large_pages() {
            for library in needed_libraries.iter().chain([&file]) {
                libraries::check_large_pages(library, target.abi())?;
            }
        }
        for needed in needed_libraries {
            let needed_name = needed
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            eprintln!("bundling {needed_name} for {}", target.abi());
            libraries.push(Library {
                file: needed,
                entry: format!("lib/{}/{needed_name}", target.abi()),
            });
        }
        libraries.push(Library {
            file,
            entry: format!("lib/{}/lib{name}.so", target.abi()),
        });
    }
    let lib_name = lib_name.expect("settings hold at least one target");

    let keytool = toolchain::keytool(&process_env, host);
    let keystore = toolchain::debug_keystore(&process_env, host)?;
    let work = ExportDir::open(work_dir)?;
    let avoid = work.avoid();
    work.replace_with(|staging| {
        let assets_root = staging.join(APK_ASSETS);
        assets::stage(&asset_dirs, &assets_root, &avoid)?;
        let mut folders: Vec<&str> = asset_dirs.iter().map(|dir| dir.relative.as_str()).collect();
        if let Some(app_dir) = &app_dir {
            let policy = assets::CopyPolicy {
                hidden: assets::Hidden::Skip,
                avoid: &avoid,
            };
            assets::copy_tree(app_dir, &assets_root.join(APP_FOLDER), policy)?;
            folders.push(APP_FOLDER);
        }
        fs::create_dir_all(&assets_root)
            .with_context(|| format!("creating {}", assets_root.display()))?;
        let indexed = asset_index::collect(&assets_root, &folders)?;
        asset_index::write(&assets_root, &indexed)?;

        let manifest_path = staging.join("AndroidManifest.xml");
        let icon_resource = icon.as_ref().map(|_| icon::RESOURCE);
        let manifest = manifest::render(&settings, &lib_name, sdk.platform_api, icon_resource);
        fs::write(&manifest_path, manifest)
            .with_context(|| format!("writing {}", manifest_path.display()))?;
        let resources = match &icon {
            Some(icon) => {
                let folder = staging.join("res");
                icon.write_resources(&folder)?;
                let compiled = staging.join("res.zip");
                package::compile_resources(&sdk, &folder, &compiled)?;
                Some(compiled)
            }
            None => None,
        };
        let linked = staging.join("linked.apk");
        let unsigned = staging.join("unsigned.apk");
        let aligned = staging.join("aligned.apk");
        let signed = staging.join(SIGNED);
        package::link(
            &sdk,
            &manifest_path,
            &assets_root,
            resources.as_deref(),
            &settings.no_compress,
            &linked,
        )?;
        // aapt2 decides the value's type: `true` or `2048` would not stay
        // a name, and NativeActivity would load libmain.so.
        package::check_compiled_lib_name(&sdk, &linked, &lib_name)?;
        package::add_libraries(&linked, &libraries, &unsigned, host == HostOs::Windows)?;
        package::align_and_sign(&sdk, &keytool, &keystore, &unsigned, &aligned, &signed)?;
        for ending in package::check(&signed, &indexed, &libraries, &settings.no_compress)? {
            eprintln!("warning: no-compress {ending:?} matched no asset");
        }
        // The intermediate APKs are each as big as the result; only the
        // signed one is kept.
        for intermediate in [&linked, &unsigned, &aligned] {
            fs::remove_file(intermediate)
                .with_context(|| format!("removing {}", intermediate.display()))?;
        }
        Ok(())
    })?;
    // The libraries are read: another run may build now. The work folder
    // stays locked, so the APK adb installs below is this run's.
    drop(build_lock);
    let signed = work.out.join(SIGNED);
    apk.write(&signed)?;
    eprintln!(
        "APK: {} ({}, signed with the development key {}; not for store release)",
        apk.path.display(),
        settings.app_id,
        keystore.display()
    );

    if options.install || options.run {
        let adb = sdk.adb();
        let mut device = Vec::new();
        if let Some(serial) = &options.device {
            device = vec!["-s".into(), serial.into()];
        }
        let mut install = device.clone();
        install.extend(["install".into(), "-r".into(), signed.clone().into()]);
        package::run(&adb, &install)?;
        if options.run {
            let mut start = device.clone();
            start.extend([
                "shell".into(),
                "am".into(),
                "start".into(),
                "-n".into(),
                format!("{}/{ACTIVITY}", settings.app_id).into(),
            ]);
            package::run(&adb, &start)?;
            let serial = options
                .device
                .as_ref()
                .map(|serial| format!(" -s {serial}"))
                .unwrap_or_default();
            println!("Logs: adb{serial} logcat -s {LOG_TAG}");
        }
    }
    drop(work.finish());
    Ok(())
}

/// A build that failed for want of `failed`'s standard library, as an
/// error that names it and the targets after it not built yet, so one
/// `rustup target add` line covers the run.
fn missing_std_hint(failed: &str, remaining: &[AndroidTarget]) -> String {
    let mut triples = vec![failed.to_string()];
    for target in remaining {
        let triple = target.triple().to_string();
        if !triples.contains(&triple) {
            triples.push(triple);
        }
    }
    format!(
        "the Rust standard library for {failed} is not installed; run `rustup target add {}`",
        triples.join(" ")
    )
}

/// The `lib<name>.so` among a build's files, and `<name>`.
fn shared_library(files: &[PathBuf]) -> Option<(PathBuf, String)> {
    files.iter().find_map(|file| {
        let name = file.file_name()?.to_str()?;
        let stem = name.strip_prefix("lib")?.strip_suffix(".so")?;
        Some((file.clone(), stem.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_missing_std_hint_names_the_targets_not_built_yet() {
        assert_eq!(
            missing_std_hint("thumbv7neon-linux-androideabi", &[AndroidTarget::Aarch64]),
            "the Rust standard library for thumbv7neon-linux-androideabi is not installed; run `rustup target add thumbv7neon-linux-androideabi aarch64-linux-android`"
        );
        assert!(
            missing_std_hint("aarch64-linux-android", &[]).ends_with("add aarch64-linux-android`")
        );
    }

    #[test]
    fn the_library_name_comes_from_the_built_file() {
        let files = [
            PathBuf::from("/t/thumbv7neon-linux-androideabi/debug/libruntime.rlib"),
            PathBuf::from("/t/thumbv7neon-linux-androideabi/debug/libruntime.so"),
        ];
        let (file, name) = shared_library(&files).unwrap();
        assert_eq!(file, files[1]);
        assert_eq!(name, "runtime");
        assert!(shared_library(&files[..1]).is_none());
    }
}
