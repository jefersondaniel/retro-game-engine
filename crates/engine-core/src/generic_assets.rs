//! Store-backed generic asset handles and raw binary assets.
//!
//! Custom loaders produce pure Rust `Asset` values. This module stores those
//! values behind slim typed handles so loader workers and game code never move
//! renderer, audio, or backend-native state across the loading boundary.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, Range};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::loading::check_range_start;
use crate::{BinaryRange, FileBytes, HandleKind, ResourceStatus, Result, StaleHandle};

pub trait Asset: Send + Sync + 'static {}

pub struct Handle<T: Asset> {
    key: GenericHandleKey,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Asset> Handle<T> {
    pub(crate) fn from_key(key: GenericHandleKey) -> Self {
        Self {
            key,
            _marker: PhantomData,
        }
    }

    pub(crate) fn key(self) -> GenericHandleKey {
        self.key
    }

    pub fn debug_id(self) -> u64 {
        self.key.id
    }
}

impl<T: Asset> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Asset> Copy for Handle<T> {}

impl<T: Asset> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl<T: Asset> Eq for Handle<T> {}

impl<T: Asset> std::hash::Hash for Handle<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl<T: Asset> fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handle")
            .field("debug_id", &self.debug_id())
            .field("type", &std::any::type_name::<T>())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[doc(hidden)]
pub struct GenericHandleKey {
    owner_id: u64,
    id: u64,
    generation: u32,
    type_id: TypeId,
}

pub struct AssetRead<'a, T: Asset> {
    value: Arc<T>,
    _marker: PhantomData<&'a T>,
}

/// Readiness state for a custom asset handle.
///
/// `Ready` carries a shared reference-counted read handle. It does not hold the
/// generic asset-store lock, so nested `Assets` queries are safe while it lives.
pub enum AssetReadiness<'a, T: Asset> {
    /// The load has not completed or has not been installed into the generic
    /// asset store yet.
    Loading,
    /// The custom asset is ready to read.
    ///
    /// The contained read handle keeps the asset value alive without holding the
    /// generic asset-store lock.
    Ready(AssetRead<'a, T>),
    /// The load failed.
    ///
    /// The shared error preserves the original loader failure identity, so
    /// repeated polls can clone the `Arc` cheaply and downcast the same
    /// `anyhow::Error` value.
    Failed(Arc<anyhow::Error>),
}

impl<T: Asset> fmt::Debug for AssetReadiness<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loading => f.write_str("AssetReadiness::Loading"),
            Self::Ready(_) => f.write_str("AssetReadiness::Ready(..)"),
            Self::Failed(error) => f
                .debug_tuple("AssetReadiness::Failed")
                .field(error)
                .finish(),
        }
    }
}

impl<T: Asset> Deref for AssetRead<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

/// A whole file a host keeps outside the game's memory until the game asks
/// for it (ADR 0048). The browser holds a response this way, because wasm
/// memory never shrinks.
#[doc(hidden)]
pub trait HeldFile: Send + Sync + 'static {
    /// Copy the file into the game's memory.
    fn copy_out(&self) -> Result<Vec<u8>>;
}

/// What a binary load holds until it is taken.
///
/// Which `take_*` hands it over, for each way it was loaded (ADR 0098):
///
/// | Loaded with | `take_binary` | `take_binary_range` | `take_binary_mapped` |
/// |---|---|---|---|
/// | `load_binary` | the bytes, moved | the whole file, moved | the bytes, moved, on the heap |
/// | `load_binary_range` | the range | what was fetched | the range, as `take_binary` |
/// | `load_binary_mapped` | `BinaryAssetMapped` | `BinaryAssetMapped` | the mapping |
///
/// A mapped load refuses the first two, on every host and whether or not
/// it could map, rather than copy a large file to the heap; the refusal
/// leaves it in place for `take_binary_mapped`.
pub struct BinaryAssetData {
    content: Mutex<Option<BinaryContent>>,
}

enum BinaryContent {
    /// A whole or ranged read, into the heap.
    Read(ReadContent),
    /// A mapped read (`load_binary_mapped`), mapped where the host could.
    Mapped(FileBytes),
}

struct ReadContent {
    read: BinaryRange,
    /// The part of `read.bytes` that `take_binary` returns.
    exact: Range<usize>,
    /// The whole file, when `read` holds only the requested part of it.
    held: Option<Box<dyn HeldFile>>,
}

impl fmt::Debug for BinaryAssetData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BinaryAssetData").finish_non_exhaustive()
    }
}

impl BinaryAssetData {
    pub fn new(bytes: Vec<u8>) -> Self {
        let exact = 0..bytes.len();
        Self::with_content(BinaryContent::Read(ReadContent {
            read: BinaryRange::whole_file(bytes),
            exact,
            held: None,
        }))
    }

