//! Finding the Android SDK, the NDK and the JDK's `keytool` on the
//! machine running the command, and naming their programs per host.
//!
//! - SDK: `ANDROID_HOME`, then `ANDROID_SDK_ROOT`, then the folder Android
//!   Studio installs to (`~/Android/Sdk` on Linux, `~/Library/Android/sdk` on
//!   macOS, `%LOCALAPPDATA%\Android\Sdk` on Windows). Of it, the newest
//!   build-tools (`aapt2`, `zipalign`, `apksigner`), the newest platform's
//!   `android.jar`, and `platform-tools/adb` (else `adb` on the `PATH`).
//! - NDK: `ANDROID_NDK_HOME`, then `ANDROID_NDK_ROOT`, then the newest under
//!   `<sdk>/ndk`, by its `source.properties` revision. Its clang wrappers are
//!   in `toolchains/llvm/prebuilt/<host>/bin`; on Windows they are `.cmd`
//!   files and the tools `.exe`, and `apksigner` is a `.bat`.
//!
//! Every path is passed to programs as an argument, never through a shell,
//! so folders with spaces work. Everything reads the environment through a
//! [`Lookup`], so tests describe a machine without changing the process's.
//! What the NDK environment holds is `ndk_env.rs`.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::target::AndroidTarget;

/// Reads one environment variable.
pub(crate) type Lookup<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// The process environment as a [`Lookup`].
pub(crate) fn process_env(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// A variable that is set to something; an empty one counts as unset, as
/// `${VAR:-default}` treats it.
pub(crate) fn non_empty(lookup: Lookup<'_>, name: &str) -> Option<OsString> {
    lookup(name).filter(|value| !value.is_empty())
}

/// The system the command runs on, which names the NDK's prebuilt folder and
/// the programs' file names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HostOs {
    Linux,
    MacOs,
    Windows,
}

impl HostOs {
    pub(crate) fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }

    /// The NDK's `toolchains/llvm/prebuilt/` folder for this host. The macOS
    /// one is named for x86_64 but holds universal programs.
    fn prebuilt(self) -> &'static str {
        match self {
            Self::Linux => "linux-x86_64",
            Self::MacOs => "darwin-x86_64",
            Self::Windows => "windows-x86_64",
        }
    }

    /// A native program's file name.
    pub(crate) fn exe(self, name: &str) -> String {
        match self {
            Self::Windows => format!("{name}.exe"),
            _ => name.to_string(),
        }
    }

    /// The file name of a program the SDK or NDK ships as a script: a `.bat`
    /// (`apksigner`) or `.cmd` (the clang wrappers) on Windows.
    fn script(self, name: &str, windows_extension: &str) -> String {
        match self {
            Self::Windows => format!("{name}.{windows_extension}"),
            _ => name.to_string(),
        }
    }
}

/// An NDK and its LLVM toolchain for this host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ndk {
    pub(crate) root: PathBuf,
    /// `toolchains/llvm/prebuilt/<host>/bin`.
    pub(crate) bin: PathBuf,
    /// `Pkg.Revision` (major, minor), when `source.properties` says.
    pub(crate) version: Option<(u32, u32)>,
    pub(crate) host: HostOs,
}

impl Ndk {
    /// Finds the NDK: `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT`, else the newest
    /// one in the SDK.
    pub(crate) fn find(lookup: Lookup<'_>, host: HostOs) -> Result<Self> {
        let named = ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"]
            .into_iter()
            .find_map(|name| non_empty(lookup, name).map(|value| (name, PathBuf::from(value))));
        let root = match named {
            Some((name, root)) => {
                if !root.is_dir() {
                    bail!("{name} is {}, which is not a folder", root.display());
                }
                root
            }
            None => {
                let sdk = sdk_root(lookup, host).context(
                    "Android NDK not found: set ANDROID_NDK_HOME, or ANDROID_HOME to an SDK with an NDK under ndk/",
                )?;
                newest_ndk(&sdk.join("ndk")).with_context(|| {
                    format!(
                        "Android NDK not found: set ANDROID_NDK_HOME or install one under {}",
                        sdk.join("ndk").display()
                    )
                })?
            }
        };
        let prebuilt = root.join("toolchains").join("llvm").join("prebuilt");
        let expected = prebuilt.join(host.prebuilt());
        let host_dir = if expected.is_dir() {
            expected
        } else {
            match subfolders(&prebuilt).as_slice() {
                [only] => only.clone(),
                _ => bail!(
                    "the NDK at {} has no LLVM toolchain for this system ({} is missing)",
                    root.display(),
                    expected.display()
                ),
            }
        };
        Ok(Self {
            version: ndk_version(&root),
            bin: host_dir.join("bin"),
            root,
            host,
        })
    }

