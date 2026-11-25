//! Host building blocks for asset sources (ADR 0039).
//!
//! [`AssetIndex`] parses `asset-index.txt`, the listing that sources which
//! cannot list themselves (the web origin, the Android APK) ship at their
//! root, and answers lookups, probes, and listings from it under either path
//! case policy. [`DirectorySource`] serves a directory tree with blocking
//! filesystem calls for the hosts that have one (desktop, iOS, libretro, and
//! user directories), and maps whole files with the function its host gives
//! it ([`MapFile`], ADR 0098). Both take paths already normalized by
//! `Assets`.

use crate::{AssetEntry, AssetNotFound, AssetPathCase, Result};

/// The index file's name at a source root.
pub const ASSET_INDEX_FILE: &str = "asset-index.txt";

/// Files listed by `asset-index.txt`: one `<size in bytes> <path>` line per
/// file, paths relative to the source root with `/` separators, `#`
/// comments and blank lines ignored. Directories are implied by paths.
#[derive(Debug, Clone, Default)]
pub struct AssetIndex {
    /// Sorted by path.
    files: Vec<IndexedFile>,
}

#[derive(Debug, Clone)]
struct IndexedFile {
    path: String,
    size: u64,
}

impl AssetIndex {
    pub fn parse(text: &str) -> Result<Self> {
        let mut files = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let (size, path) = line.split_once(' ').ok_or_else(|| {
                anyhow::anyhow!(
                    "{ASSET_INDEX_FILE} line {}: expected `<size> <path>`",
                    number + 1
                )
            })?;
            let size = size.parse().map_err(|_| {
                anyhow::anyhow!("{ASSET_INDEX_FILE} line {}: bad size {size:?}", number + 1)
            })?;
            let path = path.strip_prefix("./").unwrap_or(path);
            anyhow::ensure!(
                !path.is_empty() && !path.starts_with('/') && !path.split('/').any(str::is_empty),
                "{ASSET_INDEX_FILE} line {}: bad path {path:?}",
                number + 1
            );
            files.push(IndexedFile {
                path: path.to_string(),
                size,
            });
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Self { files })
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The stored path of file `path`, or `None` when it is not listed.
    pub fn resolve(&self, path: &str, case: AssetPathCase) -> Result<Option<&str>> {
        Ok(self.find_file(path, case)?.map(|file| file.path.as_str()))
    }

    pub fn probe(&self, path: &str, case: AssetPathCase) -> Result<Option<AssetEntry>> {
        if let Some(file) = self.find_file(path, case)? {
            return Ok(Some(AssetEntry::file(
                last_component(&file.path),
                file.size,
            )));
        }
        let wanted: Vec<&str> = path.split('/').collect();
        let directory = self.files.iter().find_map(|file| {
            let parts: Vec<&str> = file.path.split('/').collect();
            (parts.len() > wanted.len() && components_match(&parts[..wanted.len()], &wanted, case))
                .then(|| parts[wanted.len() - 1])
        });
        Ok(directory.map(AssetEntry::directory))
    }

