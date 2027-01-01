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
    decode_load_request_with_deps, Asset, BinaryAssetData, CompletedLoad, FileBytes, LoadDeps,
    LoadRequest, LoadedAsset, Result,
};

/// Nothing is at an asset path: the file, or a directory on the way to it,
/// does not exist (ADR 0047).
///
/// A failed load of a missing file holds this error instead of
/// `AssetLoadFailed`, with `path` as the game wrote it (including any
/// `user://` or `name://` prefix), so a game can tell "not there" from "there
/// but broken": `error.is::<AssetNotFound>()`. Network errors, server errors
/// and permission errors are ordinary failures. A dependency requested
/// through `LoadDeps` has its own handle and can fail independently.
/// A loader returning this error for a different path fails the parent
/// with `AssetLoadFailed`.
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

/// An `app://` path on a host without program files, such as libretro
/// (ADR 0074).
///
/// Unlike [`AssetNotFound`], it says nothing about the file: no file under
/// that source can load on this host. A game that ships a file both ways,
/// compiled in on some hosts and fetched on others, can tell
/// `error.is::<AssetSourceUnavailable>()` apart from a broken deployment.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("asset {path:?} can't load: this host has no {source_name}:// files")]
pub struct AssetSourceUnavailable {
    /// The path, with its source prefix.
    pub path: String,
    /// The source's name, without `://`.
    pub source_name: String,
}

/// A ranged read started past the end of its file (ADR 0048).
///
/// A failed `load_binary_range` holds this error instead of
/// `AssetLoadFailed`, with `path` as the game wrote it, so a game can tell a
/// bad offset from a network error: `error.is::<AssetRangePastEnd>()`. A range
/// starting exactly at the end is not an error; it reads as empty.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "range {range:?} starts past the end of asset {path:?} ({})",
    describe_length(*.file_length)
)]
pub struct AssetRangePastEnd {
    /// The file that was read.
    pub path: String,
    /// The range that was asked for.
    pub range: Range<u64>,
    /// The file's size in bytes, when the source could tell. A cross-origin
    /// web server may hide it.
    pub file_length: Option<u64>,
}

fn describe_length(file_length: Option<u64>) -> String {
    file_length.map_or_else(
        || "its length is unknown".to_string(),
        |length| format!("{length} bytes"),
    )
}

/// Bytes of a file as a ranged read fetched them (ADR 0048): at least what
/// was asked for up to the end of the file, possibly the whole file.
/// `Assets::take_binary_range` returns
/// one, and `AssetSource::read_range` builds one.
///
/// A source that cannot read part of a file, or a web server that ignores
/// `Range`, has already fetched all of it. Keeping those bytes lets a game
/// finish in one pass instead of fetching the file again for its next range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryRange {
    /// Where `bytes` starts in the file.
    pub start: u64,
    /// The bytes, which can begin before and end after the requested range.
    pub bytes: Vec<u8>,
    /// The file's size in bytes, when the source could tell. A cross-origin
    /// web server may hide it.
    pub file_length: Option<u64>,
}

impl BinaryRange {
    /// `bytes` starting at offset `start` of a file of unknown size. Sources
    /// that know the size add it with [`Self::with_file_length`].
    pub fn new(start: u64, bytes: Vec<u8>) -> Self {
        Self {
            start,
            bytes,
            file_length: None,
        }
    }

    /// A whole file.
    pub fn whole_file(bytes: Vec<u8>) -> Self {
        Self {
            start: 0,
            file_length: Some(bytes.len() as u64),
            bytes,
        }
    }

    /// Bytes `range` of `file`, copied out and shortened at its end, for a
    /// source that keeps the file in memory. A range starting past the end
    /// is an `AssetRangePastEnd` error naming `path`; one starting exactly at
    /// the end is empty.
    pub fn from_slice(path: &str, file: &[u8], range: Range<u64>) -> Result<Self> {
        let length = file.len() as u64;
        check_range_start(path, &range, length)?;
        let end = range.end.min(length).max(range.start);
        let bytes = file[range.start as usize..end as usize].to_vec();
        Ok(Self::new(range.start, bytes).with_file_length(length))
    }