    /// The C compiler wrapper that targets `api`; it is also the linker.
    pub(crate) fn clang(&self, target: AndroidTarget, api: u32) -> PathBuf {
        let name = format!("{}{api}-clang", target.clang_prefix());
        self.bin.join(self.host.script(&name, "cmd"))
    }

    /// The C++ compiler wrapper that targets `api`.
    pub(crate) fn clang_cxx(&self, target: AndroidTarget, api: u32) -> PathBuf {
        let name = format!("{}{api}-clang++", target.clang_prefix());
        self.bin.join(self.host.script(&name, "cmd"))
    }

    /// `sysroot/usr/lib/<target>/`: the NDK's shared C++ runtime and, in
    /// one folder per API level, the system libraries' link stubs.
    pub(crate) fn sysroot_lib(&self, target: AndroidTarget) -> PathBuf {
        self.bin
            .parent()
            .unwrap_or(&self.bin)
            .join("sysroot")
            .join("usr")
            .join("lib")
            .join(target.sysroot_name())
    }

    pub(crate) fn ar(&self) -> PathBuf {
        self.bin.join(self.host.exe("llvm-ar"))
    }

    /// Refuses an NDK that cannot link `targets` for `api`: it has no clang
    /// wrapper for that level (NDKs drop old levels over time).
    pub(crate) fn check_api(&self, targets: &[AndroidTarget], api: u32) -> Result<()> {
        for target in targets {
            let clang = self.clang(*target, api);
            if !clang.is_file() {
                let version = self
                    .version
                    .map(|(major, minor)| format!(" (version {major}.{minor})"))
                    .unwrap_or_default();
                bail!(
                    "the NDK at {}{version} cannot link {} for Android API {api}: {} is missing; install an NDK that still supports API {api}, such as r27, and point ANDROID_NDK_HOME at it",
                    self.root.display(),
                    target.triple(),
                    clang.display()
                );
            }
        }
        Ok(())
    }
}

/// The SDK folder: `ANDROID_HOME`, `ANDROID_SDK_ROOT`, else Android
/// Studio's default for this system. Not checked to exist.
pub(crate) fn sdk_root(lookup: Lookup<'_>, host: HostOs) -> Result<PathBuf> {
    if let Some(root) = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .find_map(|name| non_empty(lookup, name))
    {
        return Ok(PathBuf::from(root));
    }
    match host {
        HostOs::Windows => non_empty(lookup, "LOCALAPPDATA")
            .map(|local| PathBuf::from(local).join("Android").join("Sdk"))
            .context("set ANDROID_HOME to the Android SDK (LOCALAPPDATA is not set)"),
        HostOs::MacOs => Ok(home(lookup, host)?
            .join("Library")
            .join("Android")
            .join("sdk")),
        HostOs::Linux => Ok(home(lookup, host)?.join("Android").join("Sdk")),
    }
}

/// The user's home folder: `HOME`, or `USERPROFILE` on Windows.
pub(crate) fn home(lookup: Lookup<'_>, host: HostOs) -> Result<PathBuf> {
    let name = if host == HostOs::Windows {
        "USERPROFILE"
    } else {
        "HOME"
    };
    non_empty(lookup, name)
        .map(PathBuf::from)
        .with_context(|| format!("{name} is not set"))
}

/// The SDK programs and platform an APK is packaged with.
#[derive(Debug, Clone)]
pub(crate) struct Sdk {
    pub(crate) root: PathBuf,
    pub(crate) build_tools: PathBuf,
    /// The newest platform's `android.jar`, which aapt2 links against.
    pub(crate) platform_jar: PathBuf,
    /// That platform's API level: the APK's `targetSdkVersion`.
    pub(crate) platform_api: u32,
    host: HostOs,
}

