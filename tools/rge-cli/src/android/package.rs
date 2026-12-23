//! Turning a staged APK folder into a signed APK with the SDK's tools.
//!
//! [`link`] runs `aapt2 link` over the manifest and the staged `assets/`
//! (`-0 <ending>` per no-compress ending, so those assets are stored and the
//! engine can seek and map them, ADR 0048 and ADR 0098), with the resources
//! [`compile_resources`] prepared when the app has an icon. [`add_libraries`]
//! adds `lib/<abi>/lib<name>.so` with a Rust ZIP writer, so packaging needs
//! no Unix `zip`. [`align_and_sign`] runs `zipalign -p -f 4` and `apksigner`
//! with the development keystore, creating it with `keytool` when missing.
//! [`check`] reads the signed APK back: every indexed asset and library is
//! there, and the no-compress ones are stored, so an aapt2 rule that skips a
//! file or compresses one is an error here and not on the device.
//!
//! APKs are always signed with the debug key, `--release` included: release
//! signing is the store's business (backlog: Android App Host Follow-ups).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::toolchain::Sdk;
use crate::asset_index::Entry;

/// The debug keystore's password, alias and certificate, as Android
/// Studio creates it.
const KEYSTORE_PASSWORD: &str = "android";
const KEY_ALIAS: &str = "androiddebugkey";
const KEY_NAME: &str = "CN=Android Debug,O=Android,C=US";
/// The folder of an APK that Android's asset manager serves.
pub(crate) const APK_ASSETS: &str = "assets";

/// One native library and where it goes in the APK.
#[derive(Debug, Clone)]
pub(crate) struct Library {
    pub(crate) file: PathBuf,
    /// `lib/<abi>/lib<name>.so`.
    pub(crate) entry: String,
}

/// Runs `program` with `arguments`, showing the line first.
pub(crate) fn run(program: &Path, arguments: &[OsString]) -> Result<()> {
    let shown: Vec<_> = arguments
        .iter()
        .map(|argument| argument.to_string_lossy())
        .collect();
    eprintln!("+ {} {}", program.display(), shown.join(" "));
    let status = Command::new(program)
        .args(arguments)
        .status()
        .with_context(|| format!("starting {}", program.display()))?;
    if !status.success() {
        bail!("{} failed ({status})", program.display());
    }
    Ok(())
}

/// `aapt2 compile`: the resource folder `resources` into the ZIP `out`, for
/// [`link`].
pub(crate) fn compile_resources(sdk: &Sdk, resources: &Path, out: &Path) -> Result<()> {
    let arguments: Vec<OsString> = vec![
        "compile".into(),
        "--dir".into(),
        resources.into(),
        "-o".into(),
        out.into(),
    ];
    run(&sdk.aapt2(), &arguments)
}

/// `aapt2 link`: the manifest, `assets` and the compiled `resources` into
/// `out`.
pub(crate) fn link(
    sdk: &Sdk,
    manifest: &Path,
    assets: &Path,
    resources: Option<&Path>,
    no_compress: &[String],
    out: &Path,
) -> Result<()> {
    let mut arguments: Vec<OsString> = vec![
        "link".into(),
        "-o".into(),
        out.into(),
        "--manifest".into(),
        manifest.into(),
        "-I".into(),
        sdk.platform_jar.clone().into(),
    ];
    for ending in no_compress {
        arguments.extend(["-0".into(), ending.into()]);
    }
    arguments.extend(["-A".into(), assets.into()]);
    arguments.extend(resources.map(Into::into));
    run(&sdk.aapt2(), &arguments)
}