    /// Entries directly inside `directory` (`""` for the root).
    pub fn list(&self, directory: &str, case: AssetPathCase) -> Result<Vec<AssetEntry>> {
        let wanted: Vec<&str> = if directory.is_empty() {
            Vec::new()
        } else {
            directory.split('/').collect()
        };
        let mut entries: Vec<AssetEntry> = Vec::new();
        let mut found = wanted.is_empty();
        for file in &self.files {
            let parts: Vec<&str> = file.path.split('/').collect();
            if parts.len() <= wanted.len()
                || !components_match(&parts[..wanted.len()], &wanted, case)
            {
                continue;
            }
            found = true;
            let name = parts[wanted.len()];
            let entry = if parts.len() == wanted.len() + 1 {
                AssetEntry::file(name, file.size)
            } else {
                AssetEntry::directory(name)
            };
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
        if !found {
            return Err(AssetNotFound::new(directory)
                .hint(format_args!("no such directory in {ASSET_INDEX_FILE}"))
                .into());
        }
        Ok(entries)
    }

    fn find_file(&self, path: &str, case: AssetPathCase) -> Result<Option<&IndexedFile>> {
        if let Ok(at) = self
            .files
            .binary_search_by(|file| file.path.as_str().cmp(path))
        {
            return Ok(Some(&self.files[at]));
        }
        if case == AssetPathCase::Exact {
            return Ok(None);
        }
        let folded = path.to_lowercase();
        let mut matches = self
            .files
            .iter()
            .filter(|file| file.path.to_lowercase() == folded);
        let first = matches.next();
        if let Some(second) = matches.next() {
            anyhow::bail!(
                "asset path {path:?} matches both {:?} and {:?} when case is ignored",
                first.map(|file| &file.path),
                second.path
            );
        }
        Ok(first)
    }
}

fn last_component(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn components_match(stored: &[&str], wanted: &[&str], case: AssetPathCase) -> bool {
    stored
        .iter()
        .zip(wanted)
        .all(|(stored, wanted)| match case {
            AssetPathCase::Exact => stored == wanted,
            AssetPathCase::Insensitive => stored.to_lowercase() == wanted.to_lowercase(),
        })
}

#[cfg(not(target_arch = "wasm32"))]
pub use directory::{DirectorySource, MapFile};
pub use subfolder::SubfolderSource;

mod subfolder;

#[cfg(not(target_arch = "wasm32"))]
mod directory {
    use std::fs;
    use std::io::{Read, Seek, SeekFrom};
    use std::ops::Range;
    use std::path::{Path, PathBuf};

    use crate::loading::{check_range_start, map_or_read};
    use crate::{
        AssetEntry, AssetNotFound, AssetPathCase, AssetSource, BinaryRange, FileBytes, Result,
    };

    /// How a host maps `length` bytes of `file` from `offset`, read-only.
    /// `engine-core` has no mapping of its own (ADR 0003): native hosts
    /// pass one built on their mapping crate. It reports a failure for want
    /// of memory as `std::io::ErrorKind::OutOfMemory`.
    pub type MapFile =
        fn(file: &fs::File, offset: u64, length: usize) -> std::io::Result<FileBytes>;

    /// The name `path` has in its directory. On a case-insensitive filesystem
    /// (Windows, and macOS by default) a path opens under any spelling, so the
    /// path itself only knows the spelling that was asked for.
    pub(super) fn stored_name(path: &Path) -> String {
        let requested = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(entries) = path.parent().and_then(|parent| fs::read_dir(parent).ok()) else {
            return requested;
        };
        let folded = requested.to_lowercase();
        let mut stored = None;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // A case-sensitive filesystem can also hold a name differing only
            // in case, and the path means this exact one.
            if name == requested {
                return requested;
            }
            if stored.is_none() && name.to_lowercase() == folded {
                stored = Some(name);
            }
        }
        stored.unwrap_or(requested)
    }

    /// A directory tree served with blocking filesystem calls.
    #[derive(Debug, Clone)]
    pub struct DirectorySource {
        root: PathBuf,
        case: AssetPathCase,
        /// Added to read errors, for example how to point the host at
        /// another root.
        hint: &'static str,
        /// Maps whole files for `read_mapped`; without one they are read.
        map_file: Option<MapFile>,
    }

    impl DirectorySource {
        pub fn new(root: impl Into<PathBuf>, case: AssetPathCase) -> Self {
            Self {
                root: root.into(),
                case,
                hint: "",
                map_file: None,
            }
        }

        pub fn with_hint(mut self, hint: &'static str) -> Self {
            self.hint = hint;
            self
        }

        /// Map whole files with `map_file` for `Assets::load_binary_mapped`.
        pub fn mapping_files_with(mut self, map_file: MapFile) -> Self {
            self.map_file = Some(map_file);
            self
        }

        pub fn root(&self) -> &Path {
            &self.root
        }

        /// The filesystem path for `path`, or `None` when nothing matches.
        /// Exact paths are not checked for existence; the caller's call
        /// reports a missing file.
        pub fn resolve(&self, path: &str) -> Result<Option<PathBuf>> {
            if path.is_empty() {
                return Ok(Some(self.root.clone()));
            }
            if self.case == AssetPathCase::Exact {
                return Ok(Some(self.root.join(path)));
            }
            let mut resolved = self.root.clone();
            for component in path.split('/') {
                let exact = resolved.join(component);
                if fs::symlink_metadata(&exact).is_ok() {
                    resolved = exact;
                    continue;
                }
                let Ok(entries) = fs::read_dir(&resolved) else {
                    return Ok(None);
                };
                let folded = component.to_lowercase();
                let mut matches = entries.filter_map(|entry| {
                    let name = entry.ok()?.file_name().into_string().ok()?;
                    (name.to_lowercase() == folded).then_some(name)
                });
                let Some(first) = matches.next() else {
                    return Ok(None);
                };
                if let Some(second) = matches.next() {
                    anyhow::bail!(
                        "asset path {path:?} is ambiguous in {resolved:?}: {first:?} and {second:?} differ only in case"
                    );
                }
                resolved.push(first);
            }
            Ok(Some(resolved))
        }

        fn resolve_existing(&self, path: &str) -> Result<PathBuf> {
            self.resolve(path)?
                .ok_or_else(|| self.not_found(path, &self.root.join(path)))
        }

        fn not_found(&self, path: &str, resolved: &Path) -> anyhow::Error {
            AssetNotFound::new(path)
                .hint(format_args!(
                    "looked at {resolved:?}, root {:?}{}",
                    self.root, self.hint
                ))
                .into()
        }

        fn io_error(&self, path: &str, resolved: &Path, error: std::io::Error) -> anyhow::Error {
            // `NotADirectory`: a directory on the way is a file.
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) {
                return self.not_found(path, resolved);
            }
            anyhow::anyhow!("failed to read asset {path:?} at {resolved:?}: {error}")
        }
    }

