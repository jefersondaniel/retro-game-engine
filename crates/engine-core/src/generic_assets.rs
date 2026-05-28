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
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use crate::{HandleKind, ResourceStatus, Result, StaleHandle, StreamPayload};

pub trait Asset: Send + Sync + 'static {}

pub struct Handle<T: Asset> {
    key: GenericHandleKey,
    _marker: PhantomData<fn() -> T>,
}

impl<T: Asset> Handle<T> {
    pub(crate) fn loading() -> Self {
        Self::from_key(with_store_mut(|store| {
            store.insert_loading(TypeId::of::<T>())
        }))
    }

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
    id: u64,
    generation: u32,
    type_id: TypeId,
}

pub struct AssetRead<'a, T: Asset> {
    guard: MutexGuard<'a, GenericAssetStore>,
    key: GenericHandleKey,
    _marker: PhantomData<&'a T>,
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

    pub fn status(self) -> Result<ResourceStatus> {
        status(self.0)
    }

    pub fn is_ready(self) -> bool {
        matches!(self.status(), Ok(ResourceStatus::Ready))
    }

    pub fn error(self) -> Result<Option<Arc<anyhow::Error>>> {
        error(self.0)
    }

    pub fn take(self) -> Result<StreamPayload> {
        let bytes = {
            let guard = STORE.lock().expect("generic asset store poisoned");
            let data = guard
                .ready_ref::<BinaryAssetData>(self.0.key())
                .ok_or_else(|| {
                    if guard.contains(self.0.key()) {
                        anyhow::anyhow!("binary asset #{} is not ready", self.debug_id())
                    } else {
                        StaleHandle {
                            kind: HandleKind::BinaryAsset,
                            id: self.debug_id(),
                        }
                        .into()
                    }
                })?;
            data.take()?
        };
        Ok(Box::new(Cursor::new(bytes)))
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

static STORE: LazyLock<Mutex<GenericAssetStore>> =
    LazyLock::new(|| Mutex::new(GenericAssetStore::default()));

#[derive(Default)]
pub(crate) struct GenericAssetStore {
    next_id: u64,
    entries: HashMap<u64, GenericAssetEntry>,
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
        self.entries
            .get(&key.id)
            .filter(|entry| entry.generation == key.generation && entry.type_id == key.type_id)
    }

    fn entry_mut(&mut self, key: GenericHandleKey) -> Option<&mut GenericAssetEntry> {
        self.entries
            .get_mut(&key.id)
            .filter(|entry| entry.generation == key.generation && entry.type_id == key.type_id)
    }

    fn contains(&self, key: GenericHandleKey) -> bool {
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

pub(crate) fn with_store_mut<R>(f: impl FnOnce(&mut GenericAssetStore) -> R) -> R {
    f(&mut STORE.lock().expect("generic asset store poisoned"))
}

pub(crate) fn set_ready<T: Asset>(handle: Handle<T>, value: T) {
    with_store_mut(|store| {
        if let Some(entry) = store.entry_mut(handle.key()) {
            entry.state = GenericAssetState::Ready(Box::new(value));
        }
    });
}

pub(crate) fn set_failed<T: Asset>(handle: Handle<T>, error: Arc<anyhow::Error>) {
    with_store_mut(|store| {
        if let Some(entry) = store.entry_mut(handle.key()) {
            entry.state = GenericAssetState::Failed(error);
        }
    });
}

pub(crate) fn status<T: Asset>(handle: Handle<T>) -> Result<ResourceStatus> {
    let guard = STORE.lock().expect("generic asset store poisoned");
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

pub(crate) fn error<T: Asset>(handle: Handle<T>) -> Result<Option<Arc<anyhow::Error>>> {
    let guard = STORE.lock().expect("generic asset store poisoned");
    let entry = guard.entry(handle.key()).ok_or(StaleHandle {
        kind: HandleKind::GenericAsset,
        id: handle.debug_id(),
    })?;
    Ok(match &entry.state {
        GenericAssetState::Failed(error) => Some(error.clone()),
        GenericAssetState::Loading | GenericAssetState::Ready(_) => None,
    })
}

pub(crate) fn get<'a, T: Asset>(handle: Handle<T>) -> Result<Option<AssetRead<'a, T>>> {
    let guard = STORE.lock().expect("generic asset store poisoned");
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

pub(crate) fn unload<T: Asset>(handle: Handle<T>) {
    with_store_mut(|store| {
        store.entries.remove(&handle.key().id);
    });
}

pub(crate) fn contains_key(key: GenericHandleKey) -> bool {
    STORE
        .lock()
        .expect("generic asset store poisoned")
        .contains(key)
}

pub(crate) fn failed_handle<T: Asset>(error: impl Into<anyhow::Error>) -> Handle<T> {
    let handle = Handle::<T>::loading();
    set_failed(handle, Arc::new(error.into()));
    handle
}
