//! Asset sources, metadata query results, and the shared request server.
//!
//! An [`AssetSource`] answers reads, ranged reads, and metadata queries for
//! one path namespace (ADR 0039). Games mount their own (archives, packs,
//! generated content) with `Assets::mount`; hosts implement the same trait
//! for the game's content and `user://` where reads are blocking
//! (`host::sources::DirectorySource` and the Android APK). [`serve_request`]
//! turns one `LoadRequest` into a `CompletedLoad` against such sources; hosts
//! with asynchronous I/O (the browser) answer content and `user://` requests
//! themselves and only use it for game sources.

use std::ops::Range;
use std::sync::Arc;

use crate::{
    decode_load_request_with_deps, Asset, CompletedLoad, LoadDeps, LoadRequest, LoadedAsset, Result,
};

/// Nothing is at an asset path: the file, or a directory on the way to it,
/// does not exist (ADR 0047).
///
/// A failed load of a missing file holds this error instead of
/// `AssetLoadFailed`, with `path` as the game wrote it (including any
/// `user://` or `name://` prefix), so a game can tell "not there" from "there
/// but broken": `error.is::<AssetNotFound>()`. Network errors, server errors
/// and permission errors are ordinary failures. A missing file that a loader
/// asked for as a dependency fails the asset that needed it with
/// `AssetLoadFailed`, since that asset itself exists.
///
/// `AssetSource`s return it for a missing path from `read`, `read_range` and
/// `list`; anything else they return is a failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("asset {path:?} not found{detail}")]
pub struct AssetNotFound {
    /// The missing path.
    pub path: String,
    detail: String,
}

impl AssetNotFound {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            detail: String::new(),
        }
    }

    /// Add where the source looked, or a hint for fixing it, to the message.
    pub fn hint(mut self, detail: impl std::fmt::Display) -> Self {
        self.detail = format!(" ({detail})");
        self
    }

    /// The same error for the path as the game wrote it.
    pub(crate) fn for_path(&self, path: &str) -> Self {
        Self {
            path: path.to_owned(),
            detail: self.detail.clone(),
        }
    }
}

/// Whether a directory entry is a file or a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetEntryKind {
    /// A readable file.
    File,
    /// A directory that `Assets::list` can open.
    Directory,
}

/// One file or directory, as a source stores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetEntry {
    /// The last path component with the case the source stores, which may
    /// differ from the request under `AssetPathCase::Insensitive`.
    pub name: String,
    /// File or directory.
    pub kind: AssetEntryKind,
    /// Size in bytes; 0 for directories.
    pub size: u64,
}

impl AssetEntry {
    /// A file entry, as sources return from `probe` and `list`.
    pub fn file(name: impl Into<String>, size: u64) -> Self {
        Self {
            name: name.into(),
            kind: AssetEntryKind::File,
            size,
        }
    }

    /// A directory entry; its size is 0.
    pub fn directory(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: AssetEntryKind::Directory,
            size: 0,
        }
    }

    /// Whether this is a file.
    pub fn is_file(&self) -> bool {
        self.kind == AssetEntryKind::File
    }

    /// Whether this is a directory.
    pub fn is_directory(&self) -> bool {
        self.kind == AssetEntryKind::Directory
    }
}

/// The answer to `Assets::probe`: the entry at a path, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetProbe {
    entry: Option<AssetEntry>,
}

impl AssetProbe {
    /// Hosts build answers; games read them through `Assets::get`.
    pub fn new(entry: Option<AssetEntry>) -> Self {
        Self { entry }
    }

    /// What is at the path, with the name as stored.
    pub fn entry(&self) -> Option<&AssetEntry> {
        self.entry.as_ref()
    }

    /// Whether anything is at the path.
    pub fn exists(&self) -> bool {
        self.entry.is_some()
    }

    /// Whether a file is at the path.
    pub fn is_file(&self) -> bool {
        self.entry.as_ref().is_some_and(AssetEntry::is_file)
    }

    /// Whether a directory is at the path.
    pub fn is_directory(&self) -> bool {
        self.entry.as_ref().is_some_and(AssetEntry::is_directory)
    }

    /// The file size in bytes, or `None` when nothing is there.
    pub fn size(&self) -> Option<u64> {
        self.entry.as_ref().map(|entry| entry.size)
    }
}

impl Asset for AssetProbe {}

/// The answer to `Assets::list`: a directory's entries, sorted by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssetListing {
    entries: Vec<AssetEntry>,
}

impl AssetListing {
    /// Hosts build answers; the entries are sorted here.
    pub fn new(mut entries: Vec<AssetEntry>) -> Self {
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Self { entries }
    }

    /// Every entry, sorted by name.
    pub fn entries(&self) -> &[AssetEntry] {
        &self.entries
    }

    /// The files, sorted by name.
    pub fn files(&self) -> impl Iterator<Item = &AssetEntry> {
        self.entries.iter().filter(|entry| entry.is_file())
    }

    /// The subdirectories, sorted by name.
    pub fn directories(&self) -> impl Iterator<Item = &AssetEntry> {
        self.entries.iter().filter(|entry| entry.is_directory())
    }
}

impl Asset for AssetListing {}

