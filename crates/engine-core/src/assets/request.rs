//! Request coordination for the game-facing `Assets` facade.
//!
//! This module owns request-id allocation, path/type deduplication maps,
//! worker-to-owner dependency reservations, and the `LoadDependencyRequester`
//! implementation. It deliberately does not expose game-facing APIs; callers go
//! through `Assets`, while host runners consume `LoadChannels`.

mod generic_request;

use std::any::TypeId;
use std::collections::HashMap;
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::Mutex;
use std::thread::ThreadId;

use super::missing_reports::{FailureReport, MissingFile, MissingReports};
use crate::generic_assets::{self, GenericAssetStore, GenericHandleKey};
use crate::loading::{dedup_key, resolve_asset_path, LoadDependencyRequester};
use crate::loading::{split_source, APP_SOURCE, USER_SOURCE};
use crate::resources::{with_registered_store_mut, ResourceOwner, ResourceOwnerId, ResourceStores};
use crate::{
    Asset, AssetKind, AssetPath, AssetPathCase, AssetSource, BinaryAsset, BinaryAssetData,
    BinaryRange, BoxedLoader, DecoderRegistry, FileBytes, Font, Handle, Image, LoadOperation,
    LoadRequest, RequestSource, Result, Sound,
};
use std::sync::Arc;

pub(super) struct AssetLoadShared {
    request_tx: Sender<LoadRequest>,
    reservation_tx: SyncSender<BuiltInDependencyReservation>,
    owner_id: ResourceOwnerId,
    owner_thread_id: ThreadId,
    closed: AtomicBool,
    #[cfg(test)]
    reservation_send_count: AtomicUsize,
    /// Every failure logged as a warning, for tests to count.
    #[cfg(test)]
    warnings: Mutex<Vec<String>>,
    registry: DecoderRegistry,
    state: Mutex<AssetLoadState>,
    generic_store: Mutex<GenericAssetStore>,
}

