//! Store-backed generic asset handles and raw binary assets.
//!
//! Custom loaders produce pure Rust `Asset` values. This module stores those
//! values behind slim typed handles so loader workers and game code never move
//! renderer, audio, or backend-native state across the loading boundary.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::io::Cursor;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::{HandleKind, ResourceStatus, Result, StaleHandle, StreamPayload};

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
    guard: MutexGuard<'a, GenericAssetStore>,
    key: GenericHandleKey,
    _marker: PhantomData<&'a T>,
}

/// Readiness state for a custom asset handle.
///
/// `Ready` carries an [`AssetRead`] guard into the generic asset store. Keep the
/// guard in a short lexical scope, copy out the owned data you need, and drop it
/// before calling `Assets` again or mutating `Renderer`/`Audio`.
pub enum AssetReadiness<'a, T: Asset> {
    /// The load has not completed or has not been installed into the generic
    /// asset store yet.
    Loading,
    /// The custom asset is ready to read.
    ///
    /// The contained guard holds the generic asset-store mutex. Keep it in a
    /// short lexical scope, copy out owned data, and drop it before nested
    /// `Assets` calls or `Renderer`/`Audio` mutation.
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
        self.guard
            .ready_ref::<T>(self.key)
            .expect("AssetRead keys are validated before construction")
    }
}

#[derive(Debug)]
pub struct BinaryAssetData {
    bytes: Mutex<Option<Vec<u8>>>,
}

impl BinaryAssetData {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes: Mutex::new(Some(bytes)),
        }
    }

    fn take(&self) -> Result<Vec<u8>> {
        self.bytes
            .lock()
            .expect("binary asset mutex poisoned")
            .take()
            .ok_or_else(|| BinaryAssetTaken.into())
    }
}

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
    Ready(Box<dyn Any + Send + Sync>),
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

    fn ready_ref<T: Asset>(&self, key: GenericHandleKey) -> Option<&T> {
        let entry = self.entry(key)?;
        let GenericAssetState::Ready(value) = &entry.state else {
            return None;
        };
        value.downcast_ref::<T>()
    }

    pub(crate) fn set_ready_erased(
        &mut self,
        key: GenericHandleKey,
        value: Box<dyn Any + Send + Sync>,
    ) {
        if let Some(entry) = self.entry_mut(key) {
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
            entry.state = GenericAssetState::Ready(Box::new(value));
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
    enum State {
        Loading,
        Ready,
        Failed(Arc<anyhow::Error>),
    }

    let guard = store.lock().expect("generic asset store poisoned");
    let key = handle.key();
    let entry = guard.entry(key).ok_or(StaleHandle {
        kind: HandleKind::GenericAsset,
        id: handle.debug_id(),
    })?;
    let state = match &entry.state {
        GenericAssetState::Loading => State::Loading,
        GenericAssetState::Ready(_) => State::Ready,
        GenericAssetState::Failed(error) => State::Failed(error.clone()),
    };

    Ok(match state {
        State::Loading => AssetReadiness::Loading,
        State::Ready => AssetReadiness::Ready(AssetRead {
            guard,
            key,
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
    if guard.ready_ref::<T>(handle.key()).is_none() {
        return Ok(None);
    }
    Ok(Some(AssetRead {
        guard,
        key: handle.key(),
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
) -> Result<StreamPayload> {
    let bytes = {
        let guard = store.lock().expect("generic asset store poisoned");
        let data = guard
            .ready_ref::<BinaryAssetData>(binary.handle().key())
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
            })?;
        data.take()?
    };
    Ok(Box::new(Cursor::new(bytes)))
}
