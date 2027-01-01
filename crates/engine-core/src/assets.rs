//! Asset request tracking and completion settling.
//!
//! `Assets` is the game-facing loading facade. It reserves store-backed handles,
//! deduplicates typed requests, registers custom loaders, and settles completed
//! loads without exposing host filesystem or worker details to game code.

use std::any::TypeId;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use crate::loading::{normalize_root_path, LoadDependencyRequester};
use crate::resources::{foreign_facade_error, FontState, ImageState, ResourceOwner, SoundState};
use crate::{
    Asset, AssetRead, AssetReadiness, Audio, BinaryAsset, BinaryAssetData, BinaryRange,
    BoxedLoader, CompletedLoad, CompletedLoadTx, FileBytes, Font, Handle, Image, ImageData,
    LoadChannels, LoadOperation, LoadRequestRx, LoadedAsset, Loader, Renderer, ResourceStatus,
    Result, Sound, SoundData, TtfFontData,
};

mod missing_reports;
mod request;
mod sources;

use missing_reports::MissingFile;
use request::{
    AssetLoadShared, BuiltInDependencyReservation, PendingImageReadiness, PendingRendererHandle,
};

pub struct Assets {
    owner: ResourceOwner,
    shared: Arc<AssetLoadShared>,
    request_rx: Option<LoadRequestRx>,
    completion_tx: CompletedLoadTx,
    completion_rx: Receiver<CompletedLoad>,
    reservation_rx: Option<Receiver<BuiltInDependencyReservation>>,
    user_content_revision: u64,
}

pub(crate) const MAX_DEPENDENCY_RESERVATIONS_PER_PREPARE: usize = 64;

impl std::fmt::Debug for Assets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assets").finish_non_exhaustive()
    }
}

impl Assets {
    pub(crate) fn from_owner(owner: ResourceOwner) -> Result<Self> {
        let (request_tx, request_rx) = mpsc::channel();
        let (completion_tx, completion_rx) = mpsc::channel();
        let (reservation_tx, reservation_rx) =
            mpsc::sync_channel(MAX_DEPENDENCY_RESERVATIONS_PER_PREPARE);
        Ok(Self {
            shared: Arc::new(AssetLoadShared::new(request_tx, reservation_tx, owner.id())),
            owner,
            request_rx: Some(request_rx),
            completion_tx,
            completion_rx,
            reservation_rx: Some(reservation_rx),
            user_content_revision: 0,
        })
    }

    pub fn register_loader<L: Loader>(&mut self, loader: L) -> Result<()> {
        self.register_boxed(BoxedLoader::new(loader))
    }

    pub fn register_boxed(&mut self, loader: BoxedLoader) -> Result<()> {
        self.shared.register_boxed(loader)
    }

    pub fn load_channels(&mut self) -> Option<LoadChannels> {
        self.request_rx.take().map(|requests| LoadChannels {
            requests,
            completions: self.completion_tx.clone(),
        })
    }

    pub fn dependency_requester(&self) -> Arc<dyn LoadDependencyRequester> {
        self.shared.clone()
    }

    pub fn load<T: Asset>(&mut self, path: &str) -> Handle<T> {
        self.load_custom(path, MissingFile::Warn)
    }

    /// Load `path` as one place a search looks in, when the game reports
    /// what the search found itself (ADR 0061). It loads and shares its
    /// handle like [`load`](Self::load), and a missing file still fails it
    /// with `AssetNotFound`, but that miss is logged at debug level instead
    /// of as a warning. Any other failure is still a warning, and so is a
    /// miss that a later `load` of the same path reuses.
    pub fn load_optional<T: Asset>(&mut self, path: &str) -> Handle<T> {
        self.load_custom(path, MissingFile::Expected)
    }

    fn load_custom<T: Asset>(&mut self, path: &str, missing: MissingFile) -> Handle<T> {
        match normalize_root_path(path).inspect_err(warn_invalid_path) {
            Ok(path) => self.shared.load_custom_root::<T>(&path, missing),
            Err(error) => self.shared.failed_handle::<T>(error),
        }
    }

    pub fn load_binary(&mut self, path: &str) -> BinaryAsset {
        self.load_binary_reporting(path, MissingFile::Warn)
    }