pub(super) struct BuiltInDependencyReservation {
    pub(super) parent_path: String,
    pub(super) path: AssetPath,
    pub(super) kind: BuiltInDependencyKind,
    pub(super) response_tx: SyncSender<Result<BuiltInDependencyHandle>>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum BuiltInDependencyKind {
    Image,
    Sound,
    Font,
    Binary,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum BuiltInDependencyHandle {
    Image(Image),
    Sound(Sound),
    Font(Font),
    Binary(BinaryAsset),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum PendingImageReadiness {
    Install(Image),
    Failed(Image),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum PendingRendererHandle {
    Image(Image),
    Font(Font),
}

#[derive(Debug, Default)]
struct AssetLoadState {
    images_by_path: HashMap<String, Image>,
    images_by_request: HashMap<u64, Image>,
    pending_image_readiness: Vec<PendingImageReadiness>,
    sounds_by_path: HashMap<String, Sound>,
    sounds_by_request: HashMap<u64, Sound>,
    pending_sound_installs: Vec<Sound>,
    pending_sound_failures: Vec<Sound>,
    fonts_by_path: HashMap<String, Font>,
    fonts_by_request: HashMap<u64, Font>,
    pending_font_installs: Vec<Font>,
    generic_by_path: HashMap<(String, TypeId), GenericHandleKey>,
    generic_by_request: HashMap<u64, GenericRequest>,
    next_request_id: u64,
    path_case: AssetPathCase,
    mounts: HashMap<String, Arc<dyn AssetSource>>,
    missing_reports: MissingReports,
}

impl std::fmt::Debug for dyn AssetSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AssetSource")
    }
}

impl AssetLoadState {
    fn new() -> Self {
        Self {
            next_request_id: 1,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct GenericRequest {
    pub(super) key: GenericHandleKey,
    pub(super) type_id: TypeId,
}

impl AssetLoadShared {
    pub(super) fn new(
        request_tx: Sender<LoadRequest>,
        reservation_tx: SyncSender<BuiltInDependencyReservation>,
        owner_id: ResourceOwnerId,
    ) -> Self {
        Self {
            request_tx,
            reservation_tx,
            owner_id,
            owner_thread_id: std::thread::current().id(),
            closed: AtomicBool::new(false),
            #[cfg(test)]
            reservation_send_count: AtomicUsize::new(0),
            #[cfg(test)]
            warnings: Mutex::new(Vec::new()),
            registry: DecoderRegistry::default(),
            state: Mutex::new(AssetLoadState::new()),
            generic_store: Mutex::new(GenericAssetStore::default()),
        }
    }

    pub(super) fn register_boxed(&self, loader: BoxedLoader) -> Result<()> {
        self.registry.register_boxed(loader)
    }

    fn next_id(state: &mut AssetLoadState) -> u64 {
        let id = state.next_request_id;
        state.next_request_id += 1;
        id
    }

    pub(super) fn path_case(&self) -> AssetPathCase {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .path_case
    }

    pub(super) fn set_path_case(&self, case: AssetPathCase) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .path_case = case;
    }

    /// Mount `source` as `name://`, replacing an earlier mount.
    pub(super) fn mount(&self, name: &str, source: Arc<dyn AssetSource>) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .mounts
            .insert(name.to_string(), source);
    }

    pub(super) fn unmount(&self, name: &str) -> bool {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .mounts
            .remove(name)
            .is_some()
    }

    /// Build the request for normalized `path`, choosing its source. An
    /// unmounted source is an error, which fails the handle.
    #[allow(clippy::too_many_arguments)]
    fn new_request(
        state: &AssetLoadState,
        id: u64,
        path: &str,
        kind: AssetKind,
        asset_type: TypeId,
        asset_type_name: &'static str,
        operation: LoadOperation,
        loader: Option<BoxedLoader>,
    ) -> Result<LoadRequest> {
        let (source_name, source_path) = split_source(path);
        let source =
            match source_name {
                None => RequestSource::Content,
                Some(USER_SOURCE) => RequestSource::User,
                Some(APP_SOURCE) => RequestSource::App,
                Some(name) => {
                    RequestSource::Game(state.mounts.get(name).cloned().ok_or_else(|| {
                        anyhow::anyhow!("no asset source is mounted as {name}://")
                    })?)
                }
            };
        let route = loader
            .as_ref()
            .map_or(crate::LoaderRoute::Binary, |loader| loader.route(kind));
        Ok(LoadRequest {
            id,
            path: path.to_string(),
            kind,
            asset_type,
            asset_type_name,
            route,
            loader,
            operation,
            source,
            source_path: source_path.to_string(),
        })
    }

    /// Load a root image file, packed into `atlas` when one is given. Each
    /// atlas gets its own image for a path, and loads of the same path into
    /// the same place share one image.
    pub(super) fn load_image_root(
        &self,
        owner: &ResourceOwner,
        path: &str,
        atlas: Option<crate::Atlas>,
    ) -> Image {
        owner.with_store_mut(|stores| self.load_image_root_in(stores, path, atlas))
    }

    fn load_image_root_in(
        &self,
        stores: &mut ResourceStores,
        path: &str,
        atlas: Option<crate::Atlas>,
    ) -> Image {
        let mut state = self.state.lock().expect("asset load state poisoned");
        let mut key = dedup_key(path, state.path_case);
        if let Some(atlas) = atlas {
            // A NUL never appears in an asset path, so atlas keys can't
            // collide with plain ones.
            key.push('\0');
            key.push_str(&atlas.debug_id().to_string());
        }
        if let Some(image) = state.images_by_path.get(&key) {
            if stores.image(*image).is_some() {
                return *image;
            }
            state.images_by_path.remove(&key);
        }
        let image = stores.insert_loading_image();
        if let Some(atlas) = atlas {
            if stores.atlas(atlas).is_none() {
                *stores.image_mut(image).expect("new loading handle") =
                    crate::resources::ImageState::Failed(format!(
                        "cannot load {path:?} into a destroyed atlas"
                    ));
                return image;
            }
            stores.set_image_atlas(image, atlas);
        }
        let id = Self::next_id(&mut state);
        state.images_by_path.insert(key, image);
        let loaded = self
            .registry
            .loader_for::<crate::ImageData>(path)
            .and_then(|loader| {
                Self::new_request(
                    &state,
                    id,
                    path,
                    AssetKind::Image,
                    TypeId::of::<crate::ImageData>(),
                    std::any::type_name::<crate::ImageData>(),
                    LoadOperation::Read,
                    Some(loader),
                )
            });
        let request = match loaded {
            Ok(request) => request,
            Err(error) => {
                *stores.image_mut(image).expect("new loading handle") =
                    crate::resources::ImageState::Failed(error.to_string());
                state
                    .pending_image_readiness
                    .push(PendingImageReadiness::Failed(image));
                return image;
            }
        };
        state.images_by_request.insert(id, image);
        drop(state);
        if let Err(error) = self.request_tx.send(request) {
            if let Some(state) = stores.image_mut(image) {
                *state = crate::resources::ImageState::Failed(format!(
                    "failed to enqueue image load: {error}"
                ));
            }
        }
        image
    }

    pub(super) fn load_audio_root(&self, owner: &ResourceOwner, path: &str) -> Sound {
        owner.with_store_mut(|stores| self.load_audio_root_in(stores, path))
    }

    fn load_audio_root_in(&self, stores: &mut ResourceStores, path: &str) -> Sound {
        let mut state = self.state.lock().expect("asset load state poisoned");
        let key = dedup_key(path, state.path_case);
        if let Some(sound) = state.sounds_by_path.get(&key) {
            if stores.sound(*sound).is_some() {
                return *sound;
            }
            state.sounds_by_path.remove(&key);
        }
        let id = Self::next_id(&mut state);
        let sound = stores.insert_loading_sound();
        state.sounds_by_path.insert(key, sound);
        let loaded = self
            .registry
            .loader_for::<crate::SoundData>(path)
            .and_then(|loader| {
                Self::new_request(
                    &state,
                    id,
                    path,
                    AssetKind::Sound,
                    TypeId::of::<crate::SoundData>(),
                    std::any::type_name::<crate::SoundData>(),
                    LoadOperation::Read,
                    Some(loader),
                )
            });
        let request = match loaded {
            Ok(request) => request,
            Err(error) => {
                *stores.sound_mut(sound).expect("new loading handle") =
                    crate::resources::SoundState::Failed(error.to_string());
                state.pending_sound_failures.push(sound);
                return sound;
            }
        };
        state.sounds_by_request.insert(id, sound);
        drop(state);
        if let Err(error) = self.request_tx.send(request) {
            if let Some(state) = stores.sound_mut(sound) {
                *state = crate::resources::SoundState::Failed(format!(
                    "failed to enqueue audio load: {error}"
                ));
            }
        }
        sound
    }

    pub(super) fn load_ttf_root(&self, owner: &ResourceOwner, path: &str) -> Font {
        owner.with_store_mut(|stores| self.load_ttf_root_in(stores, path))
    }

    fn load_ttf_root_in(&self, stores: &mut ResourceStores, path: &str) -> Font {
        let mut state = self.state.lock().expect("asset load state poisoned");
        let key = dedup_key(path, state.path_case);
        if let Some(font) = state.fonts_by_path.get(&key) {
            if stores.font(*font).is_some() {
                return *font;
            }
            state.fonts_by_path.remove(&key);
        }
        let id = Self::next_id(&mut state);
        let font = stores.insert_loading_font();
        state.fonts_by_path.insert(key, font);
        let loaded = self
            .registry
            .loader_for::<crate::TtfFontData>(path)
            .and_then(|loader| {
                Self::new_request(
                    &state,
                    id,
                    path,
                    AssetKind::Font,
                    TypeId::of::<crate::TtfFontData>(),
                    std::any::type_name::<crate::TtfFontData>(),
                    LoadOperation::Read,
                    Some(loader),
                )
            });
        let request = match loaded {
            Ok(request) => request,
            Err(error) => {
                *stores.font_mut(font).expect("new loading handle") =
                    crate::resources::FontState::Failed(error.to_string());
                return font;
            }
        };
        state.fonts_by_request.insert(id, font);
        drop(state);
        if let Err(error) = self.request_tx.send(request) {
            if let Some(state) = stores.font_mut(font) {
                *state = crate::resources::FontState::Failed(format!(
                    "failed to enqueue font load: {error}"
                ));
            }
        }
        font
    }

    pub(super) fn load_custom_root<T: Asset>(&self, path: &str, missing: MissingFile) -> Handle<T> {
        Handle::from_key(self.reserve_generic(
            path,
            TypeId::of::<T>(),
            std::any::type_name::<T>(),
            LoadOperation::Read,
            missing,
        ))
    }

    pub(super) fn load_binary_root(&self, path: &str, missing: MissingFile) -> BinaryAsset {
        BinaryAsset::from_handle(self.load_custom_root::<BinaryAssetData>(path, missing))
    }

    /// The load of request `id` failed with `error`: how to log it. Only
    /// optional generic loads can be quiet.
    pub(super) fn failure_report(&self, id: u64, error: &Arc<anyhow::Error>) -> FailureReport {
        let mut state = self.state.lock().expect("asset load state poisoned");
        match state.generic_by_request.get(&id).map(|request| request.key) {
            Some(key) => state.missing_reports.failed(key, error),
            None => FailureReport::Warning,
        }
    }

    /// The generic load of `key` succeeded.
    pub(super) fn note_generic_success(&self, key: GenericHandleKey) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .missing_reports
            .succeeded(key);
    }

    /// Log a failed load as `report` says: a warning, or at debug level for
    /// a missing file the game expects.
    pub(super) fn report_failure(&self, error: &anyhow::Error, report: FailureReport) {
        match report {
            FailureReport::Warning => {
                // A missing or broken file otherwise only shows as an item
                // that never appears; say why where developers look.
                log::warn!("{error:#}");
                #[cfg(test)]
                self.warnings
                    .lock()
                    .expect("warnings poisoned")
                    .push(format!("{error:#}"));
            }
            FailureReport::Quiet => log::debug!("optional asset not found: {error:#}"),
        }
    }

    #[cfg(test)]
    pub(super) fn take_warnings(&self) -> Vec<String> {
        std::mem::take(&mut *self.warnings.lock().expect("warnings poisoned"))
    }

    pub(super) fn resolve_builtin_dependency_on_owner(
        &self,
        stores: &mut ResourceStores,
        parent_path: &str,
        path: AssetPath,
        kind: BuiltInDependencyKind,
    ) -> Result<BuiltInDependencyHandle> {
        let path = resolve_asset_path(parent_path, path)?;
        Ok(match kind {
            BuiltInDependencyKind::Image => {
                BuiltInDependencyHandle::Image(self.load_image_root_in(stores, &path, None))
            }
            BuiltInDependencyKind::Sound => {
                BuiltInDependencyHandle::Sound(self.load_audio_root_in(stores, &path))
            }
            BuiltInDependencyKind::Font => {
                BuiltInDependencyHandle::Font(self.load_ttf_root_in(stores, &path))
            }
            BuiltInDependencyKind::Binary => {
                BuiltInDependencyHandle::Binary(self.load_binary_root(&path, MissingFile::Warn))
            }
        })
    }

    fn reserve_builtin_dependency(
        &self,
        parent_path: &str,
        path: AssetPath,
        kind: BuiltInDependencyKind,
    ) -> Result<BuiltInDependencyHandle> {
        if self.closed.load(Ordering::Acquire) {
            anyhow::bail!("asset dependency reservations are closed");
        }
        if std::thread::current().id() == self.owner_thread_id {
            return with_registered_store_mut(self.owner_id, |stores| {
                self.resolve_builtin_dependency_on_owner(stores, parent_path, path, kind)
            })
            .ok_or_else(|| anyhow::anyhow!("runtime resource owner is no longer available"))?;
        }

        let (response_tx, response_rx) = mpsc::sync_channel(1);
        self.reservation_tx.send(BuiltInDependencyReservation {
            parent_path: parent_path.to_string(),
            path,
            kind,
            response_tx,
        })?;
        #[cfg(test)]
        self.reservation_send_count.fetch_add(1, Ordering::Relaxed);
        response_rx.recv()?
    }

    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }

    #[cfg(test)]
    pub(super) fn reservation_send_count(&self) -> usize {
        self.reservation_send_count.load(Ordering::Relaxed)
    }

    pub(super) fn take_image_for_request(&self, id: u64) -> Option<Image> {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .images_by_request
            .remove(&id)
    }

    pub(super) fn take_sound_for_request(&self, id: u64) -> Option<Sound> {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .sounds_by_request
            .remove(&id)
    }

    pub(super) fn take_font_for_request(&self, id: u64) -> Option<Font> {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .fonts_by_request
            .remove(&id)
    }

    pub(super) fn take_generic_for_request(&self, id: u64) -> Option<GenericRequest> {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .generic_by_request
            .remove(&id)
    }

    #[cfg(test)]
    pub(crate) fn built_in_request_counts(&self) -> (usize, usize, usize) {
        let state = self.state.lock().expect("asset load state poisoned");
        (
            state.images_by_request.len(),
            state.sounds_by_request.len(),
            state.fonts_by_request.len(),
        )
    }

    pub(super) fn push_pending_sound_install(&self, sound: Sound) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .pending_sound_installs
            .push(sound);
    }