/// Reads the manifest aapt2 compiled into `linked` back with
/// `aapt2 dump xmltree` and requires `android.app.lib_name` to be the
/// string `lib_name`. aapt2 compiles the value as a boolean, an integer or a
/// float when it reads as one (`true`, `2048`, `0x1p4`), by rules no
/// hand-written check matches exactly, and NativeActivity then loads
/// `libmain.so`.
pub(crate) fn check_compiled_lib_name(sdk: &Sdk, linked: &Path, lib_name: &str) -> Result<()> {
    let aapt2 = sdk.aapt2();
    let output = Command::new(&aapt2)
        .args(["dump", "xmltree", "--file", "AndroidManifest.xml"])
        .arg(linked)
        .output()
        .with_context(|| format!("starting {}", aapt2.display()))?;
    if !output.status.success() {
        bail!(
            "{} dump xmltree failed ({}): {}",
            aapt2.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let tree = String::from_utf8_lossy(&output.stdout);
    let value =
        compiled_lib_name(&tree).context("aapt2's manifest has no android.app.lib_name value")?;
    if value != format!("\"{lib_name}\" (Raw: \"{lib_name}\")") {
        bail!(
            "aapt2 compiled the library name `{lib_name}` as {value}, not as that name, so NativeActivity would not find lib{lib_name}.so; give [lib] another name"
        );
    }
    Ok(())
}

/// The value text aapt2's xmltree shows for the `android.app.lib_name`
/// meta-data: `"name" (Raw: "name")` for a string, `true` or `2048` for
/// what it compiled as a boolean or number.
fn compiled_lib_name(tree: &str) -> Option<String> {
    let lines: Vec<&str> = tree.lines().map(str::trim).collect();
    for (index, line) in lines.iter().enumerate() {
        if !line.starts_with("E: meta-data") {
            continue;
        }
        let mut named = false;
        let mut value = None;
        for attribute in lines[index + 1..]
            .iter()
            .take_while(|line| line.starts_with("A: "))
        {
            let Some((key, text)) = attribute.split_once(")=") else {
                continue;
            };
            if key.ends_with(":name(0x01010003") && text.starts_with("\"android.app.lib_name\"") {
                named = true;
            } else if key.ends_with(":value(0x01010024") {
                value = Some(text.to_string());
            }
        }
        if named {
            return value;
        }
    }
    None
}

/// Writes `linked` (aapt2's output) with `libraries` added to `out`,
/// compressed: the manifest asks Android to extract them at install.
/// aapt2's entries are copied as they are, compression included. The APK is
/// rewritten rather than appended to: appending rewrites the central
/// directory with field values aapt2's local headers lack, which zipalign
/// reports as mismatched headers.
///
/// With `fix_separators` (on Windows), names aapt2 wrote with `\` between
/// folders are rewritten with `/`: aapt2 on Windows names nested assets
/// `assets/assets\player.png` (seen in CI with build-tools 37), which the
/// device's asset manager would not find as `assets/player.png`. Elsewhere
/// `\` is a legal character of a file name and is kept.
pub(crate) fn add_libraries(
    linked: &Path,
    libraries: &[Library],
    out: &Path,
    fix_separators: bool,
) -> Result<()> {
    let source = File::open(linked).with_context(|| format!("opening {}", linked.display()))?;
    let mut source =
        ZipArchive::new(source).with_context(|| format!("reading {}", linked.display()))?;
    let file = File::create(out).with_context(|| format!("creating {}", out.display()))?;
    let mut zip = ZipWriter::new(file);
    for index in 0..source.len() {
        let entry = source
            .by_index_raw(index)
            .with_context(|| format!("reading {}", linked.display()))?;
        let name = entry.name().map(|name| name.into_owned());
        let copied = match &name {
            Ok(name) if fix_separators && name.contains('\\') => {
                zip.raw_copy_file_rename(entry, name.replace('\\', "/"))
            }
            _ => zip.raw_copy_file(entry),
        };
        copied.with_context(|| {
            format!(
                "copying {} from {}",
                name.as_deref().unwrap_or("an entry"),
                linked.display()
            )
        })?;
    }
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for library in libraries {
        zip.start_file(library.entry.as_str(), options)
            .with_context(|| format!("adding {}", library.entry))?;
        let mut source = File::open(&library.file)
            .with_context(|| format!("opening {}", library.file.display()))?;
        io::copy(&mut source, &mut zip)
            .with_context(|| format!("adding {}", library.file.display()))?;
    }
    zip.finish()
        .with_context(|| format!("writing {}", out.display()))?;
    Ok(())
}

/// `zipalign -p -f 4` from `unsigned` to `aligned`, then `apksigner` into
/// `signed` with the keystore at `keystore`.
pub(crate) fn align_and_sign(
    sdk: &Sdk,
    keytool: &Path,
    keystore: &Path,
    unsigned: &Path,
    aligned: &Path,
    signed: &Path,
) -> Result<()> {
    run(
        &sdk.zipalign(),
        &[
            "-p".into(),
            "-f".into(),
            "4".into(),
            unsigned.into(),
            aligned.into(),
        ],
    )?;
    ensure_keystore(keytool, keystore)?;
    let password: OsString = format!("pass:{KEYSTORE_PASSWORD}").into();
    run(
        &sdk.apksigner(),
        &[
            "sign".into(),
            "--ks".into(),
            keystore.into(),
            "--ks-pass".into(),
            password.clone(),
            "--key-pass".into(),
            password,
            "--ks-key-alias".into(),
            KEY_ALIAS.into(),
            "--out".into(),
            signed.into(),
            aligned.into(),
        ],
    )
}

/// Creates the debug keystore with `keytool` when it does not exist.
fn ensure_keystore(keytool: &Path, keystore: &Path) -> Result<()> {
    if keystore.is_file() {
        return Ok(());
    }
    if let Some(parent) = keystore.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    eprintln!("creating the debug keystore {}", keystore.display());
    run(
        keytool,
        &[
            "-genkeypair".into(),
            "-keystore".into(),
            keystore.into(),
            "-storepass".into(),
            KEYSTORE_PASSWORD.into(),
            "-keypass".into(),
            KEYSTORE_PASSWORD.into(),
            "-alias".into(),
            KEY_ALIAS.into(),
            "-dname".into(),
            KEY_NAME.into(),
            "-keyalg".into(),
            "RSA".into(),
            "-keysize".into(),
            "2048".into(),
            "-validity".into(),
            "10000".into(),
        ],
    )
    .context(
        "creating the debug keystore needs a JDK's keytool (set JAVA_HOME or put it on the PATH)",
    )
}

/// Reads the signed APK back: the index, each `indexed` asset (paths
/// relative to the APK's `assets/`) and each library entry must be there,
/// and assets ending in a `no_compress` ending stored. Returns the endings
/// that matched no asset, which the caller warns about.
pub(crate) fn check(
    apk: &Path,
    indexed: &[Entry],
    libraries: &[Library],
    no_compress: &[String],
) -> Result<Vec<String>> {
    let file = File::open(apk).with_context(|| format!("opening {}", apk.display()))?;
    let mut zip = ZipArchive::new(file).with_context(|| format!("reading {}", apk.display()))?;
    let mut missing = Vec::new();
    let mut compressed = Vec::new();
    let mut matched = vec![false; no_compress.len()];
    let index = format!("{APK_ASSETS}/{}", crate::asset_index::FILE_NAME);
    let wanted = indexed
        .iter()
        .map(|entry| format!("{APK_ASSETS}/{}", entry.path))
        .chain([index])
        .chain(libraries.iter().map(|library| library.entry.clone()));
    for name in wanted {
        let Ok(entry) = zip.by_name(&name) else {
            missing.push(name);
            continue;
        };
        if !name.starts_with(&format!("{APK_ASSETS}/")) {
            continue;
        }
        for (ending, matched) in no_compress.iter().zip(&mut matched) {
            if name.ends_with(ending.as_str()) {
                *matched = true;
                if entry.compression() != CompressionMethod::Stored {
                    compressed.push(name.clone());
                }
            }
        }
    }
    if !missing.is_empty() {
        // What is there instead shows a renaming (separators, case).
        let present: Vec<String> = zip
            .file_names()
            .filter_map(|name| name.ok().map(|name| name.into_owned()))
            .filter(|name| name.starts_with(APK_ASSETS))
            .take(20)
            .collect();
        bail!(
            "{} lacks files it should hold (aapt2 may skip some names): {}; its assets entries: {}",
            apk.display(),
            missing.join(", "),
            present.join(", ")
        );
    }
    if !compressed.is_empty() {
        bail!(
            "{} compresses files no-compress asks to store: {}",
            apk.display(),
            compressed.join(", ")
        );
    }
    Ok(no_compress
        .iter()
        .zip(matched)
        .filter(|(_, matched)| !matched)
        .map(|(ending, _)| ending.clone())
        .collect())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::test_dir::TestDir;

    /// A ZIP like aapt2's output: assets, one stored.
    fn fake_apk(dir: &TestDir) -> PathBuf {
        let path = dir.path().join("app.apk");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("AndroidManifest.xml", deflated).unwrap();
        zip.write_all(b"<manifest/>").unwrap();
        zip.start_file("assets/asset-index.txt", deflated).unwrap();
        zip.write_all(b"# index\n").unwrap();
        zip.start_file("assets/assets/level.pak", stored).unwrap();
        zip.write_all(&[7; 64]).unwrap();
        zip.start_file("assets/assets/hero.png", deflated).unwrap();
        zip.write_all(&[1; 64]).unwrap();
        zip.finish().unwrap();
        path
    }

    fn entry(path: &str) -> Entry {
        Entry {
            path: path.into(),
            size: 64,
        }
    }

    #[test]
    fn libraries_are_added_and_the_apk_is_checked() {
        let dir = TestDir::new("apk-check");
        let so = dir.write("target/libruntime.so", &[0x7f; 4096]);
        let libraries = [Library {
            file: so,
            entry: "lib/armeabi-v7a/libruntime.so".into(),
        }];
        let linked = fake_apk(&dir);
        let apk = dir.path().join("with-libraries.apk");
        add_libraries(&linked, &libraries, &apk, false).unwrap();
        let mut zip = ZipArchive::new(File::open(&apk).unwrap()).unwrap();
        let mut library = zip.by_name("lib/armeabi-v7a/libruntime.so").unwrap();
        assert_eq!(library.compression(), CompressionMethod::Deflated);
        let mut bytes = Vec::new();
        io::copy(&mut library, &mut bytes).unwrap();
        assert_eq!(bytes, [0x7f; 4096]);
        drop(library);
        // aapt2's entries are kept, a stored one stored.
        let level = zip.by_name("assets/assets/level.pak").unwrap();
        assert_eq!(level.compression(), CompressionMethod::Stored);
        drop(level);

        let assets = [entry("assets/level.pak"), entry("assets/hero.png")];
        let unmatched = check(&apk, &assets, &libraries, &["pak".into(), "ogg".into()]).unwrap();
        assert_eq!(unmatched, ["ogg"]);

        let error = check(&apk, &assets, &libraries, &["png".into()])
            .unwrap_err()
            .to_string();
        assert!(error.contains("assets/assets/hero.png"), "{error}");
        let error = check(&apk, &[entry("assets/_skipped.txt")], &libraries, &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("assets/assets/_skipped.txt"), "{error}");
        let other = [Library {
            file: PathBuf::new(),
            entry: "lib/arm64-v8a/libruntime.so".into(),
        }];
        assert!(check(&apk, &assets, &other, &[]).is_err());
    }

    #[test]
    fn windows_separators_from_aapt2_become_slashes() {
        let dir = TestDir::new("apk-separators");
        let linked = dir.path().join("linked.apk");
        let mut zip = ZipWriter::new(File::create(&linked).unwrap());
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("assets/assets\\ci-check.pak", stored)
            .unwrap();
        zip.write_all(&[3; 64]).unwrap();
        zip.finish().unwrap();
        let names = |apk: &Path| -> Vec<String> {
            let mut zip = ZipArchive::new(File::open(apk).unwrap()).unwrap();
            (0..zip.len())
                .map(|index| zip.by_index(index).unwrap().name().unwrap().into_owned())
                .collect()
        };
        let fixed = dir.path().join("fixed.apk");
        add_libraries(&linked, &[], &fixed, true).unwrap();
        assert_eq!(names(&fixed), ["assets/assets/ci-check.pak"]);
        let mut zip = ZipArchive::new(File::open(&fixed).unwrap()).unwrap();
        let entry = zip.by_name("assets/assets/ci-check.pak").unwrap();
        assert_eq!(entry.compression(), CompressionMethod::Stored);
        drop(entry);
        let kept = dir.path().join("kept.apk");
        add_libraries(&linked, &[], &kept, false).unwrap();
        assert_eq!(names(&kept), ["assets/assets\\ci-check.pak"]);
    }

    #[test]
    fn the_compiled_lib_name_is_read_from_aapt2s_tree() {
        let tree = |value: &str| {
            format!(
                "N: android=http://schemas.android.com/apk/res/android (line=2)\n  E: manifest (line=2)\n    E: activity (line=10)\n      E: meta-data (line=18)\n        A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"other\" (Raw: \"other\")\n        A: http://schemas.android.com/apk/res/android:value(0x01010024)=\"x\" (Raw: \"x\")\n      E: meta-data (line=19)\n        A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"android.app.lib_name\" (Raw: \"android.app.lib_name\")\n        A: http://schemas.android.com/apk/res/android:value(0x01010024)={value}\n      E: intent-filter (line=20)\n"
            )
        };
        assert_eq!(
            compiled_lib_name(&tree("\"runtime\" (Raw: \"runtime\")")).as_deref(),
            Some("\"runtime\" (Raw: \"runtime\")")
        );
        assert_eq!(compiled_lib_name(&tree("2048")).as_deref(), Some("2048"));
        assert_eq!(compiled_lib_name("E: manifest\n"), None);
    }

    /// Against the real aapt2, when an SDK is installed.
    #[test]
    fn aapt2_keeps_library_names_and_turns_some_into_values() {
        let host = super::super::toolchain::HostOs::current();
        let Ok(sdk) = Sdk::find(&super::super::toolchain::process_env, host) else {
            return;
        };
        let dir = TestDir::new("aapt2-lib-name");
        for (name, kept) in [
            ("runtime", true),
            ("game_1e5", true),
            ("nan", true),
            ("1e999", true),
            ("true", false),
            ("2048", false),
            ("0x1p4", false),
        ] {
            let settings = crate::android::settings::ApkSettings::resolve(
                "game",
                "0.1.0",
                None,
                &crate::android::settings::ApkFlags::default(),
            )
            .unwrap();
            let manifest = dir.path().join(format!("{name}.xml"));
            fs::write(
                &manifest,
                crate::android::manifest::render(&settings, name, sdk.platform_api, None),
            )
            .unwrap();
            let assets = dir.path().join("assets");
            fs::create_dir_all(&assets).unwrap();
            let linked = dir.path().join(format!("{name}.apk"));
            link(&sdk, &manifest, &assets, None, &[], &linked).unwrap();
            let result = check_compiled_lib_name(&sdk, &linked, name);
            assert_eq!(result.is_ok(), kept, "{name}: {result:?}");
        }
    }
}