    /// The answer to a mapped read (`load_binary_mapped`). Hosts and
    /// `serve_request` call this; a game's source only returns `FileBytes`.
    #[doc(hidden)]
    pub fn mapped(bytes: FileBytes) -> Self {
        Self::with_content(BinaryContent::Mapped(bytes))
    }

    /// The answer to a ranged read of `path`. Fails when `read` does not
    /// cover `requested`, so a source or server that answered with the wrong
    /// bytes, or too few, fails the load instead of misleading the game.
    /// Afterwards `read.get(requested)` always answers. Hosts and
    /// `serve_request` call this; a game's source only returns a `BinaryRange`.
    #[doc(hidden)]
    pub fn from_range(path: &str, requested: Range<u64>, mut read: BinaryRange) -> Result<Self> {
        if let Some(length) = read.file_length {
            check_range_start(path, &requested, length)?;
        }
        let held_end = read.start + read.bytes.len() as u64;
        // Of unknown size, a short read that starts where it was asked to
        // reached the end of the file.
        if read.file_length.is_none()
            && held_end < requested.end
            && (read.start..=held_end).contains(&requested.start)
        {
            read.file_length = Some(held_end);
        }
        let Some(part_len) = read.get(requested.clone()).map(<[u8]>::len) else {
            anyhow::bail!(
                "reading {requested:?} of {path:?} answered {}..{held_end}",
                read.start
            );
        };
        let from = (requested.start - read.start) as usize;
        let exact = from..from + part_len;
        Ok(Self::with_content(BinaryContent::Read(ReadContent {
            read,
            exact,
            held: None,
        })))
    }

    /// Keep `held`, the whole file, for `Assets::take_binary_range`. Taking
    /// the asset either way, or unloading it, releases it.
    #[doc(hidden)]
    pub fn holding_file(self, held: Box<dyn HeldFile>) -> Self {
        if let Some(BinaryContent::Read(content)) = self.content.lock().expect(POISONED).as_mut() {
            content.held = Some(held);
        }
        self
    }

    fn with_content(content: BinaryContent) -> Self {
        Self {
            content: Mutex::new(Some(content)),
        }
    }

    fn take_content(&self) -> Result<BinaryContent> {
        self.content
            .lock()
            .expect(POISONED)
            .take()
            .ok_or_else(|| BinaryAssetTaken.into())
    }

    /// The content of a whole or ranged read; a mapped read stays.
    fn take_read(&self) -> Result<ReadContent> {
        let mut content = self.content.lock().expect(POISONED);
        match content.take() {
            Some(BinaryContent::Read(read)) => Ok(read),
            Some(mapped @ BinaryContent::Mapped(_)) => {
                *content = Some(mapped);
                Err(BinaryAssetMapped.into())
            }
            None => Err(BinaryAssetTaken.into()),
        }
    }

    fn take(&self) -> Result<Vec<u8>> {
        Ok(self.take_read()?.into_exact())
    }

    fn take_range(&self) -> Result<BinaryRange> {
        let ReadContent { read, held, .. } = self.take_read()?;
        match held {
            Some(held) => Ok(BinaryRange::whole_file(held.copy_out()?)),
            None => Ok(read),
        }
    }

    fn take_mapped(&self) -> Result<FileBytes> {
        Ok(match self.take_content()? {
            BinaryContent::Mapped(bytes) => bytes,
            BinaryContent::Read(read) => FileBytes::from(read.into_exact()),
        })
    }
}

impl ReadContent {
    /// Exactly the bytes asked for, moved when nothing else was fetched: a
    /// whole file, or a range the source could read by itself.
    fn into_exact(self) -> Vec<u8> {
        let ReadContent {
            read: BinaryRange { bytes, .. },
            exact,
            ..
        } = self;
        if exact == (0..bytes.len()) {
            bytes
        } else {
            bytes[exact].to_vec()
        }
    }
}

const POISONED: &str = "binary asset mutex poisoned";

impl Asset for BinaryAssetData {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BinaryAsset(Handle<BinaryAssetData>);

impl BinaryAsset {
    pub(crate) fn from_handle(handle: Handle<BinaryAssetData>) -> Self {
        Self(handle)
    }

    pub fn debug_id(self) -> u64 {
        self.0.debug_id()
    }