    pub(super) fn push_pending_sound_failure(&self, sound: Sound) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .pending_sound_failures
            .push(sound);
    }

    pub(super) fn push_pending_image_install(&self, image: Image) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .pending_image_readiness
            .push(PendingImageReadiness::Install(image));
    }

    pub(super) fn push_pending_image_failure(&self, image: Image) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .pending_image_readiness
            .push(PendingImageReadiness::Failed(image));
    }

    pub(super) fn push_pending_font_install(&self, font: Font) {
        self.state
            .lock()
            .expect("asset load state poisoned")
            .pending_font_installs
            .push(font);
    }

    pub(super) fn take_pending_sound_installs(&self) -> Vec<Sound> {
        let mut state = self.state.lock().expect("asset load state poisoned");
        std::mem::take(&mut state.pending_sound_installs)
    }

    pub(super) fn pending_audio_handle(&self) -> Option<Sound> {
        let state = self.state.lock().expect("asset load state poisoned");
        state
            .pending_sound_installs
            .first()
            .or_else(|| state.pending_sound_failures.first())
            .copied()
    }

    pub(super) fn take_pending_sound_failures(&self) -> Vec<Sound> {
        let mut state = self.state.lock().expect("asset load state poisoned");
        std::mem::take(&mut state.pending_sound_failures)
    }

    pub(super) fn take_pending_image_readiness(&self) -> Vec<PendingImageReadiness> {
        let mut state = self.state.lock().expect("asset load state poisoned");
        std::mem::take(&mut state.pending_image_readiness)
    }

    pub(super) fn take_pending_font_installs(&self) -> Vec<Font> {
        let mut state = self.state.lock().expect("asset load state poisoned");
        std::mem::take(&mut state.pending_font_installs)
    }

    pub(super) fn pending_renderer_handle(&self) -> Option<PendingRendererHandle> {
        let state = self.state.lock().expect("asset load state poisoned");
        state
            .pending_image_readiness
            .first()
            .map(|readiness| match readiness {
                PendingImageReadiness::Install(image) | PendingImageReadiness::Failed(image) => {
                    PendingRendererHandle::Image(*image)
                }
            })
            .or_else(|| {
                state
                    .pending_font_installs
                    .first()
                    .copied()
                    .map(PendingRendererHandle::Font)
            })
    }

    pub(super) fn remove_generic_handle(&self, key: GenericHandleKey) {
        let mut state = self.state.lock().expect("asset load state poisoned");
        state.missing_reports.forget(key);
        state.generic_by_path.retain(|_, existing| *existing != key);
        state
            .generic_by_request
            .retain(|_, request| request.key != key);
    }
}

