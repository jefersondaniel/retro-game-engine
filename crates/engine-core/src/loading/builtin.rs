//! Built-in decode routes for framework-provided asset kinds.
//!
//! Host runners fetch bytes and pass requests here. This module chooses between
//! framework built-ins (image/audio/font/binary) and request-carried custom
//! loaders, but it does not reserve handles or install renderer/audio backend
//! resources. Wasm-specific MP3 streaming remains selected by request route
//! metadata before byte fetch.

use crate::audio_decode::{decode_or_stream_mp3, decode_wav};
use crate::{BinaryAssetData, ImageData, Result, SoundData, TtfFontData};

use super::{AssetKind, CompletedLoad, LoadDeps, LoadRequest, LoadedAsset};

pub fn decode_load_request(request: &LoadRequest, bytes: Vec<u8>) -> CompletedLoad {
    let deps = LoadDeps::empty(request.path.clone());
    decode_load_request_with_deps(request, bytes, deps)
}

pub fn decode_load_request_with_deps(
    request: &LoadRequest,
    bytes: Vec<u8>,
    deps: LoadDeps,
) -> CompletedLoad {
    let result = match request.kind {
        AssetKind::Image => decode_image_data(&request.path, &bytes).map(LoadedAsset::Image),
        AssetKind::Sound => decode_sound_data(&request.path, bytes).map(LoadedAsset::Sound),
        AssetKind::Font => decode_font_data(&request.path, bytes).map(LoadedAsset::Font),
        AssetKind::Binary => Ok(LoadedAsset::Binary(BinaryAssetData::new(bytes))),
        AssetKind::Custom => match &request.loader {
            Some(loader) => loader
                .load(Box::new(std::io::Cursor::new(bytes)), &deps)
                .map(|value| LoadedAsset::Custom {
                    type_id: loader.output_type(),
                    value,
                }),
            None => Err(anyhow::anyhow!(
                "custom load request has no selected loader"
            )),
        },
    };

    match result {
        Ok(asset) => CompletedLoad {
            id: request.id,
            result: Ok(asset),
        },
        Err(error) => CompletedLoad::failed_error(request, error),
    }
}

pub fn decode_image_data(path: &str, bytes: &[u8]) -> Result<ImageData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (format, label) = match extension.as_str() {
        "png" => (image::ImageFormat::Png, "PNG"),
        "jpg" | "jpeg" => (image::ImageFormat::Jpeg, "JPEG"),
        _ => anyhow::bail!(
            "unsupported image format for {path:?}; built-in formats are PNG and JPEG"
        ),
    };

    let image = image::load_from_memory_with_format(bytes, format)
        .map_err(|error| anyhow::anyhow!("failed to decode {label} {path:?}: {error}"))?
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