    pub(crate) fn handle(self) -> Handle<BinaryAssetData> {
        self.0
    }
}

impl fmt::Debug for BinaryAsset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BinaryAsset")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error)]
#[error("binary asset bytes were already taken")]
pub struct BinaryAssetTaken;

/// `take_binary` or `take_binary_range` of an asset loaded with
/// `load_binary_mapped` (ADR 0098). Take it with `take_binary_mapped`, which
/// hands over the mapping instead of copying the file to the heap; the asset
/// is left as it was. Every host refuses, whether or not it could map.
#[derive(Debug, thiserror::Error)]
#[error("binary asset was loaded with load_binary_mapped: take it with take_binary_mapped")]
pub struct BinaryAssetMapped;

pub(crate) struct GenericAssetStore {
    owner_id: u64,
    next_id: u64,
    entries: HashMap<u64, GenericAssetEntry>,
}

static NEXT_STORE_ID: AtomicU64 = AtomicU64::new(1);

impl Default for GenericAssetStore {
    fn default() -> Self {
        Self {
            owner_id: NEXT_STORE_ID.fetch_add(1, Ordering::Relaxed),
            next_id: 0,
            entries: HashMap::new(),
        }
    }
}

struct GenericAssetEntry {
    generation: u32,
    type_id: TypeId,
    state: GenericAssetState,
}

enum GenericAssetState {
    Loading,
    Ready(Arc<dyn Any + Send + Sync>),
    Failed(Arc<anyhow::Error>),
}

impl GenericAssetStore {
    pub(crate) fn insert_loading(&mut self, type_id: TypeId) -> GenericHandleKey {
        self.next_id += 1;
        let id = self.next_id;
        let key = GenericHandleKey {
            owner_id: self.owner_id,
            id,
            generation: 1,
            type_id,
        };
        self.entries.insert(
            id,
            GenericAssetEntry {
                generation: key.generation,
                type_id,
                state: GenericAssetState::Loading,
            },
        );
        key
    }

    fn entry(&self, key: GenericHandleKey) -> Option<&GenericAssetEntry> {
        self.entries.get(&key.id).filter(|entry| {
            key.owner_id == self.owner_id
                && entry.generation == key.generation
                && entry.type_id == key.type_id
        })
    }

    fn entry_mut(&mut self, key: GenericHandleKey) -> Option<&mut GenericAssetEntry> {
        self.entries.get_mut(&key.id).filter(|entry| {
            key.owner_id == self.owner_id
                && entry.generation == key.generation
                && entry.type_id == key.type_id
        })
    }

    pub(crate) fn contains(&self, key: GenericHandleKey) -> bool {
        self.entry(key).is_some()
    }

    fn ready_arc<T: Asset>(&self, key: GenericHandleKey) -> Option<Arc<T>> {
        let entry = self.entry(key)?;
        let GenericAssetState::Ready(value) = &entry.state else {
            return None;
        };
        value.clone().downcast::<T>().ok()
    }

    pub(crate) fn set_ready_erased(
        &mut self,
        key: GenericHandleKey,
        value: Box<dyn Any + Send + Sync>,
    ) {
        if let Some(entry) = self.entry_mut(key) {
            let value: Arc<dyn Any + Send + Sync> = value.into();
            entry.state = GenericAssetState::Ready(value);
        }
    }

    pub(crate) fn set_failed_key(&mut self, key: GenericHandleKey, error: Arc<anyhow::Error>) {
        if let Some(entry) = self.entry_mut(key) {
            entry.state = GenericAssetState::Failed(error);
        }
    }
}

pub(crate) fn set_ready<T: Asset>(store: &Mutex<GenericAssetStore>, handle: Handle<T>, value: T) {
    with_store_mut(store, |store| {
        if let Some(entry) = store.entry_mut(handle.key()) {
            entry.state = GenericAssetState::Ready(Arc::new(value));
        }
    });
}

pub(crate) fn set_failed<T: Asset>(
    store: &Mutex<GenericAssetStore>,
    handle: Handle<T>,
    error: Arc<anyhow::Error>,
) {
    with_store_mut(store, |store| {
        if let Some(entry) = store.entry_mut(handle.key()) {
            entry.state = GenericAssetState::Failed(error);
        }
    });
}

pub(crate) fn status<T: Asset>(
    store: &Mutex<GenericAssetStore>,
    handle: Handle<T>,
) -> Result<ResourceStatus> {
    let guard = store.lock().expect("generic asset store poisoned");
    let entry = guard.entry(handle.key()).ok_or(StaleHandle {
        kind: HandleKind::GenericAsset,
        id: handle.debug_id(),
    })?;
    Ok(match entry.state {
        GenericAssetState::Loading => ResourceStatus::Loading,
        GenericAssetState::Ready(_) => ResourceStatus::Ready,
        GenericAssetState::Failed(_) => ResourceStatus::Failed,
    })
}

pub(crate) fn error<T: Asset>(
    store: &Mutex<GenericAssetStore>,
    handle: Handle<T>,
) -> Result<Option<Arc<anyhow::Error>>> {
    let guard = store.lock().expect("generic asset store poisoned");
    let entry = guard.entry(handle.key()).ok_or(StaleHandle {
        kind: HandleKind::GenericAsset,
        id: handle.debug_id(),
    })?;
    Ok(match &entry.state {
        GenericAssetState::Failed(error) => Some(error.clone()),
        GenericAssetState::Loading | GenericAssetState::Ready(_) => None,
    })
}

pub(crate) fn readiness<'a, T: Asset>(
    store: &'a Mutex<GenericAssetStore>,
    handle: Handle<T>,
) -> Result<AssetReadiness<'a, T>> {
    enum State<T: Asset> {
        Loading,
        Ready(Arc<T>),
        Failed(Arc<anyhow::Error>),
    }

    let state = {
        let guard = store.lock().expect("generic asset store poisoned");
        let key = handle.key();
        let entry = guard.entry(key).ok_or(StaleHandle {
            kind: HandleKind::GenericAsset,
            id: handle.debug_id(),
        })?;
        match &entry.state {
            GenericAssetState::Loading => State::Loading,
            GenericAssetState::Ready(_) => State::Ready(
                guard
                    .ready_arc::<T>(key)
                    .expect("generic asset ready type should match handle type"),
            ),
            GenericAssetState::Failed(error) => State::Failed(error.clone()),
        }
    };

    Ok(match state {
        State::Loading => AssetReadiness::Loading,
        State::Ready(value) => AssetReadiness::Ready(AssetRead {
            value,
            _marker: PhantomData,
        }),
        State::Failed(error) => AssetReadiness::Failed(error),
    })
}