impl LoadDependencyRequester for AssetLoadShared {
    fn load_custom_dependency(
        &self,
        parent_path: &str,
        path: AssetPath,
        output_type: TypeId,
        output_name: &'static str,
    ) -> Result<GenericHandleKey> {
        let path = resolve_asset_path(parent_path, path)?;
        Ok(self.reserve_generic_type(&path, output_type, output_name))
    }

    fn load_image_dependency(&self, parent_path: &str, path: AssetPath) -> Result<Image> {
        match self.reserve_builtin_dependency(parent_path, path, BuiltInDependencyKind::Image)? {
            BuiltInDependencyHandle::Image(image) => Ok(image),
            _ => unreachable!("dependency reservation returned the wrong handle kind"),
        }
    }

    fn load_audio_dependency(&self, parent_path: &str, path: AssetPath) -> Result<Sound> {
        match self.reserve_builtin_dependency(parent_path, path, BuiltInDependencyKind::Sound)? {
            BuiltInDependencyHandle::Sound(sound) => Ok(sound),
            _ => unreachable!("dependency reservation returned the wrong handle kind"),
        }
    }

    fn load_ttf_dependency(&self, parent_path: &str, path: AssetPath) -> Result<Font> {
        match self.reserve_builtin_dependency(parent_path, path, BuiltInDependencyKind::Font)? {
            BuiltInDependencyHandle::Font(font) => Ok(font),
            _ => unreachable!("dependency reservation returned the wrong handle kind"),
        }
    }