    impl AssetSource for DirectorySource {
        fn read(&self, path: &str) -> Result<Vec<u8>> {
            let resolved = self.resolve_existing(path)?;
            fs::read(&resolved).map_err(|error| self.io_error(path, &resolved, error))
        }

        /// A regular file through the host's mapping, as `map_or_read`
        /// says; anything else, or every file without a mapping, as `read`.
        fn read_mapped(&self, path: &str) -> Result<FileBytes> {
            let Some(map_file) = self.map_file else {
                return self.read(path).map(FileBytes::from);
            };
            let resolved = self.resolve_existing(path)?;
            let file =
                fs::File::open(&resolved).map_err(|error| self.io_error(path, &resolved, error))?;
            let metadata = file
                .metadata()
                .map_err(|error| self.io_error(path, &resolved, error))?;
            if !metadata.is_file() {
                // A directory or a device: `read` reports or reads it.
                return self.read(path).map(FileBytes::from);
            }
            map_or_read(
                path,
                metadata.len(),
                |length| map_file(&file, 0, length),
                || self.read(path),
            )
        }

        fn read_range(&self, path: &str, range: Range<u64>) -> Result<BinaryRange> {
            let resolved = self.resolve_existing(path)?;
            let mut file =
                fs::File::open(&resolved).map_err(|error| self.io_error(path, &resolved, error))?;
            let len = file.metadata()?.len();
            check_range_start(path, &range, len)?;
            file.seek(SeekFrom::Start(range.start))?;
            let mut bytes = Vec::new();
            file.take(range.end.saturating_sub(range.start))
                .read_to_end(&mut bytes)?;
            Ok(BinaryRange::new(range.start, bytes).with_file_length(len))
        }

        fn probe(&self, path: &str) -> Result<Option<AssetEntry>> {
            let Some(resolved) = self.resolve(path)? else {
                return Ok(None);
            };
            let Ok(metadata) = fs::metadata(&resolved) else {
                return Ok(None);
            };
            let name = stored_name(&resolved);
            Ok(Some(if metadata.is_dir() {
                AssetEntry::directory(name)
            } else {
                AssetEntry::file(name, metadata.len())
            }))
        }

        fn list(&self, path: &str) -> Result<Vec<AssetEntry>> {
            let resolved = self.resolve_existing(path)?;
            let entries =
                fs::read_dir(&resolved).map_err(|error| self.io_error(path, &resolved, error))?;
            let mut listed = Vec::new();
            for entry in entries {
                let entry = entry?;
                let Ok(name) = entry.file_name().into_string() else {
                    continue; // not representable as an asset path
                };
                let metadata = entry.metadata()?;
                listed.push(if metadata.is_dir() {
                    AssetEntry::directory(name)
                } else {
                    AssetEntry::file(name, metadata.len())
                });
            }
            Ok(listed)
        }
    }
}

#[cfg(test)]
mod app_source_tests;
#[cfg(test)]
mod mapped_tests;
#[cfg(test)]
mod not_found_tests;
#[cfg(test)]
mod optional_load_tests;
#[cfg(test)]
mod range_tests;
#[cfg(test)]
mod tests;
