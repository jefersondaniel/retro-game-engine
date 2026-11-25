//! Native asset sources for the shared load worker pool.
//!
//! Loading itself runs on `engine_core::host::load_workers`; this module only
//! says where content lives (ADR 0039). Desktop reads the game's files under
//! `--content <dir>`, else `RGE_CONTENT_DIR`, else the current directory,
//! and a missing file's message says which of them chose the root; iOS
//! under the `.app` bundle, both through `DirectorySource`. Android reads the
//! APK `assets/` directory, which cannot list subdirectories, so probes,
//! listings, and case-insensitive lookups use the packaged `asset-index.txt`
//! when present.
//!
//! `app://` holds files shipped with the program, apart from its content
//! (ADR 0074): desktop `--app-dir <dir>` / `RGE_APP_DIR`, else the
//! executable's directory; iOS the bundle's `app/` folder; Android the APK's
//! `assets/app/` folder.
//!
//! Plain files map for `Assets::load_binary_mapped` (ADR 0098): every
//! `DirectorySource` here is `engine_files::directory_source`. The APK maps
//! an asset stored uncompressed and reads a compressed one.
//!
//! `user://` is a directory the player can copy files into: desktop
//! `--user-content <dir>` / `RGE_USER_CONTENT`, else `user-content/` in the
//! working directory; iOS the app's `Documents` (shared through Finder and
//! Files); Android the app's external files directory
//! (`Android/data/<package>/files`).

use std::sync::Arc;

use engine_core::host::load_workers::HostSources;
use engine_core::{AssetPathCase, AssetSource};

/// The sources native load workers serve.
pub(crate) fn host_sources(case: AssetPathCase) -> anyhow::Result<HostSources> {
    let content = content_source(case)?;
    Ok(HostSources {
        app: Some(app_source(&content, case)),
        content,
        user: user_root().map(|root| {
            Arc::new(engine_files::directory_source(root, case)) as Arc<dyn AssetSource>
        }),
    })
}

/// The folder of the program's package that holds `app://` on Android and
/// iOS.
#[cfg(any(target_os = "android", target_os = "ios"))]
const APP_FOLDER: &str = "app";

/// `app://`: the APK's `assets/app/` and the bundle's `app/` share their
/// package with the content, so they are a folder of it.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn app_source(content: &Arc<dyn AssetSource>, _case: AssetPathCase) -> Arc<dyn AssetSource> {
    use engine_core::host::sources::SubfolderSource;
    Arc::new(SubfolderSource::new(Arc::clone(content), APP_FOLDER))
}

/// `app://` on desktop: `--app-dir <dir>`, else `RGE_APP_DIR`, else the
/// executable's directory, where a packaged game keeps its files.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn app_source(_content: &Arc<dyn AssetSource>, case: AssetPathCase) -> Arc<dyn AssetSource> {
    let (root, hint) = match launch_option(APP_FLAG, APP_VARIABLE) {
        Some(root) => (root, ", set by --app-dir or RGE_APP_DIR"),
        None => (
            std::env::current_exe()
                .ok()
                .and_then(|executable| executable.parent().map(std::path::PathBuf::from))
                .unwrap_or_default(),
            ", the executable's directory, as neither --app-dir nor RGE_APP_DIR is set",
        ),
    };
    Arc::new(engine_files::directory_source(root, case).with_hint(hint))
}

/// The flag that names the desktop `app://` root.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const APP_FLAG: &str = "--app-dir";
/// The environment variable that names it when the flag is absent.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const APP_VARIABLE: &str = "RGE_APP_DIR";