    fn load_binary_dependency(&self, parent_path: &str, path: AssetPath) -> Result<BinaryAsset> {
        match self.reserve_builtin_dependency(parent_path, path, BuiltInDependencyKind::Binary)? {
            BuiltInDependencyHandle::Binary(binary) => Ok(binary),
            _ => unreachable!("dependency reservation returned the wrong handle kind"),
        }
    }
}

impl AssetLoadShared {
    pub(super) fn failed_handle<T: Asset>(&self, error: impl Into<anyhow::Error>) -> Handle<T> {
        generic_assets::failed_handle(&self.generic_store, error)
    }

    pub(super) fn set_generic_ready<T: Asset>(&self, handle: Handle<T>, value: T) {
        generic_assets::set_ready(&self.generic_store, handle, value);
    }

    pub(super) fn set_generic_ready_erased(
        &self,
        key: GenericHandleKey,
        value: Box<dyn std::any::Any + Send + Sync>,
    ) {
        generic_assets::with_store_mut(&self.generic_store, |store| {
            store.set_ready_erased(key, value);
        });
    }

    pub(super) fn set_generic_failed_key(
        &self,
        key: GenericHandleKey,
        error: std::sync::Arc<anyhow::Error>,
    ) {
        generic_assets::with_store_mut(&self.generic_store, |store| {
            store.set_failed_key(key, error);
        });
    }