    /// [`load_binary`](Self::load_binary) for one place a search looks in:
    /// a missing file is not a warning. See
    /// [`load_optional`](Self::load_optional).
    pub fn load_optional_binary(&mut self, path: &str) -> BinaryAsset {
        self.load_binary_reporting(path, MissingFile::Expected)
    }

    fn load_binary_reporting(&mut self, path: &str, missing: MissingFile) -> BinaryAsset {
        match normalize_root_path(path).inspect_err(warn_invalid_path) {
            Ok(path) => self.shared.load_binary_root(&path, missing),
            Err(error) => {
                BinaryAsset::from_handle(self.shared.failed_handle::<BinaryAssetData>(error))
            }
        }
    }

    /// Load the whole file at `path` as raw bytes the system can page out
    /// (ADR 0098): a read-only memory mapping where the host can map it, so
    /// a large file a game keeps for a whole scene is not held in its heap.
    /// Take it with [`take_binary_mapped`](Self::take_binary_mapped).
    ///
    /// Desktop, iOS, libretro, Android `user://` and an Android APK asset
    /// stored uncompressed map; a compressed APK asset, a source the game
    /// mounted and the browser read into memory instead, which saves
    /// nothing there: read such files in ranges where
    /// [`FileBytes::is_mapped`] says they are not mapped. Only map files
    /// that stay as they are: a mapped file truncated by another program
    /// crashes the reader on Unix, and Windows can't delete or replace it
    /// while it is mapped. Loads of the same path share a handle, apart
    /// from `load_binary` ones; no loader runs.
    pub fn load_binary_mapped(&mut self, path: &str) -> BinaryAsset {
        self.load_binary_mapped_reporting(path, MissingFile::Warn)
    }

    /// [`load_binary_mapped`](Self::load_binary_mapped) for one place a
    /// search looks in: a missing file is not a warning. See
    /// [`load_optional`](Self::load_optional).
    pub fn load_optional_binary_mapped(&mut self, path: &str) -> BinaryAsset {
        self.load_binary_mapped_reporting(path, MissingFile::Expected)
    }

    fn load_binary_mapped_reporting(&mut self, path: &str, missing: MissingFile) -> BinaryAsset {
        let handle = match normalize_root_path(path).inspect_err(warn_invalid_path) {
            Ok(path) => Handle::from_key(self.shared.reserve_generic(
                &path,
                TypeId::of::<BinaryAssetData>(),
                std::any::type_name::<BinaryAssetData>(),
                LoadOperation::ReadMapped,
                missing,
            )),
            Err(error) => self.shared.failed_handle::<BinaryAssetData>(error),
        };
        BinaryAsset::from_handle(handle)
    }

    pub fn load_image(&mut self, path: &str) -> Image {
        self.load_image_into(path, None)
    }

    /// Load an image file into `atlas`. When it finishes loading, the
    /// engine packs it into the atlas's shared textures, so its sprites batch
    /// with the atlas's other images; it is freed with the atlas
    /// (`Renderer::destroy_atlas`) or alone (`Renderer::unload_image`).
    /// Loading the same path into the same atlas again returns the same
    /// image; loading it with `load_image` gives a separate image.
    pub fn load_image_in(&mut self, atlas: crate::Atlas, path: &str) -> Image {
        if atlas.owner() != self.owner.id() {
            let error = foreign_facade_error(
                crate::HandleKind::Atlas,
                atlas.debug_id(),
                "Atlas",
                "Assets",
            );
            return self.failed_image(error.to_string());
        }
        self.load_image_into(path, Some(atlas))
    }

    fn load_image_into(&mut self, path: &str, atlas: Option<crate::Atlas>) -> Image {
        match normalize_root_path(path).inspect_err(warn_invalid_path) {
            Ok(path) => self.shared.load_image_root(&self.owner, &path, atlas),
            Err(error) => self.failed_image(error.to_string()),
        }
    }

    fn failed_image(&mut self, error: String) -> Image {
        self.owner.with_store_mut(|stores| {
            let image = stores.insert_loading_image();
            *stores.image_mut(image).expect("new image") = ImageState::Failed(error);
            image
        })
    }

