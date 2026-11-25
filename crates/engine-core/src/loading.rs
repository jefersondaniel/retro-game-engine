//! Asset loading request contracts and dependency facade.
//!
//! `Assets` submits typed requests through channels while host runners fetch
//! bytes. Submodules own loader registration, path normalization, and built-in
//! decoding so this file can stay focused on the channel payloads shared by
//! `Assets` and host load pumps.

use std::any::{Any, TypeId};
use std::io::{Read, Seek};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

use crate::{
    Asset, BinaryAsset, BinaryAssetData, Font, GenericHandleKey, Handle, Image, ImageData, Result,
    Sound, SoundData, TtfFontData,
};

mod builtin;
mod defaults;
mod file_bytes;
mod off_thread;
mod path;
mod registry;
mod source;

pub use builtin::{
    decode_font_data, decode_image_data, decode_load_request, decode_load_request_with_deps,
    decode_sound_data,
};
pub use file_bytes::FileBytes;
#[doc(hidden)]
pub use file_bytes::{map_or_read, MappedFile};
pub use off_thread::{DecodedImage, ImageDecodeJob};
pub(crate) use path::{
    dedup_key, normalize_directory_path, normalize_root_path, resolve_asset_path, valid_source_name,
};
pub use path::{split_source, AssetPath, AssetPathCase, InvalidAssetPath, APP_SOURCE, USER_SOURCE};
pub use registry::{
    BoxedLoader, DecoderRegistry, DuplicateLoaderRegistration, Loader, MissingLoader,
};
pub use source::{
    check_range_start, complete_query, serve_request, AssetEntry, AssetEntryKind, AssetListing,
    AssetNotFound, AssetProbe, AssetRangePastEnd, AssetSource, AssetSourceUnavailable, BinaryRange,
    LoadOperation, RequestSource, ServedSources,
};

pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Image,
    Sound,
    Font,
    Binary,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderRoute {
    BuiltIn,
    BuiltInWasmStreamedMp3,
    Custom,
    Binary,
}

#[derive(Debug, thiserror::Error)]
#[error("load failed for {path:?} as {asset_type_name} via {route:?}{loader_suffix}: {source}")]
pub struct AssetLoadFailed {
    pub id: u64,
    pub path: String,
    pub kind: AssetKind,
    pub asset_type_name: &'static str,
    pub route: LoaderRoute,
    pub loader_name: Option<&'static str>,
    #[source]
    pub source: anyhow::Error,
    loader_suffix: String,
}

impl AssetLoadFailed {
    pub fn for_request(request: &LoadRequest, source: anyhow::Error) -> Self {
        let loader_name = request.loader.as_ref().map(BoxedLoader::loader_name);
        let loader_suffix = loader_name
            .map(|name| format!(" ({name})"))
            .unwrap_or_default();
        Self {
            id: request.id,
            path: request.path.clone(),
            kind: request.kind,
            asset_type_name: request.asset_type_name,
            route: request.route,
            loader_name,
            source,
            loader_suffix,
        }
    }
}

#[derive(Clone)]
pub struct LoadRequest {
    pub id: u64,
    pub path: String,
    pub kind: AssetKind,
    pub asset_type: TypeId,
    pub asset_type_name: &'static str,
    pub route: LoaderRoute,
    pub loader: Option<BoxedLoader>,
    /// What to do: read and decode, read a range, probe, or list.
    pub operation: LoadOperation,
    /// Who answers: the game's content, `user://`, or a mounted source.
    pub source: RequestSource,
    /// `path` inside its source: without the `name://` prefix, and `""`
    /// for a source's root.
    pub source_path: String,
}

impl std::fmt::Debug for LoadRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadRequest")
            .field("id", &self.id)
            .field("path", &self.path)
            .field("kind", &self.kind)
            .field("asset_type_name", &self.asset_type_name)
            .field("route", &self.route)
            .field("operation", &self.operation)
            .field("source", &self.source)
            .finish()
    }
}

pub struct CompletedLoad {
    pub id: u64,
    pub result: std::result::Result<LoadedAsset, Arc<anyhow::Error>>,
}

impl std::fmt::Debug for CompletedLoad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompletedLoad")
            .field("id", &self.id)
            .field(
                "result",
                &self.result.as_ref().map(|asset| asset.kind_name()),
            )
            .finish()
    }
}

impl CompletedLoad {
    #[cfg(test)]
    pub fn failed(request: &LoadRequest, error: impl std::fmt::Display) -> Self {
        Self::failed_error(request, anyhow::anyhow!(error.to_string()))
    }