impl Sdk {
    pub(crate) fn find(lookup: Lookup<'_>, host: HostOs) -> Result<Self> {
        let root = sdk_root(lookup, host)?;
        if !root.is_dir() {
            bail!(
                "Android SDK not found at {}; set ANDROID_HOME",
                root.display()
            );
        }
        let aapt2 = host.exe("aapt2");
        let build_tools = newest(
            subfolders(&root.join("build-tools"))
                .into_iter()
                .filter(|dir| dir.join(&aapt2).is_file()),
        )
        .with_context(|| {
            format!(
                "no build-tools with {aapt2} under {}; install them with the SDK manager",
                root.join("build-tools").display()
            )
        })?;
        let ((platform_api, _, _), platform_jar) = subfolders(&root.join("platforms"))
            .into_iter()
            .filter_map(|dir| {
                let level = platform_level(dir.file_name()?.to_str()?)?;
                let jar = dir.join("android.jar");
                jar.is_file().then_some((level, jar))
            })
            .max_by_key(|(level, _)| *level)
            .with_context(|| {
                format!(
                    "no platform with android.jar under {}; install one with the SDK manager",
                    root.join("platforms").display()
                )
            })?;
        Ok(Self {
            root,
            build_tools,
            platform_jar,
            platform_api,
            host,
        })
    }

    pub(crate) fn aapt2(&self) -> PathBuf {
        self.build_tools.join(self.host.exe("aapt2"))
    }

    pub(crate) fn zipalign(&self) -> PathBuf {
        self.build_tools.join(self.host.exe("zipalign"))
    }

    pub(crate) fn apksigner(&self) -> PathBuf {
        self.build_tools.join(self.host.script("apksigner", "bat"))
    }

    /// `platform-tools/adb`, else `adb` on the `PATH`.
    pub(crate) fn adb(&self) -> PathBuf {
        let adb = self.root.join("platform-tools").join(self.host.exe("adb"));
        if adb.is_file() {
            adb
        } else {
            PathBuf::from("adb")
        }
    }
}

/// A platform folder's API level, as `android-<major>[.<minor>][-ext<N>]`:
/// `android-36` is (36, 0, 0), the minor releases the SDK installs as
/// `android-36.1` are (36, 1, 0), and SDK extension platforms such as
/// `android-35-ext15` are (35, 0, 15). The newest by all three is linked
/// against; the major is the `targetSdkVersion`. Previews named by letter
/// are skipped.
fn platform_level(folder: &str) -> Option<(u32, u32, u32)> {
    let level = folder.strip_prefix("android-")?;
    let (level, extension) = match level.split_once("-ext") {
        Some((level, extension)) => (level, extension.parse().ok()?),
        None => (level, 0),
    };
    let (major, minor) = level.split_once('.').unwrap_or((level, "0"));
    Some((major.parse().ok()?, minor.parse().ok()?, extension))
}

/// `keytool` from `JAVA_HOME`, else from the `PATH`.
pub(crate) fn keytool(lookup: Lookup<'_>, host: HostOs) -> PathBuf {
    non_empty(lookup, "JAVA_HOME")
        .map(|java| PathBuf::from(java).join("bin").join(host.exe("keytool")))
        .filter(|keytool| keytool.is_file())
        .unwrap_or_else(|| PathBuf::from("keytool"))
}

/// `ANDROID_DEBUG_KEYSTORE`, else `~/.android/debug.keystore`, the key
/// Android Studio signs development builds with.
pub(crate) fn debug_keystore(lookup: Lookup<'_>, host: HostOs) -> Result<PathBuf> {
    if let Some(keystore) = non_empty(lookup, "ANDROID_DEBUG_KEYSTORE") {
        return Ok(PathBuf::from(keystore));
    }
    Ok(home(lookup, host)?.join(".android").join("debug.keystore"))
}

/// The folders directly in `dir`, none when it cannot be read.
fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let Ok(listing) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = listing
        .filter_map(|item| item.ok())
        .map(|item| item.path())
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The newest NDK in `dir`: by `source.properties` revision, else by the
/// numbers in the folder name.
fn newest_ndk(dir: &Path) -> Option<PathBuf> {
    subfolders(dir)
        .into_iter()
        .filter(|ndk| ndk.join("toolchains").is_dir())
        .max_by_key(|ndk| {
            let revision = fs::read_to_string(ndk.join("source.properties"))
                .ok()
                .and_then(|text| revision(&text))
                .unwrap_or_default();
            (revision, version_key(ndk))
        })
}

/// The newest folder by the numbers in its name (`35.0.1` after `35.0.0`).
fn newest(dirs: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.max_by_key(|dir| version_key(dir))
}

