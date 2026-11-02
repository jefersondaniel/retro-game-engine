//! Native asset sources for the shared load worker pool.
//!
//! Loading itself runs on `engine_core::host::load_workers`; this module only
//! says where content lives (ADR 0039). Desktop reads the game's files under
//! the current directory (or `--content <dir>` / `RGE_CONTENT_DIR`), iOS
//! under the `.app` bundle, both through `DirectorySource`. Android reads the
//! APK `assets/` directory, which cannot list subdirectories, so probes,
//! listings, and case-insensitive lookups use the packaged `asset-index.txt`
//! when present.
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
    use engine_core::host::sources::DirectorySource;
    Ok(HostSources {
        content: content_source(case)?,
        user: user_root()
            .map(|root| Arc::new(DirectorySource::new(root, case)) as Arc<dyn AssetSource>),
    })
}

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
    use super::option_in;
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
    use engine_core::host::sources::DirectorySource;
    Ok(Arc::new(DirectorySource::new(asset_root()?, case).with_hint(
        ". Run native examples from the workspace or game project root so relative asset paths resolve, or pass --content <dir>.",
    )))
}

/// iOS apps start with `/` as the working directory; assets ship inside the
/// app bundle, next to the executable.
#[cfg(target_os = "ios")]
fn asset_root() -> anyhow::Result<std::path::PathBuf> {
    let executable = std::env::current_exe().map_err(|error| {
        anyhow::anyhow!("native asset root discovery failed from the app executable: {error}")
    })?;
    executable
        .parent()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            anyhow::anyhow!("native app executable {executable:?} has no bundle directory")
        })
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn asset_root() -> anyhow::Result<std::path::PathBuf> {
    if let Some(root) = launch_option("--content", "RGE_CONTENT_DIR") {
        return Ok(root);
    }
    std::env::current_dir().map_err(|error| {
        anyhow::anyhow!("native asset root discovery failed from current directory: {error}")
    })
}

#[cfg(target_os = "android")]
fn content_source(case: AssetPathCase) -> anyhow::Result<Arc<dyn AssetSource>> {
    Ok(Arc::new(apk::ApkSource::open(case)))
}

#[cfg(target_os = "android")]
mod apk {
    use engine_core::host::sources::{AssetIndex, ASSET_INDEX_FILE};
    use engine_core::{AssetEntry, AssetPathCase, AssetSource, BinaryRange};

    use crate::app::android::{apk_asset_len, apk_dir_files, read_apk_asset, read_apk_asset_range};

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
