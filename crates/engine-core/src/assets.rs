//! Asset request tracking and completion settling.
//!
//! `Assets` is the game-facing loading facade. It reserves store-backed handles,
//! deduplicates typed requests, registers custom loaders, and settles completed
//! loads without exposing host filesystem or worker details to game code.

use std::any::TypeId;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use crate::loading::{normalize_root_path, LoadDependencyRequester};
use crate::{
    Asset, AssetKind, AssetRead, AssetReadiness, Audio, BinaryAsset, BinaryAssetData, BoxedLoader,
    CompletedLoad, CompletedLoadTx, Font, Handle, Image, ImageData, LoadChannels, LoadRequestRx,
    LoadedAsset, Loader, LoaderRoute, Renderer, ResourceStatus, Result, Sound, SoundData,
    TtfFontData,
};

mod request;

use request::{AssetLoadShared, BuiltInDependencyReservation, PendingImageReadiness};

pub struct Assets {
    shared: Arc<AssetLoadShared>,
    request_rx: Option<LoadRequestRx>,
    completion_tx: CompletedLoadTx,
    completion_rx: Receiver<CompletedLoad>,
    reservation_rx: Receiver<BuiltInDependencyReservation>,
}

impl std::fmt::Debug for Assets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assets").finish_non_exhaustive()
    }
}

impl Assets {
    pub fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (completion_tx, completion_rx) = mpsc::channel();
        let (reservation_tx, reservation_rx) = mpsc::channel();
        Self {
            shared: Arc::new(AssetLoadShared::new(request_tx, reservation_tx)),
            request_rx: Some(request_rx),
            completion_tx,
            completion_rx,
            reservation_rx,
        }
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
        match normalize_root_path(path) {
            Ok(path) if TypeId::of::<T>() == TypeId::of::<BinaryAssetData>() => {
                let binary = self.shared.reserve_generic::<BinaryAssetData>(
                    &path,
                    AssetKind::Binary,
                    LoaderRoute::Binary,
                    None,
                );
                Handle::from_key(binary.key())
            }
            Ok(path) => self.shared.load_custom_root::<T>(&path),
            Err(error) => self.shared.failed_handle::<T>(error),
        }
    }

    pub fn load_binary(&mut self, path: &str) -> BinaryAsset {
        match normalize_root_path(path) {
            Ok(path) => self.shared.load_binary_root(&path),
            Err(error) => {
                BinaryAsset::from_handle(self.shared.failed_handle::<BinaryAssetData>(error))
            }
        }
    }

    pub fn load_image(&mut self, path: &str) -> Image {
        match normalize_root_path(path) {
            Ok(path) => self.shared.load_image_root(&path),
            Err(error) => {
                let image = Image::loading();
                image.set_failed(error.to_string());
                image
            }
        }
    }

    pub fn load_audio(&mut self, path: &str) -> Sound {
        match normalize_root_path(path) {
            Ok(path) => self.shared.load_audio_root(&path),
            Err(error) => {
                let sound = Sound::loading();
                sound.set_failed(error.to_string());
                sound
            }
        }
    }

    pub fn load_ttf(&mut self, path: &str) -> Font {
        match normalize_root_path(path) {
            Ok(path) => self.shared.load_ttf_root(&path),
            Err(error) => {
                let font = Font::loading();
                font.set_failed(error.to_string());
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

    pub fn take_binary(&self, binary: BinaryAsset) -> Result<crate::StreamPayload> {
        self.shared.take_binary(binary)
    }

    pub fn unload<T: Asset>(&mut self, handle: Handle<T>) -> Result<()> {
        self.shared.remove_generic_handle(handle.key());
        self.shared.unload(handle);
        Ok(())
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
        loop {
            match self.reservation_rx.try_recv() {
                Ok(reservation) => {
                    let result = self.shared.resolve_builtin_dependency_on_owner(
                        &reservation.parent_path,
                        reservation.path,
                        reservation.kind,
                    );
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
            Err(error) => self.settle_failed(completed.id, error),
        }
    }

    fn settle_image(&self, id: u64, data: ImageData) {
        if let Some(image) = self.shared.take_image_for_request(id) {
            image.set_installing(data);
            self.shared.push_pending_image_install(image);
        }
    }

    fn settle_sound(&self, id: u64, data: SoundData) {
        if let Some(sound) = self.shared.take_sound_for_request(id) {
            sound.set_installing(data);
            self.shared.push_pending_sound_install(sound);
        }
    }

    fn settle_font(&self, id: u64, data: TtfFontData) {
        if let Some(font) = self.shared.take_font_for_request(id) {
            font.set_installing(data);
            self.shared.push_pending_font_install(font);
        }
    }

    fn settle_binary(&self, id: u64, data: BinaryAssetData) {
        if let Some(request) = self.shared.take_generic_for_request(id) {
            let handle = Handle::<BinaryAssetData>::from_key(request.key);
            self.shared.set_generic_ready(handle, data);
        }
    }

    fn settle_custom(&self, id: u64, type_id: TypeId, value: Box<dyn std::any::Any + Send + Sync>) {
        if let Some(request) = self.shared.take_generic_for_request(id) {
            if request.type_id == type_id {
                self.shared.set_generic_ready_erased(request.key, value);
            }
        }
    }

    fn settle_failed(&self, id: u64, error: std::sync::Arc<anyhow::Error>) {
        if let Some(image) = self.shared.take_image_for_request(id) {
            image.set_failed(error.to_string());
            self.shared.push_pending_image_failure(image);
        }
        if let Some(sound) = self.shared.take_sound_for_request(id) {
            sound.set_failed(error.to_string());
            self.shared.push_pending_sound_failure(sound);
        }
        if let Some(font) = self.shared.take_font_for_request(id) {
            font.set_failed(error.to_string());
        }
        if let Some(request) = self.shared.take_generic_for_request(id) {
            self.shared.set_generic_failed_key(request.key, error);
        }
    }

    #[doc(hidden)]
    pub fn prepare_audio(&mut self, audio: &mut Audio) -> Result<()> {
        for sound in self.shared.take_pending_sound_installs() {
            if let Some(data) = sound.take_installing() {
                if let Err(error) = audio.install_sound(sound, data) {
                    audio.fail_sound(sound, error.to_string());
                }
            }
        }
        for sound in self.shared.take_pending_sound_failures() {
            if let Some(error) = sound.error() {
                audio.fail_sound(sound, error);
            }
        }
        Ok(())
    }

    #[doc(hidden)]
    pub fn prepare_renderer(&mut self, renderer: &mut Renderer) -> Result<()> {
        renderer.begin_image_install_batch();
        for readiness in self.shared.take_pending_image_readiness() {
            match readiness {
                PendingImageReadiness::Install(image) => {
                    if let Some(data) = image.take_installing() {
                        if let Err(error) = renderer.install_image(image, data) {
                            image.set_failed(error.to_string());
                        }
                    }
                    renderer.validate_atlas_regions_for_image(image);
                }
                PendingImageReadiness::Failed(image) => {
                    renderer.validate_atlas_regions_for_image(image);
                }
            }
        }
        for font in self.shared.take_pending_font_installs() {
            if let Some(data) = font.take_installing() {
                renderer.install_font(&font, data)?;
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn built_in_request_counts(&self) -> (usize, usize, usize) {
        self.shared.built_in_request_counts()
    }
}

impl Default for Assets {
    fn default() -> Self {
        Self::new()
    }
}