    pub fn load_audio(&mut self, path: &str) -> Sound {
        match normalize_root_path(path).inspect_err(warn_invalid_path) {
            Ok(path) => self.shared.load_audio_root(&self.owner, &path),
            Err(error) => {
                let sound = self
                    .owner
                    .with_store_mut(|stores| stores.insert_loading_sound());
                self.owner.with_store_mut(|stores| {
                    *stores.sound_mut(sound).expect("new sound") =
                        SoundState::Failed(error.to_string());
                });
                sound
            }
        }
    }

    pub fn load_ttf(&mut self, path: &str) -> Font {
        match normalize_root_path(path).inspect_err(warn_invalid_path) {
            Ok(path) => self.shared.load_ttf_root(&self.owner, &path),
            Err(error) => {
                let font = self
                    .owner
                    .with_store_mut(|stores| stores.insert_loading_font());
                self.owner.with_store_mut(|stores| {
                    *stores.font_mut(font).expect("new font") =
                        FontState::Failed(error.to_string());
                });
                font
            }
        }
    }

    pub fn status<T: Asset>(&self, handle: Handle<T>) -> Result<ResourceStatus> {
        self.shared.status(handle)
    }

    pub fn get<T: Asset>(&self, handle: Handle<T>) -> Result<Option<AssetRead<'_, T>>> {
        self.shared.get(handle)
    }

    pub fn error<T: Asset>(
        &self,
        handle: Handle<T>,
    ) -> Result<Option<std::sync::Arc<anyhow::Error>>> {
        self.shared.error(handle)
    }

    /// Return the current state of a custom asset handle with one store lookup.
    ///
    /// `AssetReadiness::Ready` carries an [`AssetRead`] that keeps the ready value
    /// alive without holding the generic asset-store lock. `AssetReadiness::Failed`
    /// returns the original loader error behind an `Arc`, preserving downcasts
    /// and identity across repeated polls.
    pub fn readiness<T: Asset>(&self, handle: Handle<T>) -> Result<AssetReadiness<'_, T>> {
        self.shared.readiness(handle)
    }

    pub fn binary_status(&self, binary: BinaryAsset) -> Result<ResourceStatus> {
        self.shared.status(binary.handle())
    }

    pub fn binary_error(
        &self,
        binary: BinaryAsset,
    ) -> Result<Option<std::sync::Arc<anyhow::Error>>> {
        self.shared.error(binary.handle())
    }

    /// The loaded bytes. A whole-file buffer moves out directly. Taking
    /// a range can require a copy. A second take fails with
    /// `BinaryAssetTaken`, and an asset loaded with
    /// `load_binary_mapped` fails with `BinaryAssetMapped`. Wrap them in
    /// `std::io::Cursor::new(bytes)` to read them as a stream.
    pub fn take_binary(&self, binary: BinaryAsset) -> Result<Vec<u8>> {
        self.shared.take_binary(binary)
    }

    /// The fetched bytes and their position in the file. Like `take_binary`,
    /// this consumes the asset's bytes. A range ends at the end of the file
    /// if it is shorter than requested. The result can be the whole file
    /// when the source could not read just part
    /// of it. Keep them to serve later ranges without fetching the file
    /// again (ADR 0048).
    pub fn take_binary_range(&self, binary: BinaryAsset) -> Result<BinaryRange> {
        self.shared.take_binary_range(binary)
    }

    /// The bytes of a `load_binary_mapped`, mapped where the host could map
    /// the file, moved out like `take_binary`. It takes any binary asset:
    /// another load's bytes come on the heap, without a copy beyond what
    /// `take_binary` makes. Clones share the bytes; the mapping is released
    /// with the last one.
    pub fn take_binary_mapped(&self, binary: BinaryAsset) -> Result<FileBytes> {
        self.shared.take_binary_mapped(binary)
    }

    pub fn unload<T: Asset>(&mut self, handle: Handle<T>) -> Result<()> {
        self.shared.remove_generic_handle(handle.key());
        self.shared.unload(handle);
        Ok(())
    }

    /// Release a binary asset, including pending, failed, or already taken data.
    /// Copied handles become stale; unloading stale or foreign handles is a no-op.
    pub fn unload_binary(&mut self, binary: BinaryAsset) -> Result<()> {
        self.unload(binary.handle())
    }

    pub fn prepare(&mut self) -> Result<()> {
        self.prepare_dependency_reservations();
        loop {
            match self.completion_rx.try_recv() {
                Ok(completed) => self.apply_completion(completed),
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
    }

    fn prepare_dependency_reservations(&mut self) {
        let Some(reservation_rx) = self.reservation_rx.as_ref() else {
            return;
        };
        for _ in 0..MAX_DEPENDENCY_RESERVATIONS_PER_PREPARE {
            match reservation_rx.try_recv() {
                Ok(reservation) => {
                    let result = self.owner.with_store_mut(|stores| {
                        self.shared.resolve_builtin_dependency_on_owner(
                            stores,
                            &reservation.parent_path,
                            reservation.path,
                            reservation.kind,
                        )
                    });
                    let _ = reservation.response_tx.send(result);
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return,
            }
        }
    }

    fn apply_completion(&mut self, completed: CompletedLoad) {
        match completed.result {
            Ok(LoadedAsset::Image(data)) => self.settle_image(completed.id, data),
            Ok(LoadedAsset::Sound(data)) => self.settle_sound(completed.id, data),
            Ok(LoadedAsset::Font(data)) => self.settle_font(completed.id, data),
            Ok(LoadedAsset::Binary(data)) => self.settle_binary(completed.id, data),
            Ok(LoadedAsset::Custom { type_id, value }) => {
                self.settle_custom(completed.id, type_id, value)
            }
            Err(error) => {
                let report = self.shared.failure_report(completed.id, &error);
                self.shared.report_failure(&error, report);
                self.settle_failed(completed.id, error)
            }
        }
    }

    fn settle_image(&self, id: u64, data: ImageData) {
        if let Some(image) = self.shared.take_image_for_request(id) {
            self.owner.with_store_mut(|stores| {
                if let Some(state) = stores.image_mut(image) {
                    *state = ImageState::Installing(data);
                }
            });
            self.shared.push_pending_image_install(image);
        }
    }

    fn settle_sound(&self, id: u64, data: SoundData) {
        if let Some(sound) = self.shared.take_sound_for_request(id) {
            self.owner.with_store_mut(|stores| {
                if let Some(state) = stores.sound_mut(sound) {
                    *state = SoundState::Installing(data);
                }
            });
            self.shared.push_pending_sound_install(sound);
        }
    }

    fn settle_font(&self, id: u64, data: TtfFontData) {
        if let Some(font) = self.shared.take_font_for_request(id) {
            self.owner.with_store_mut(|stores| {
                if let Some(state) = stores.font_mut(font) {
                    *state = FontState::Installing(crate::FontPayload::Ttf(data));
                }
            });
            self.shared.push_pending_font_install(font);
        }
    }

    fn settle_binary(&self, id: u64, data: BinaryAssetData) {
        if let Some(request) = self.shared.take_generic_for_request(id) {
            self.shared.note_generic_success(request.key);
            let handle = Handle::<BinaryAssetData>::from_key(request.key);
            self.shared.set_generic_ready(handle, data);
        }
    }

    fn settle_custom(&self, id: u64, type_id: TypeId, value: Box<dyn std::any::Any + Send + Sync>) {
        if let Some(request) = self.shared.take_generic_for_request(id) {
            self.shared.note_generic_success(request.key);
            if request.type_id == type_id {
                self.shared.set_generic_ready_erased(request.key, value);
            }
        }
    }

    fn settle_failed(&self, id: u64, error: std::sync::Arc<anyhow::Error>) {
        if let Some(image) = self.shared.take_image_for_request(id) {
            self.owner.with_store_mut(|stores| {
                if let Some(state) = stores.image_mut(image) {
                    *state = ImageState::Failed(error.to_string());
                }
            });
            self.shared.push_pending_image_failure(image);
        }
        if let Some(sound) = self.shared.take_sound_for_request(id) {
            self.owner.with_store_mut(|stores| {
                if let Some(state) = stores.sound_mut(sound) {
                    *state = SoundState::Failed(error.to_string());
                }
            });
            self.shared.push_pending_sound_failure(sound);
        }
        if let Some(font) = self.shared.take_font_for_request(id) {
            self.owner.with_store_mut(|stores| {
                if let Some(state) = stores.font_mut(font) {
                    *state = FontState::Failed(error.to_string());
                }
            });
        }
        if let Some(request) = self.shared.take_generic_for_request(id) {
            self.shared.set_generic_failed_key(request.key, error);
        }
    }

    #[doc(hidden)]
    pub fn prepare_audio(&mut self, audio: &mut Audio) -> Result<()> {
        if !self.owner.same_runtime(audio.owner()) {
            return match self.shared.pending_audio_handle() {
                Some(sound) => Err(foreign_facade_error(
                    crate::HandleKind::Sound,
                    sound.debug_id(),
                    "Assets",
                    "Audio",
                )),
                None => Ok(()),
            };
        }
        for sound in self.shared.take_pending_sound_installs() {
            let data = self.owner.with_store_mut(|stores| {
                let state = stores.sound_mut(sound)?;
                match std::mem::replace(state, SoundState::Loading) {
                    SoundState::Installing(data) => Some(data),
                    other => {
                        *state = other;
                        None
                    }
                }
            });
            if let Some(data) = data {
                if let Err(error) = audio.install_sound(sound, data) {
                    audio.fail_sound(sound, error.to_string());
                }
            }
        }
        for sound in self.shared.take_pending_sound_failures() {
            let error = self.owner.with_store(|stores| match stores.sound(sound) {
                Some(SoundState::Failed(error)) => Some(error.clone()),
                _ => None,
            });
            if let Some(error) = error {
                audio.fail_sound(sound, error);
            }
        }
        Ok(())
    }

    #[doc(hidden)]
    pub fn prepare_renderer(&mut self, renderer: &mut Renderer) -> Result<()> {
        if !self.owner.same_runtime(renderer.owner()) {
            return match self.shared.pending_renderer_handle() {
                Some(PendingRendererHandle::Image(image)) => Err(foreign_facade_error(
                    crate::HandleKind::Image,
                    image.debug_id(),
                    "Assets",
                    "Renderer",
                )),
                Some(PendingRendererHandle::Font(font)) => Err(foreign_facade_error(
                    crate::HandleKind::Font,
                    font.debug_id(),
                    "Assets",
                    "Renderer",
                )),
                None => Ok(()),
            };
        }
        renderer.begin_image_install_batch();
        for readiness in self.shared.take_pending_image_readiness() {
            match readiness {
                PendingImageReadiness::Install(image) => {
                    let data = self.owner.with_store_mut(|stores| {
                        let state = stores.image_mut(image)?;
                        match std::mem::replace(state, ImageState::Loading) {
                            ImageState::Installing(data) => Some(data),
                            other => {
                                *state = other;
                                None
                            }
                        }
                    });
                    if let Some(data) = data {
                        if let Err(error) = renderer.install_image(image, data) {
                            self.owner.with_store_mut(|stores| {
                                if let Some(state) = stores.image_mut(image) {
                                    *state = ImageState::Failed(error.to_string());
                                }
                            });
                        }
                    }
                    renderer.validate_sprite_regions_for_image(image);
                }
                PendingImageReadiness::Failed(image) => {
                    renderer.validate_sprite_regions_for_image(image);
                }
            }
        }
        for font in self.shared.take_pending_font_installs() {
            let data = self.owner.with_store_mut(|stores| {
                let state = stores.font_mut(font)?;
                match std::mem::replace(state, FontState::Loading) {
                    FontState::Installing(payload) => Some(payload),
                    other => {
                        *state = other;
                        None
                    }
                }
            });
            if let Some(data) = data {
                renderer.install_font(&font, data)?;
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn built_in_request_counts(&self) -> (usize, usize, usize) {
        self.shared.built_in_request_counts()
    }

    #[cfg(test)]
    pub(crate) fn reservation_send_count(&self) -> usize {
        self.shared.reservation_send_count()
    }

    /// The failures logged as warnings since the last call.
    #[cfg(test)]
    pub(crate) fn take_warnings(&self) -> Vec<String> {
        self.shared.take_warnings()
    }
}

impl Drop for Assets {
    fn drop(&mut self) {
        self.shared.close();
        self.reservation_rx.take();
    }
}

/// Report a path `load_*` rejects before any request is made.
fn warn_invalid_path(error: &anyhow::Error) {
    log::warn!("asset path rejected: {error:#}");
}