    /// Record the file's size in bytes.
    pub fn with_file_length(mut self, file_length: u64) -> Self {
        self.file_length = Some(file_length);
        self
    }

    /// Whether `bytes` is the whole file. `false` when the file's size is
    /// unknown.
    pub fn is_whole_file(&self) -> bool {
        self.start == 0 && self.file_length == Some(self.bytes.len() as u64)
    }

    /// The part of the file in `range`, or `None` when these bytes do not
    /// reach it. A range past the end of the file is shortened, when the
    /// file's size is known.
    pub fn get(&self, range: Range<u64>) -> Option<&[u8]> {
        let held_end = self.start + self.bytes.len() as u64;
        let end = match self.file_length {
            Some(length) => range.end.min(length),
            None => range.end,
        }
        .max(range.start);
        if range.start < self.start || end > held_end {
            return None;
        }
        let from = (range.start - self.start) as usize;
        let to = (end - self.start) as usize;
        Some(&self.bytes[from..to])
    }
}

/// Fail with `AssetRangePastEnd` unless `range` starts inside a file of
/// `file_length` bytes, or exactly at its end.
pub fn check_range_start(path: &str, range: &Range<u64>, file_length: u64) -> Result<()> {
    if range.start > file_length {
        return Err(AssetRangePastEnd {
            path: path.to_owned(),
            range: range.clone(),
            file_length: Some(file_length),
        }
        .into());
    }
    Ok(())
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

    /// Bytes covering `range` of the file, shortened at its end; answers
    /// `Assets::load_binary_range`. The answer may cover more than the range.
    /// A range starting past the end is an `AssetRangePastEnd` error, and one
    /// starting exactly at the end is empty.
    ///
    /// The default reads the whole file and answers with all of it, so a
    /// game can use the rest instead of paying for another whole read.
    /// Override it when the source can read part of a file directly, such as
    /// by seeking.
    fn read_range(&self, path: &str, range: Range<u64>) -> Result<BinaryRange> {
        let _ = range;
        Ok(BinaryRange::whole_file(self.read(path)?))
    }

    /// The whole file, as a read-only memory mapping where the source can
    /// map it; answers `Assets::load_binary_mapped` (ADR 0098). A missing
    /// file is an `AssetNotFound` error.
    ///
    /// The default reads the file with `read` and keeps those bytes on the
    /// heap. A source holding a file that is already in memory, or one
    /// that wraps another source, overrides it to hand over what it has.
    fn read_mapped(&self, path: &str) -> Result<FileBytes> {
        self.read(path).map(FileBytes::from)
    }

    /// The entry at `path`, or `None` when there is nothing there.
    fn probe(&self, path: &str) -> Result<Option<AssetEntry>>;

    /// The entries directly inside directory `path`. A missing directory is
    /// an `AssetNotFound` error.
    fn list(&self, path: &str) -> Result<Vec<AssetEntry>>;
}

/// What a request asks of its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOperation {
    /// The whole file, decoded by the request's loader.
    Read,
    /// Part of a file, as raw bytes (`load_binary_range`).
    ReadRange(Range<u64>),
    /// The whole file as raw bytes, mapped where the source can map it
    /// (`load_binary_mapped`).
    ReadMapped,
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
    /// `app://`: files shipped with the program.
    App,
    /// A source the game mounted.
    Game(Arc<dyn AssetSource>),
}

impl std::fmt::Debug for RequestSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Content => f.write_str("Content"),
            Self::User => f.write_str("User"),
            Self::App => f.write_str("App"),
            Self::Game(_) => f.write_str("Game"),
        }
    }
}

