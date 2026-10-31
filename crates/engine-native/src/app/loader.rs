//! Native asset sources for the shared load worker pool.
//!
//! Loading itself runs on `engine_core::host::load_workers`; this module only
//! says where the game's content lives. Desktop reads files under the current
//! directory, iOS under the `.app` bundle, both through `DirectorySource`.
//! Android reads the APK `assets/` directory, which cannot list
//! subdirectories, so probes, listings, and case-insensitive lookups use the
//! packaged `asset-index.txt` when present (ADR 0039).

use std::sync::Arc;

use engine_core::host::load_workers::HostSources;
use engine_core::{AssetPathCase, AssetSource};

/// The sources native load workers serve.
pub(crate) fn host_sources(case: AssetPathCase) -> anyhow::Result<HostSources> {
    Ok(HostSources {
        content: content_source(case)?,
        user: None,
    })
}

#[cfg(not(target_os = "android"))]
fn content_source(case: AssetPathCase) -> anyhow::Result<Arc<dyn AssetSource>> {
    use engine_core::host::sources::DirectorySource;
    Ok(Arc::new(DirectorySource::new(asset_root()?, case).with_hint(
        ". Run native examples from the workspace or game project root so relative asset paths resolve.",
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
    use engine_core::{AssetEntry, AssetPathCase, AssetSource};

    use crate::app::android::{apk_asset_len, apk_dir_files, read_apk_asset};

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