    pub(super) fn status<T: Asset>(&self, handle: Handle<T>) -> Result<crate::ResourceStatus> {
        generic_assets::status(&self.generic_store, handle)
    }

    pub(super) fn get<T: Asset>(
        &self,
        handle: Handle<T>,
    ) -> Result<Option<crate::AssetRead<'_, T>>> {
        generic_assets::get(&self.generic_store, handle)
    }

    pub(super) fn error<T: Asset>(
        &self,
        handle: Handle<T>,
    ) -> Result<Option<std::sync::Arc<anyhow::Error>>> {
        generic_assets::error(&self.generic_store, handle)
    }

    pub(super) fn readiness<T: Asset>(
        &self,
        handle: Handle<T>,
    ) -> Result<crate::AssetReadiness<'_, T>> {
        generic_assets::readiness(&self.generic_store, handle)
    }

    pub(super) fn unload<T: Asset>(&self, handle: Handle<T>) {
        generic_assets::unload(&self.generic_store, handle);
    }

    pub(super) fn take_binary(&self, binary: BinaryAsset) -> Result<Vec<u8>> {
        generic_assets::take_binary(&self.generic_store, binary)
    }

    pub(super) fn take_binary_range(&self, binary: BinaryAsset) -> Result<BinaryRange> {
        generic_assets::take_binary_range(&self.generic_store, binary)
    }

    pub(super) fn take_binary_mapped(&self, binary: BinaryAsset) -> Result<FileBytes> {
        generic_assets::take_binary_mapped(&self.generic_store, binary)
    }

    fn insert_generic_loading(&self, type_id: TypeId) -> GenericHandleKey {
        generic_assets::with_store_mut(&self.generic_store, |store| store.insert_loading(type_id))
    }

    fn contains_generic_key(&self, key: GenericHandleKey) -> bool {
        generic_assets::contains_key(&self.generic_store, key)
    }
}