/// The blocking sources a host answers requests from.
#[derive(Clone, Copy)]
pub struct ServedSources<'a> {
    /// The game's own content.
    pub content: &'a dyn AssetSource,
    /// `user://`, when the host keeps player content.
    pub user: Option<&'a dyn AssetSource>,
    /// `app://`, when the host has files shipped with the program.
    pub app: Option<&'a dyn AssetSource>,
}

impl<'a> ServedSources<'a> {
    /// Content only: no `user://` or `app://`.
    pub fn content(content: &'a dyn AssetSource) -> Self {
        Self {
            content,
            user: None,
            app: None,
        }
    }
}

/// Answer `request` with blocking calls on one of `sources`, or the
/// request's own game source. A request for a source the host lacks fails
/// with [`AssetSourceUnavailable`] for `app://`, and [`AssetNotFound`] for
/// `user://`, as before `app://` existed.
pub fn serve_request(
    request: &LoadRequest,
    sources: ServedSources<'_>,
    deps: LoadDeps,
) -> CompletedLoad {
    let source: &dyn AssetSource = match &request.source {
        RequestSource::Content => sources.content,
        RequestSource::User => match sources.user {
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
        RequestSource::App => match sources.app {
            Some(app) => app,
            None => {
                return CompletedLoad::failed_error(
                    request,
                    AssetSourceUnavailable {
                        path: request.path.clone(),
                        source_name: super::APP_SOURCE.to_string(),
                    }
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
        LoadOperation::ReadRange(range) => complete_query(
            request,
            source
                .read_range(path, range.clone())
                .and_then(|read| BinaryAssetData::from_range(path, range.clone(), read)),
        ),
        LoadOperation::ReadMapped => complete_query(
            request,
            source.read_mapped(path).map(BinaryAssetData::mapped),
        ),
        LoadOperation::Probe => complete_query(request, source.probe(path).map(AssetProbe::new)),
        LoadOperation::List => complete_query(request, source.list(path).map(AssetListing::new)),
    }
}

/// Deliver a probe, listing, ranged or mapped read answer (or its failure) for
/// `request`.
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
    fn ranges_of_a_file_in_memory_shorten_at_the_end() {
        let bytes = [1, 2, 3, 4];
        let slice = |range| BinaryRange::from_slice("a.pak", &bytes, range);
        assert_eq!(slice(1..3).unwrap().bytes, [2, 3]);
        assert_eq!(slice(2..99).unwrap().bytes, [3, 4]);
        assert_eq!(slice(4..8).unwrap().bytes, [] as [u8; 0]);
        assert_eq!(slice(3..1).unwrap().bytes, [] as [u8; 0]);
        let error = slice(5..8).unwrap_err();
        assert_eq!(
            error.downcast_ref::<AssetRangePastEnd>(),
            Some(&AssetRangePastEnd {
                path: "a.pak".to_string(),
                range: 5..8,
                file_length: Some(4),
            })
        );
    }

    #[test]
    fn a_binary_range_answers_for_the_part_of_the_file_it_holds() {
        let known = BinaryRange::new(10, vec![0, 1, 2, 3]).with_file_length(14);
        assert_eq!(known.get(11..13), Some(&[1, 2][..]));
        assert_eq!(known.get(12..99), Some(&[2, 3][..]), "shortened at the end");
        assert_eq!(known.get(14..20), Some(&[][..]), "starts at the end");
        assert_eq!(known.get(9..12), None, "starts before these bytes");
        assert!(!known.is_whole_file());

        let unknown = BinaryRange::new(10, vec![0, 1, 2, 3]);
        assert_eq!(unknown.get(11..14), Some(&[1, 2, 3][..]));
        assert_eq!(unknown.get(12..99), None, "the end of the file is unknown");

        let whole = BinaryRange::whole_file(vec![7, 8]);
        assert!(whole.is_whole_file());
        assert_eq!(whole.get(1..9), Some(&[8][..]));
        assert_eq!(whole.get(3..9), None, "past the end");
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