/// `flag <value>`, `flag=<value>`, or the environment variable `env`.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn launch_option(flag: &str, env: &str) -> Option<std::path::PathBuf> {
    option_in(std::env::args_os().skip(1), flag).or_else(|| std::env::var_os(env).map(Into::into))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn option_in(
    mut args: impl Iterator<Item = std::ffi::OsString>,
    flag: &str,
) -> Option<std::path::PathBuf> {
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next().map(Into::into);
        }
        let value = arg
            .to_str()
            .and_then(|arg| arg.strip_prefix(flag))
            .and_then(|rest| rest.strip_prefix('='));
        if let Some(value) = value {
            return Some(value.into());
        }
    }
    None
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    use super::{choose_content_root, option_in, ContentRootOrigin};
    use engine_core::host::sources::DirectorySource;
    use engine_core::{AssetPathCase, AssetSource};
    use std::path::PathBuf;

    fn args(list: &[&str]) -> impl Iterator<Item = std::ffi::OsString> {
        list.iter()
            .map(std::ffi::OsString::from)
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn options_take_a_separate_or_joined_value() {
        assert_eq!(
            option_in(args(&["--content", "/games/a"]), "--content"),
            Some(PathBuf::from("/games/a"))
        );
        assert_eq!(
            option_in(args(&["-v", "--content=/games/b"]), "--content"),
            Some(PathBuf::from("/games/b"))
        );
        assert_eq!(
            option_in(args(&["--user-content=x"]), "--content"),
            None,
            "a longer flag is not a match"
        );
        assert_eq!(option_in(args(&["--contents=y"]), "--content"), None);
        assert_eq!(option_in(args(&["--content"]), "--content"), None);
    }

    fn unreachable_working_directory() -> std::io::Result<PathBuf> {
        panic!("an explicit root never reads the working directory")
    }

    /// What chose the root, and the message of a missing file under it.
    fn missing_file_message(
        arguments: &[&str],
        variable: Option<&str>,
        working_directory: impl FnOnce() -> std::io::Result<PathBuf>,
    ) -> (ContentRootOrigin, String) {
        let root =
            choose_content_root(args(arguments), variable.map(Into::into), working_directory)
                .unwrap();
        let source =
            DirectorySource::new(&root.path, AssetPathCase::Exact).with_hint(root.origin.hint());
        let error = source.read("missing/file.def").unwrap_err();
        (root.origin, format!("{error:#}"))
    }

    #[test]
    fn a_root_from_the_command_line_is_reported_as_given() {
        let (origin, message) = missing_file_message(
            &["--content", "/games/flag"],
            Some("/games/variable"),
            unreachable_working_directory,
        );
        assert_eq!(origin, ContentRootOrigin::CommandLine);
        assert!(
            message.contains(r#"root "/games/flag", set by --content)"#),
            "{message}"
        );
        assert!(!message.contains("working directory"), "{message}");
    }

    #[test]
    fn a_root_from_the_environment_is_reported_as_given() {
        let (origin, message) =
            missing_file_message(&[], Some("/games/variable"), unreachable_working_directory);
        assert_eq!(origin, ContentRootOrigin::Environment);
        assert!(
            message.contains(r#"root "/games/variable", set by RGE_CONTENT_DIR)"#),
            "{message}"
        );
        assert!(!message.contains("pass --content"), "{message}");
    }

    #[test]
    fn only_a_working_directory_root_suggests_another_root() {
        let (origin, message) =
            missing_file_message(&[], None, || Ok(PathBuf::from("/games/here")));
        assert_eq!(origin, ContentRootOrigin::WorkingDirectory);
        assert!(
            message.contains(r#"root "/games/here", the working directory"#),
            "{message}"
        );
        assert!(message.contains("pass --content <dir>"), "{message}");
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn user_root() -> Option<std::path::PathBuf> {
    launch_option("--user-content", "RGE_USER_CONTENT").or_else(|| {
        std::env::current_dir()
            .ok()
            .map(|dir| dir.join("user-content"))
    })
}

/// The app's `Documents`, which Finder and the Files app can write to.
#[cfg(target_os = "ios")]
fn user_root() -> Option<std::path::PathBuf> {
    let documents = std::path::PathBuf::from(std::env::var_os("HOME")?).join("Documents");
    std::fs::create_dir_all(&documents).ok()?;
    Some(documents)
}

/// `Android/data/<package>/files` on shared storage: reachable over USB
/// without extra permissions.
#[cfg(target_os = "android")]
fn user_root() -> Option<std::path::PathBuf> {
    let root = super::android::external_files_root()?;
    std::fs::create_dir_all(&root).ok()?;
    Some(root)
}

#[cfg(not(target_os = "android"))]
fn content_source(case: AssetPathCase) -> anyhow::Result<Arc<dyn AssetSource>> {
    let root = asset_root()?;
    Ok(Arc::new(
        engine_files::directory_source(root.path, case).with_hint(root.origin.hint()),
    ))
}

/// The flag that names the desktop content root.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const CONTENT_FLAG: &str = "--content";
/// The environment variable that names it when the flag is absent.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const CONTENT_VARIABLE: &str = "RGE_CONTENT_DIR";

/// The directory the game's content is read from, and what chose it.
#[cfg(not(target_os = "android"))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct ContentRoot {
    path: std::path::PathBuf,
    origin: ContentRootOrigin,
}

/// What chose the content root. A missing file's message says it, so a
/// root given explicitly is reported as given, and only a root that fell
/// back to the working directory suggests running elsewhere.
#[cfg(not(target_os = "android"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContentRootOrigin {
    /// `--content <dir>` on the command line.
    #[cfg(not(target_os = "ios"))]
    CommandLine,
    /// `RGE_CONTENT_DIR` in the environment.
    #[cfg(not(target_os = "ios"))]
    Environment,
    /// Neither was given, so the working directory is the root.
    #[cfg(not(target_os = "ios"))]
    WorkingDirectory,
    /// The app bundle, beside the executable.
    #[cfg(target_os = "ios")]
    AppBundle,
}

#[cfg(not(target_os = "android"))]
impl ContentRootOrigin {
    /// Appended to a missing file's message, after the root's path.
    fn hint(self) -> &'static str {
        match self {
            #[cfg(not(target_os = "ios"))]
            Self::CommandLine => ", set by --content",
            #[cfg(not(target_os = "ios"))]
            Self::Environment => ", set by RGE_CONTENT_DIR",
            #[cfg(not(target_os = "ios"))]
            Self::WorkingDirectory => {
                ", the working directory, as neither --content nor RGE_CONTENT_DIR is set; \
                 run from the game's folder or pass --content <dir>"
            }
            #[cfg(target_os = "ios")]
            Self::AppBundle => ", the app bundle",
        }
    }
}

/// iOS apps start with `/` as the working directory; assets ship inside the
/// app bundle, next to the executable.
#[cfg(target_os = "ios")]
fn asset_root() -> anyhow::Result<ContentRoot> {
    let executable = std::env::current_exe().map_err(|error| {
        anyhow::anyhow!("native asset root discovery failed from the app executable: {error}")
    })?;
    let path = executable
        .parent()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            anyhow::anyhow!("native app executable {executable:?} has no bundle directory")
        })?;
    Ok(ContentRoot {
        path,
        origin: ContentRootOrigin::AppBundle,
    })
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn asset_root() -> anyhow::Result<ContentRoot> {
    choose_content_root(
        std::env::args_os().skip(1),
        std::env::var_os(CONTENT_VARIABLE),
        std::env::current_dir,
    )
}

/// `--content <dir>` first, then `RGE_CONTENT_DIR`, then the working
/// directory.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn choose_content_root(
    args: impl Iterator<Item = std::ffi::OsString>,
    variable: Option<std::ffi::OsString>,
    working_directory: impl FnOnce() -> std::io::Result<std::path::PathBuf>,
) -> anyhow::Result<ContentRoot> {
    if let Some(path) = option_in(args, CONTENT_FLAG) {
        return Ok(ContentRoot {
            path,
            origin: ContentRootOrigin::CommandLine,
        });
    }
    if let Some(path) = variable {
        return Ok(ContentRoot {
            path: path.into(),
            origin: ContentRootOrigin::Environment,
        });
    }
    let path = working_directory().map_err(|error| {
        anyhow::anyhow!("native asset root discovery failed from current directory: {error}")
    })?;
    Ok(ContentRoot {
        path,
        origin: ContentRootOrigin::WorkingDirectory,
    })
}

