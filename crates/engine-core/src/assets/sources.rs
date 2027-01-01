//! Asset sources and metadata queries on the `Assets` facade (ADR 0039).
//!
//! Mounting registers a game `AssetSource` under `name://`. Probes and
//! listings reserve fresh handles that hosts answer from the path's source;
//! ranged reads share handles per path and range. Request routing lives in
//! `request.rs`; hosts answer through `loading::serve_request` or their own
//! asynchronous I/O.

use std::any::TypeId;
use std::ops::Range;
use std::sync::Arc;

use super::MissingFile;
use crate::loading::{
    normalize_directory_path, normalize_root_path, valid_source_name, APP_SOURCE, USER_SOURCE,
};
use crate::{
    AssetListing, AssetPathCase, AssetProbe, AssetSource, Assets, BinaryAsset, BinaryAssetData,
    Handle, LoadOperation, Result,
};

/// Prefixes that would read as URLs; never mountable.
const RESERVED_SOURCES: &[&str] = &[
    USER_SOURCE,
    APP_SOURCE,
    "http",
    "https",
    "file",
    "data",
    "blob",
];

impl Assets {
    /// Serve `name://...` paths from `source`, replacing an earlier mount of
    /// the same name. Names are two or more lowercase letters, digits, or
    /// `-`. `user`, `app` and URL schemes are reserved. Loads already started keep
    /// the source they started with.
    pub fn mount(&mut self, name: &str, source: impl AssetSource) -> Result<()> {
        anyhow::ensure!(
            valid_source_name(name),
            "asset source name {name:?} must be two or more lowercase letters, digits, or '-'"
        );
        anyhow::ensure!(
            !RESERVED_SOURCES.contains(&name),
            "asset source name {name:?} is reserved"
        );
        self.shared.mount(name, Arc::new(source));
        Ok(())
    }

    /// Stop serving new requests for `name://`. Existing handles stay
    /// valid, and another load of a cached path can return the same handle.
    /// Unload those entries before loading replacement content under the
    /// same name. Returns whether a source was mounted under that name.
    pub fn unmount(&mut self, name: &str) -> bool {
        self.shared.unmount(name)
    }

    /// Ask whether a file or directory exists at `path`, and its size. Each
    /// call is a fresh query; `unload` the handle once read.
    pub fn probe(&mut self, path: &str) -> Handle<AssetProbe> {
        self.query(normalize_root_path(path), LoadOperation::Probe)
    }

    /// List the entries directly inside directory `path` (`""` or
    /// `"user://"` for a source's root), sorted by name. Each call is a
    /// fresh query; a missing directory fails the handle.
    pub fn list(&mut self, path: &str) -> Handle<AssetListing> {
        self.query(normalize_directory_path(path), LoadOperation::List)
    }

    /// Read bytes `range` of the file at `path`, for formats that keep an
    /// index of their contents (read the header, then the parts needed). A
    /// range past the end of the file is shortened, and one starting exactly
    /// at the end is empty; one starting past it fails with
    /// `AssetRangePastEnd`. Requests for the same path and range share a
    /// handle.
    ///
    /// `take_binary` returns exactly the range. Some sources must fetch the
    /// whole file to answer (a web server that ignores `Range`, a mounted
    /// source with no `read_range` of its own); `take_binary_range` hands
    /// over everything that was fetched, so the next range need not fetch
    /// the file again.
    pub fn load_binary_range(&mut self, path: &str, range: Range<u64>) -> BinaryAsset {
        self.load_binary_range_reporting(path, range, MissingFile::Warn)
    }

    /// [`load_binary_range`](Self::load_binary_range) for one place a search
    /// looks in: a missing file is not a warning. See
    /// [`load_optional`](Self::load_optional).
    pub fn load_optional_binary_range(&mut self, path: &str, range: Range<u64>) -> BinaryAsset {
        self.load_binary_range_reporting(path, range, MissingFile::Expected)
    }

    fn load_binary_range_reporting(
        &mut self,
        path: &str,
        range: Range<u64>,
        missing: MissingFile,
    ) -> BinaryAsset {
        let handle = match normalize_root_path(path) {
            Ok(path) => Handle::from_key(self.shared.reserve_generic(
                &path,
                TypeId::of::<BinaryAssetData>(),
                std::any::type_name::<BinaryAssetData>(),
                LoadOperation::ReadRange(range),
                missing,
            )),
            Err(error) => self.shared.failed_handle::<BinaryAssetData>(error),
        };
        BinaryAsset::from_handle(handle)
    }

    /// How hosts match path case (`GameConfig::asset_path_case`).
    pub fn path_case(&self) -> AssetPathCase {
        self.shared.path_case()
    }

    /// A counter that goes up each time new player content reaches
    /// `user://`: a browser import (`HostEffect::ImportUserContent`) or files
    /// dropped on the game. Keep the last value you saw and list `user://`
    /// again when it differs. It starts at 0 and never changes on hosts
    /// where players copy files into a folder themselves.
    pub fn user_content_revision(&self) -> u64 {
        self.user_content_revision
    }

    #[doc(hidden)]
    pub fn set_path_case(&mut self, case: AssetPathCase) {
        self.shared.set_path_case(case);
    }

    #[doc(hidden)]
    pub fn note_user_content_changed(&mut self) {
        self.user_content_revision = self.user_content_revision.wrapping_add(1);
    }

    fn query<T: crate::Asset>(
        &mut self,
        path: Result<String>,
        operation: LoadOperation,
    ) -> Handle<T> {
        match path {
            Ok(path) => Handle::from_key(self.shared.reserve_generic(
                &path,
                TypeId::of::<T>(),
                std::any::type_name::<T>(),
                operation,
                MissingFile::Warn,
            )),
            Err(error) => self.shared.failed_handle::<T>(error),
        }
    }
}