    /// Fail `request` with `error`, wrapped in `AssetLoadFailed` unless it
    /// already is one. A source's `AssetNotFound` (ADR 0047) or
    /// `AssetRangePastEnd` (ADR 0048) for the requested path itself is kept
    /// unwrapped, renamed to the path as the game wrote it; one for another
    /// path (a loader's missing dependency) is wrapped like any failure. An
    /// `AssetSourceUnavailable` (ADR 0074) is kept for the same reason.
    pub fn failed_error(request: &LoadRequest, error: anyhow::Error) -> Self {
        let requested = |path: &str| path == request.source_path || path == request.path;
        let missing = error
            .downcast_ref::<AssetNotFound>()
            .filter(|missing| requested(&missing.path));
        let past_end = error
            .downcast_ref::<AssetRangePastEnd>()
            .filter(|past_end| requested(&past_end.path));
        let error = if let Some(missing) = missing {
            missing.for_path(&request.path).into()
        } else if let Some(past_end) = past_end {
            AssetRangePastEnd {
                path: request.path.clone(),
                ..past_end.clone()
            }
            .into()
        } else if error.downcast_ref::<AssetLoadFailed>().is_some()
            || error
                .downcast_ref::<AssetSourceUnavailable>()
                .is_some_and(|unavailable| requested(&unavailable.path))
        {
            error
        } else {
            AssetLoadFailed::for_request(request, error).into()
        };
        Self {
            id: request.id,
            result: Err(Arc::new(error)),
        }
    }
}

pub enum LoadedAsset {
    Image(ImageData),
    Sound(SoundData),
    Font(TtfFontData),
    Binary(BinaryAssetData),
    Custom {
        type_id: TypeId,
        value: Box<dyn Any + Send + Sync>,
    },
}

impl LoadedAsset {
    fn kind_name(&self) -> &'static str {
        match self {
            Self::Image(_) => "Image",
            Self::Sound(_) => "Sound",
            Self::Font(_) => "Font",
            Self::Binary(_) => "Binary",
            Self::Custom { .. } => "Custom",
        }
    }
}

pub type LoadRequestRx = Receiver<LoadRequest>;
pub type CompletedLoadTx = Sender<CompletedLoad>;

pub struct LoadChannels {
    pub requests: LoadRequestRx,
    pub completions: CompletedLoadTx,
}

#[doc(hidden)]
pub trait LoadDependencyRequester: Send + Sync {
    fn load_custom_dependency(
        &self,
        parent_path: &str,
        path: AssetPath,
        output_type: TypeId,
        output_name: &'static str,
    ) -> Result<GenericHandleKey>;
    fn load_image_dependency(&self, parent_path: &str, path: AssetPath) -> Result<Image>;
    fn load_audio_dependency(&self, parent_path: &str, path: AssetPath) -> Result<Sound>;
    fn load_ttf_dependency(&self, parent_path: &str, path: AssetPath) -> Result<Font>;
    fn load_binary_dependency(&self, parent_path: &str, path: AssetPath) -> Result<BinaryAsset>;
}

#[derive(Clone)]
pub struct LoadDeps {
    parent_path: String,
    requester: Option<Arc<dyn LoadDependencyRequester>>,
}

impl LoadDeps {
    #[doc(hidden)]
    pub fn new(parent_path: String, requester: Arc<dyn LoadDependencyRequester>) -> Self {
        Self {
            parent_path,
            requester: Some(requester),
        }
    }

    pub(crate) fn empty(parent_path: String) -> Self {
        Self {
            parent_path,
            requester: None,
        }
    }

    pub fn load<T: Asset>(&self, path: AssetPath) -> Result<Handle<T>> {
        let requester = self
            .requester
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("dependent loads are unavailable in this context"))?;
        Ok(Handle::from_key(requester.load_custom_dependency(
            &self.parent_path,
            path,
            TypeId::of::<T>(),
            std::any::type_name::<T>(),
        )?))
    }

    pub fn load_image(&self, path: AssetPath) -> Result<Image> {
        self.requester
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("dependent loads are unavailable in this context"))?
            .load_image_dependency(&self.parent_path, path)
    }

    pub fn load_audio(&self, path: AssetPath) -> Result<Sound> {
        self.requester
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("dependent loads are unavailable in this context"))?
            .load_audio_dependency(&self.parent_path, path)
    }

    pub fn load_ttf(&self, path: AssetPath) -> Result<Font> {
        self.requester
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("dependent loads are unavailable in this context"))?
            .load_ttf_dependency(&self.parent_path, path)
    }

    pub fn load_binary(&self, path: AssetPath) -> Result<BinaryAsset> {
        self.requester
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("dependent loads are unavailable in this context"))?
            .load_binary_dependency(&self.parent_path, path)
    }
}

impl Asset for ImageData {}
impl Asset for SoundData {}
impl Asset for TtfFontData {}