/// The runs of digits in a folder's name, as numbers.
fn version_key(dir: &Path) -> Vec<u64> {
    let name = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    name.split(|character: char| !character.is_ascii_digit())
        .filter(|run| !run.is_empty())
        .filter_map(|run| run.parse().ok())
        .collect()
}

/// `Pkg.Revision = 27.2.12479018` as numbers.
fn revision(source_properties: &str) -> Option<Vec<u64>> {
    source_properties.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "Pkg.Revision").then(|| {
            value
                .trim()
                .split(|character: char| !character.is_ascii_digit())
                .filter_map(|run| run.parse().ok())
                .collect()
        })
    })
}

fn ndk_version(root: &Path) -> Option<(u32, u32)> {
    let numbers = revision(&fs::read_to_string(root.join("source.properties")).ok()?)?;
    let major = u32::try_from(*numbers.first()?).ok()?;
    let minor = numbers
        .get(1)
        .and_then(|minor| u32::try_from(*minor).ok())
        .unwrap_or(0);
    Some((major, minor))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::test_dir::TestDir;

    /// An environment made of `pairs`.
    pub(crate) fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), OsString::from(value)))
            .collect();
        move |name| map.get(name).cloned()
    }

    /// An NDK folder with the API 22 wrappers for `host`.
    pub(crate) fn fake_ndk(dir: &TestDir, name: &str, revision: &str, host: HostOs) -> PathBuf {
        let root = dir.path().join(name);
        let bin = format!("{name}/toolchains/llvm/prebuilt/{}/bin", host.prebuilt());
        let suffix = if host == HostOs::Windows { ".cmd" } else { "" };
        for wrapper in [
            "armv7a-linux-androideabi22-clang",
            "aarch64-linux-android22-clang",
        ] {
            dir.write(&format!("{bin}/{wrapper}{suffix}"), b"");
        }
        dir.write(
            &format!("{name}/source.properties"),
            format!("Pkg.Desc = Android NDK\nPkg.Revision = {revision}\n").as_bytes(),
        );
        root
    }

    #[test]
    fn the_ndk_comes_from_the_variables_then_the_newest_in_the_sdk() {
        let dir = TestDir::new("ndk-find");
        fake_ndk(
            &dir,
            "My Sdk/ndk/26.1.10909125",
            "26.1.10909125",
            HostOs::Linux,
        );
        // A folder named after the release, newer by its revision.
        fake_ndk(
            &dir,
            "My Sdk/ndk/android-ndk-r27c",
            "27.2.12479018",
            HostOs::Linux,
        );
        let sdk = dir.path().join("My Sdk");
        let sdk_text = sdk.to_str().unwrap();

        let found = Ndk::find(&env(&[("ANDROID_HOME", sdk_text)]), HostOs::Linux).unwrap();
        assert!(found.root.ends_with("android-ndk-r27c"), "{found:?}");
        assert_eq!(found.version, Some((27, 2)));
        assert!(found.bin.ends_with("prebuilt/linux-x86_64/bin"));
        found.check_api(&AndroidTarget::ALL, 22).unwrap();
        let error = found.check_api(&[AndroidTarget::Aarch64], 19).unwrap_err();
        assert!(error.to_string().contains("API 19"), "{error}");

        let older = sdk.join("ndk/26.1.10909125");
        for name in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT"] {
            let lookup = env(&[("ANDROID_HOME", sdk_text), (name, older.to_str().unwrap())]);
            assert_eq!(Ndk::find(&lookup, HostOs::Linux).unwrap().root, older);
        }
        // An empty variable is unset; a wrong one is an error, not a guess.
        let lookup = env(&[("ANDROID_HOME", sdk_text), ("ANDROID_NDK_HOME", "")]);
        assert!(Ndk::find(&lookup, HostOs::Linux)
            .unwrap()
            .root
            .ends_with("android-ndk-r27c"));
        let lookup = env(&[("ANDROID_NDK_HOME", "/no/such/ndk")]);
        assert!(Ndk::find(&lookup, HostOs::Linux).is_err());
    }

    #[test]
    fn windows_names_its_wrappers_and_tools_and_finds_the_sdk_in_local_app_data() {
        let dir = TestDir::new("ndk-windows");
        let local = dir.path().join("Local Data");
        fake_ndk(
            &dir,
            "Local Data/Android/Sdk/ndk/27.2.12479018",
            "27.2.12479018",
            HostOs::Windows,
        );
        let lookup = env(&[("LOCALAPPDATA", local.to_str().unwrap())]);
        assert_eq!(
            sdk_root(&lookup, HostOs::Windows).unwrap(),
            local.join("Android").join("Sdk")
        );
        let ndk = Ndk::find(&lookup, HostOs::Windows).unwrap();
        assert!(ndk.bin.ends_with("prebuilt/windows-x86_64/bin"));
        let clang = ndk.clang(AndroidTarget::Thumbv7Neon, 22);
        assert_eq!(
            clang.file_name().unwrap(),
            "armv7a-linux-androideabi22-clang.cmd"
        );
        assert_eq!(
            ndk.clang_cxx(AndroidTarget::Aarch64, 22)
                .file_name()
                .unwrap(),
            "aarch64-linux-android22-clang++.cmd"
        );
        assert_eq!(ndk.ar().file_name().unwrap(), "llvm-ar.exe");
        ndk.check_api(&AndroidTarget::ALL, 22).unwrap();
        assert_eq!(HostOs::Windows.script("apksigner", "bat"), "apksigner.bat");
        let home = env(&[("USERPROFILE", "C:\\Users\\Some One")]);
        assert!(debug_keystore(&home, HostOs::Windows)
            .unwrap()
            .ends_with(".android/debug.keystore"));
    }

    #[test]
    fn the_sdk_default_follows_the_system_and_the_newest_tools_win() {
        let home = env(&[("HOME", "/home/me")]);
        assert_eq!(
            sdk_root(&home, HostOs::Linux).unwrap(),
            Path::new("/home/me/Android/Sdk")
        );
        assert_eq!(
            sdk_root(&home, HostOs::MacOs).unwrap(),
            Path::new("/home/me/Library/Android/sdk")
        );
        let both = env(&[("ANDROID_SDK_ROOT", "/b"), ("ANDROID_HOME", "/a")]);
        assert_eq!(sdk_root(&both, HostOs::Linux).unwrap(), Path::new("/a"));

        let dir = TestDir::new("sdk-find");
        for version in ["9.0.0", "34.0.0", "35.0.1", "35.0.0"] {
            dir.write(&format!("build-tools/{version}/aapt2"), b"");
        }
        // Tools without aapt2 are an unfinished install.
        dir.write("build-tools/36.0.0/zipalign", b"");
        for platform in ["android-9", "android-34", "android-35", "android-35.1"] {
            dir.write(&format!("platforms/{platform}/android.jar"), b"");
        }
        dir.write("platforms/android-36/package.xml", b"");
        let lookup = env(&[("ANDROID_HOME", dir.path().to_str().unwrap())]);
        let sdk = Sdk::find(&lookup, HostOs::Linux).unwrap();
        assert!(sdk.build_tools.ends_with("35.0.1"), "{sdk:?}");
        assert_eq!(sdk.platform_api, 35);
        assert!(
            sdk.platform_jar.ends_with("android-35.1/android.jar"),
            "{sdk:?}"
        );
        assert_eq!(platform_level("android-36.1"), Some((36, 1, 0)));
        assert_eq!(platform_level("android-36"), Some((36, 0, 0)));
        assert_eq!(platform_level("android-35-ext15"), Some((35, 0, 15)));
        assert_eq!(platform_level("android-36-ext19"), Some((36, 0, 19)));
        assert_eq!(platform_level("android-36.1-ext20"), Some((36, 1, 20)));
        assert_eq!(platform_level("android-Baklava"), None);
        assert_eq!(platform_level("android-36-extra"), None);
        // An extension platform is newer than its base, older than the next.
        dir.write("platforms/android-35-ext15/android.jar", b"");
        let sdk = Sdk::find(&lookup, HostOs::Linux).unwrap();
        assert!(
            sdk.platform_jar.ends_with("android-35.1/android.jar"),
            "{sdk:?}"
        );
        dir.write("platforms/android-35.1-ext16/android.jar", b"");
        let sdk = Sdk::find(&lookup, HostOs::Linux).unwrap();
        assert!(
            sdk.platform_jar.ends_with("android-35.1-ext16/android.jar"),
            "{sdk:?}"
        );
        assert_eq!(sdk.platform_api, 35);
        assert_eq!(sdk.adb(), Path::new("adb"));
        dir.write("platform-tools/adb", b"");
        assert_eq!(sdk.adb(), dir.path().join("platform-tools/adb"));
    }
}