pub(crate) fn get<'a, T: Asset>(
    store: &'a Mutex<GenericAssetStore>,
    handle: Handle<T>,
) -> Result<Option<AssetRead<'a, T>>> {
    let guard = store.lock().expect("generic asset store poisoned");
    if guard.entry(handle.key()).is_none() {
        return Err(StaleHandle {
            kind: HandleKind::GenericAsset,
            id: handle.debug_id(),
        }
        .into());
    }
    let Some(value) = guard.ready_arc::<T>(handle.key()) else {
        return Ok(None);
    };
    Ok(Some(AssetRead {
        value,
        _marker: PhantomData,
    }))
}

pub(crate) fn unload<T: Asset>(store: &Mutex<GenericAssetStore>, handle: Handle<T>) {
    with_store_mut(store, |store| {
        if store.entry(handle.key()).is_some() {
            store.entries.remove(&handle.key().id);
        }
    });
}

pub(crate) fn contains_key(store: &Mutex<GenericAssetStore>, key: GenericHandleKey) -> bool {
    store
        .lock()
        .expect("generic asset store poisoned")
        .contains(key)
}

pub(crate) fn failed_handle<T: Asset>(
    store: &Mutex<GenericAssetStore>,
    error: impl Into<anyhow::Error>,
) -> Handle<T> {
    let handle = Handle::<T>::from_key(with_store_mut(store, |store| {
        store.insert_loading(TypeId::of::<T>())
    }));
    set_failed(store, handle, Arc::new(error.into()));
    handle
}

pub(crate) fn with_store_mut<R>(
    store: &Mutex<GenericAssetStore>,
    f: impl FnOnce(&mut GenericAssetStore) -> R,
) -> R {
    f(&mut store.lock().expect("generic asset store poisoned"))
}

pub(crate) fn take_binary(
    store: &Mutex<GenericAssetStore>,
    binary: BinaryAsset,
) -> Result<Vec<u8>> {
    binary_data(store, binary)?.take()
}

pub(crate) fn take_binary_range(
    store: &Mutex<GenericAssetStore>,
    binary: BinaryAsset,
) -> Result<BinaryRange> {
    binary_data(store, binary)?.take_range()
}

pub(crate) fn take_binary_mapped(
    store: &Mutex<GenericAssetStore>,
    binary: BinaryAsset,
) -> Result<FileBytes> {
    binary_data(store, binary)?.take_mapped()
}

fn binary_data(
    store: &Mutex<GenericAssetStore>,
    binary: BinaryAsset,
) -> Result<Arc<BinaryAssetData>> {
    let guard = store.lock().expect("generic asset store poisoned");
    guard
        .ready_arc::<BinaryAssetData>(binary.handle().key())
        .ok_or_else(|| {
            if guard.contains(binary.handle().key()) {
                anyhow::anyhow!("binary asset #{} is not ready", binary.debug_id())
            } else {
                StaleHandle {
                    kind: HandleKind::BinaryAsset,
                    id: binary.debug_id(),
                }
                .into()
            }
        })
}