/// A namespace of readable files: `name://path` once mounted with
/// `Assets::mount`.
///
/// Paths arrive normalized and without the `name://` prefix: `/`-separated,
/// no `.` or `..`, and `""` for the source's root in `list`. Under
/// `AssetPathCase::Insensitive` a source should match case-insensitively.
/// Sources run on load threads (and on the browser main thread), so keep
/// each call short: decompress or index up front, not per read.
pub trait AssetSource: Send + Sync + 'static {
    /// The whole file. A missing file is an `AssetNotFound` error.
    fn read(&self, path: &str) -> Result<Vec<u8>>;

    /// Bytes `range` of the file, shortened at its end; answers
    /// `Assets::load_binary_range`. The default reads the whole file and
    /// copies the range out. Override it when the source can read part of a
    /// file directly, such as by seeking.
    fn read_range(&self, path: &str, range: Range<u64>) -> Result<Vec<u8>> {
        let bytes = self.read(path)?;
        Ok(slice_range(&bytes, range)?.to_vec())
    }

    /// The entry at `path`, or `None` when there is nothing there.
    fn probe(&self, path: &str) -> Result<Option<AssetEntry>>;

    /// The entries directly inside directory `path`. A missing directory is
    /// an `AssetNotFound` error.
    fn list(&self, path: &str) -> Result<Vec<AssetEntry>>;
}

/// The part of `bytes` in `range`, shortened at the end. A range starting
/// past the end is an error; one starting exactly at the end is empty.
pub fn slice_range(bytes: &[u8], range: Range<u64>) -> Result<&[u8]> {
    let len = bytes.len() as u64;
    anyhow::ensure!(
        range.start <= len,
        "range {}..{} starts past the end of a {len}-byte file",
        range.start,
        range.end
    );
    let end = range.end.min(len).max(range.start);
    Ok(&bytes[range.start as usize..end as usize])
}

/// What a request asks of its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOperation {
    /// The whole file, decoded by the request's loader.
    Read,
    /// Part of a file, as raw bytes (`load_binary_range`).
    ReadRange(Range<u64>),
    /// `Assets::probe`.
    Probe,
    /// `Assets::list`.
    List,
}

/// Which source answers a request.
#[derive(Clone)]
pub enum RequestSource {
    /// The game's own content root.
    Content,
    /// `user://`.
    User,
    /// A source the game mounted.
    Game(Arc<dyn AssetSource>),
}

impl std::fmt::Debug for RequestSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Content => f.write_str("Content"),
            Self::User => f.write_str("User"),
            Self::Game(_) => f.write_str("Game"),
        }
    }
}

/// Answer `request` with blocking calls on `content`, `user` (when the host
/// has a user directory), or the request's own game source.
pub fn serve_request(
    request: &LoadRequest,
    content: &dyn AssetSource,
    user: Option<&dyn AssetSource>,
    deps: LoadDeps,
) -> CompletedLoad {
    let source: &dyn AssetSource = match &request.source {
        RequestSource::Content => content,
        RequestSource::User => match user {
            Some(user) => user,
            None => {
                return CompletedLoad::failed_error(
                    request,
                    AssetNotFound::new(request.source_path.as_str())
                        .hint("this host has no user:// content")
                        .into(),
                )
            }
        },
        RequestSource::Game(source) => source.as_ref(),
    };
    let path = request.source_path.as_str();
    match &request.operation {
        LoadOperation::Read => match source.read(path) {
            Ok(bytes) => decode_load_request_with_deps(request, bytes, deps),
            Err(error) => CompletedLoad::failed_error(request, error),
        },
        LoadOperation::ReadRange(range) => match source.read_range(path, range.clone()) {
            Ok(bytes) => decode_load_request_with_deps(request, bytes, deps),
            Err(error) => CompletedLoad::failed_error(request, error),
        },
        LoadOperation::Probe => complete_query(request, source.probe(path).map(AssetProbe::new)),
        LoadOperation::List => complete_query(request, source.list(path).map(AssetListing::new)),
    }
}

/// Deliver a probe or listing answer (or its failure) for `request`.
pub fn complete_query<T: Asset>(request: &LoadRequest, answer: Result<T>) -> CompletedLoad {
    match answer {
        Ok(value) => CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Custom {
                type_id: std::any::TypeId::of::<T>(),
                value: Box::new(value),
            }),
        },
        Err(error) => CompletedLoad::failed_error(request, error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_shorten_at_the_end() {
        let bytes = [1, 2, 3, 4];
        assert_eq!(slice_range(&bytes, 1..3).unwrap(), &[2, 3]);
        assert_eq!(slice_range(&bytes, 2..99).unwrap(), &[3, 4]);
        assert_eq!(slice_range(&bytes, 4..8).unwrap(), &[] as &[u8]);
        assert_eq!(slice_range(&bytes, 3..1).unwrap(), &[] as &[u8]);
        assert!(slice_range(&bytes, 5..8).is_err());
    }

    #[test]
    fn listings_sort_and_split_by_kind() {
        let listing = AssetListing::new(vec![
            AssetEntry::file("b.json", 3),
            AssetEntry::directory("a"),
        ]);
        assert_eq!(listing.entries()[0].name, "a");
        assert_eq!(listing.files().count(), 1);
        assert_eq!(listing.directories().count(), 1);
    }
}