#[cfg(target_os = "android")]
fn content_source(case: AssetPathCase) -> anyhow::Result<Arc<dyn AssetSource>> {
    Ok(Arc::new(apk::ApkSource::open(case)))
}

#[cfg(target_os = "android")]
mod apk {
    use engine_core::host::sources::{AssetIndex, ASSET_INDEX_FILE};
    use engine_core::{AssetEntry, AssetPathCase, AssetSource, BinaryRange, FileBytes};

    use crate::app::android::{
        apk_asset_len, apk_dir_files, read_apk_asset, read_apk_asset_mapped, read_apk_asset_range,
    };

    /// The APK `assets/` directory. Names are relative to it.
    pub(super) struct ApkSource {
        case: AssetPathCase,
        index: Option<AssetIndex>,
    }

    impl ApkSource {
        pub(super) fn open(case: AssetPathCase) -> Self {
            let index = read_apk_asset(ASSET_INDEX_FILE).ok().and_then(|bytes| {
                match std::str::from_utf8(&bytes) {
                    Ok(text) => AssetIndex::parse(text)
                        .map_err(|error| {
                            engine_core::log::warn!("ignoring the APK asset index: {error:#}")
                        })
                        .ok(),
                    Err(_) => None,
                }
            });
            Self { case, index }
        }

        fn stored_path(&self, path: &str) -> anyhow::Result<String> {
            match &self.index {
                Some(index) => Ok(index
                    .resolve(path, self.case)?
                    .map_or_else(|| path.to_string(), str::to_string)),
                None => Ok(path.to_string()),
            }
        }
    }

    impl AssetSource for ApkSource {
        fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            read_apk_asset(&self.stored_path(path)?)
        }

        fn read_range(
            &self,
            path: &str,
            range: std::ops::Range<u64>,
        ) -> anyhow::Result<BinaryRange> {
            read_apk_asset_range(&self.stored_path(path)?, path, range)
        }

        fn read_mapped(&self, path: &str) -> anyhow::Result<FileBytes> {
            read_apk_asset_mapped(&self.stored_path(path)?)
        }

        fn probe(&self, path: &str) -> anyhow::Result<Option<AssetEntry>> {
            if let Some(index) = &self.index {
                return index.probe(path, self.case);
            }
            let name = path.rsplit('/').next().unwrap_or(path);
            if let Some(len) = apk_asset_len(path) {
                return Ok(Some(AssetEntry::file(name, len)));
            }
            // Without an index only directories holding files are visible.
            Ok(apk_dir_files(path)
                .filter(|files| !files.is_empty())
                .map(|_| AssetEntry::directory(name)))
        }

        fn list(&self, path: &str) -> anyhow::Result<Vec<AssetEntry>> {
            if let Some(index) = &self.index {
                return index.list(path, self.case);
            }
            let files = apk_dir_files(path)
                .filter(|files| !files.is_empty())
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "no APK asset directory {path:?}; without {ASSET_INDEX_FILE} Android lists files only"
                    )
                })?;
            Ok(files
                .into_iter()
                .map(|name| {
                    let full = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}/{name}")
                    };
                    AssetEntry::file(name, apk_asset_len(&full).unwrap_or(0))
                })
                .collect())
        }
    }
}
