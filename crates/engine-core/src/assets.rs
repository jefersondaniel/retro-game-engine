//! Asset request tracking and completion settling.
//!
//! `Assets` owns submit-and-forget load handles, deduplicates requests by path
//! and type, and settles host-runner completions. Backend installation stays in
//! renderer/audio subsystems so backend-native handles do not cross asset APIs.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use crate::{
    AssetKind, Audio, BoxedLoader, CompletedLoad, CompletedLoadTx, Font, Image, LoadChannels,
    LoadRequest, LoadRequestRx, LoadedAsset, Renderer, Result, Sound,
};

#[derive(Debug)]
pub struct Assets {
    request_tx: Sender<LoadRequest>,
    request_rx: Option<LoadRequestRx>,
    completion_tx: CompletedLoadTx,
    completion_rx: Receiver<CompletedLoad>,
    images_by_path: HashMap<String, Image>,
    images_by_request: HashMap<u64, Image>,
    sounds_by_path: HashMap<String, Sound>,
    sounds_by_request: HashMap<u64, Sound>,
    fonts_by_path: HashMap<String, Font>,
    fonts_by_request: HashMap<u64, Font>,
    next_request_id: u64,
}

impl Assets {
    pub fn new() -> Self {
        let (request_tx, request_rx) = mpsc::channel();
        let (completion_tx, completion_rx) = mpsc::channel();
        Self {
            request_tx,
            request_rx: Some(request_rx),
            completion_tx,
            completion_rx,
            images_by_path: HashMap::new(),
            images_by_request: HashMap::new(),
            sounds_by_path: HashMap::new(),
            sounds_by_request: HashMap::new(),
            fonts_by_path: HashMap::new(),
            fonts_by_request: HashMap::new(),
            next_request_id: 1,
        }
    }

    pub fn register_boxed(&mut self, _loader: BoxedLoader) {}

    pub fn load_channels(&mut self) -> Option<LoadChannels> {
        self.request_rx.take().map(|requests| LoadChannels {
            requests,
            completions: self.completion_tx.clone(),
        })
    }

    pub fn load_image(&mut self, path: &str) -> Image {
        if let Some(image) = self.images_by_path.get(path) {
            if image.is_alive() {
                return *image;
            }
            self.images_by_path.remove(path);
        }

        let id = self.next_request_id;
        self.next_request_id += 1;

        let image = Image::loading();
        self.images_by_path.insert(path.to_string(), image);
        self.images_by_request.insert(id, image);

        let request = LoadRequest {
            id,
            path: path.to_string(),
            kind: AssetKind::Image,
        };
        if let Err(error) = self.request_tx.send(request) {
            image.set_failed(format!("failed to enqueue image load: {error}"));
        }

        image
    }

    pub fn load_audio(&mut self, path: &str) -> Sound {
        if let Some(sound) = self.sounds_by_path.get(path) {
            if sound.is_alive() {
                return *sound;
            }
            self.sounds_by_path.remove(path);
        }

        let id = self.next_request_id;
        self.next_request_id += 1;

        let sound = Sound::loading();
        self.sounds_by_path.insert(path.to_string(), sound);
        self.sounds_by_request.insert(id, sound);

        let request = LoadRequest {
            id,
            path: path.to_string(),
            kind: AssetKind::Sound,
        };
        if let Err(error) = self.request_tx.send(request) {
            sound.set_failed(format!("failed to enqueue audio load: {error}"));
        }

        sound
    }

    pub fn load_ttf(&mut self, path: &str) -> Font {
        if let Some(font) = self.fonts_by_path.get(path) {
            if font.is_alive() {
                return *font;
            }
            self.fonts_by_path.remove(path);
        }

        let id = self.next_request_id;
        self.next_request_id += 1;

        let font = Font::loading();
        self.fonts_by_path.insert(path.to_string(), font);
        self.fonts_by_request.insert(id, font);

        let request = LoadRequest {
            id,
            path: path.to_string(),
            kind: AssetKind::Font,
        };
        if let Err(error) = self.request_tx.send(request) {
            font.set_failed(format!("failed to enqueue font load: {error}"));
        }

        font
    }

    pub fn prepare(&mut self) -> Result<()> {
        loop {
            match self.completion_rx.try_recv() {
                Ok(completed) => self.apply_completion(completed),
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
    }

    fn apply_completion(&mut self, completed: CompletedLoad) {
        match completed.result {
            Ok(LoadedAsset::Image(data)) => {
                if let Some(image) = self.images_by_request.get(&completed.id) {
                    image.set_installing(data);
                }
            }
            Ok(LoadedAsset::Sound(data)) => {
                if let Some(sound) = self.sounds_by_request.get(&completed.id) {
                    sound.set_installing(data);
                }
            }
            Ok(LoadedAsset::Font(data)) => {
                if let Some(font) = self.fonts_by_request.get(&completed.id) {
                    font.set_installing(data);
                }
            }
            Err(error) => {
                if let Some(image) = self.images_by_request.get(&completed.id) {
                    image.set_failed(error.clone());
                }
                if let Some(sound) = self.sounds_by_request.get(&completed.id) {
                    sound.set_failed(error.clone());
                }
                if let Some(font) = self.fonts_by_request.get(&completed.id) {
                    font.set_failed(error);
                }
            }
        }
    }

    #[doc(hidden)]
    pub fn prepare_audio(&mut self, audio: &mut Audio) -> Result<()> {
        for sound in self.sounds_by_request.values() {
            if let Some(data) = sound.take_installing() {
                if let Err(error) = audio.install_sound(*sound, data) {
                    sound.set_failed(error.to_string());
                }
            }
        }
        Ok(())
    }

    #[doc(hidden)]
    pub fn prepare_renderer(&mut self, renderer: &mut Renderer) -> Result<()> {
        for font in self.fonts_by_request.values() {
            if let Some(data) = font.take_installing() {
                renderer.install_font(font, data)?;
            }
        }
        Ok(())
    }
}

impl Default for Assets {
    fn default() -> Self {
        Self::new()
    }
}
