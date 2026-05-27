//! Asset loading contracts and default decode helpers.
//!
//! Framework code submits typed load requests through channels. Host runners own
//! fetching bytes and use these helpers to decode current built-in image/audio
//! formats before sending completions back to `Assets`.

use std::io::{Read, Seek};
use std::sync::mpsc::{Receiver, Sender};

use crate::audio_decode::{decode_or_stream_mp3, decode_wav};
use crate::{ImageData, Result, SoundData, TtfFontData};

pub trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

pub type StreamPayload = Box<dyn ReadSeek + Send + 'static>;

pub trait Loader: Send + Sync + 'static {
    type Output: Send + 'static;

    fn extensions(&self) -> &'static [&'static str];
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> Result<Self::Output>;
}

#[derive(Debug, Default)]
pub struct LoadDeps;

#[derive(Debug, Clone)]
pub struct BoxedLoader;

impl BoxedLoader {
    pub fn new<L: Loader>(_loader: L) -> Self {
        Self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Image,
    Sound,
    Font,
}

#[derive(Debug, Clone)]
pub struct LoadRequest {
    pub id: u64,
    pub path: String,
    pub kind: AssetKind,
}

#[derive(Debug)]
pub struct CompletedLoad {
    pub id: u64,
    pub result: std::result::Result<LoadedAsset, String>,
}

impl CompletedLoad {
    pub fn failed(request: &LoadRequest, error: impl Into<String>) -> Self {
        Self {
            id: request.id,
            result: Err(error.into()),
        }
    }
}

#[derive(Debug)]
pub enum LoadedAsset {
    Image(ImageData),
    Sound(SoundData),
    Font(TtfFontData),
}

pub type LoadRequestRx = Receiver<LoadRequest>;
pub type CompletedLoadTx = Sender<CompletedLoad>;

pub struct LoadChannels {
    pub requests: LoadRequestRx,
    pub completions: CompletedLoadTx,
}

pub fn decode_load_request(request: &LoadRequest, bytes: Vec<u8>) -> CompletedLoad {
    match request.kind {
        AssetKind::Image => match decode_image_data(&request.path, &bytes) {
            Ok(data) => CompletedLoad {
                id: request.id,
                result: Ok(LoadedAsset::Image(data)),
            },
            Err(error) => CompletedLoad::failed(request, error.to_string()),
        },
        AssetKind::Sound => match decode_sound_data(&request.path, bytes) {
            Ok(data) => CompletedLoad {
                id: request.id,
                result: Ok(LoadedAsset::Sound(data)),
            },
            Err(error) => CompletedLoad::failed(request, error.to_string()),
        },
        AssetKind::Font => match decode_font_data(&request.path, bytes) {
            Ok(data) => CompletedLoad {
                id: request.id,
                result: Ok(LoadedAsset::Font(data)),
            },
            Err(error) => CompletedLoad::failed(request, error.to_string()),
        },
    }
}

pub fn decode_image_data(path: &str, bytes: &[u8]) -> Result<ImageData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension != "png" {
        anyhow::bail!("unsupported image format for {path:?}; only PNG is implemented")
    }

    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|error| anyhow::anyhow!("failed to decode PNG {path:?}: {error}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    ImageData::rgba8(width, height, image.into_raw())
}

pub fn decode_sound_data(path: &str, bytes: Vec<u8>) -> Result<SoundData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "wav" | "wave" => decode_wav(path, &bytes),
        "ogg" => SoundData::encoded(bytes, "audio/ogg"),
        "mp3" => decode_or_stream_mp3(path, bytes),
        _ => anyhow::bail!(
            "unsupported audio format for {path:?}; built-in formats are WAV, OGG Vorbis, and MP3"
        ),
    }
}

pub fn decode_font_data(path: &str, bytes: Vec<u8>) -> Result<TtfFontData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "ttf" => TtfFontData::from_bytes(bytes),
        _ => anyhow::bail!("unsupported font format for {path:?}; only TTF is implemented"),
    }
}
