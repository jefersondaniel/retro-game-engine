//! Built-in decode routes for framework-provided asset kinds.
//!
//! Host runners fetch bytes and pass requests here. This module chooses between
//! framework built-ins (image/audio/font/binary) and request-carried custom
//! loaders, but it does not reserve handles or install renderer/audio backend
//! resources. Wasm-specific MP3 streaming remains selected by request route
//! metadata before byte fetch.

use crate::audio_decode::{decode_or_stream_mp3, decode_wav, route_ogg};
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
    let result = decode_selected(request, bytes, &deps);

    match result {
        Ok(asset) => CompletedLoad {
            id: request.id,
            result: Ok(asset),
        },
        Err(error) => CompletedLoad::failed_error(request, error),
    }
}

fn decode_selected(request: &LoadRequest, bytes: Vec<u8>, deps: &LoadDeps) -> Result<LoadedAsset> {
    // Requests constructed by hosts may omit selection; resolve through the same
    // defaults rather than maintaining a second extension-dispatch policy.
    let fallback;
    let loader = match &request.loader {
        Some(loader) => loader,
        None => {
            fallback = super::DecoderRegistry::default().loader_for_type(
                &request.path,
                request.asset_type,
                request.asset_type_name,
            )?;
            &fallback
        }
    };
    let value = loader.load_bytes(bytes, deps)?;
    Ok(match request.kind {
        AssetKind::Custom => LoadedAsset::Custom {
            type_id: loader.output_type(),
            value,
        },
        AssetKind::Image => LoadedAsset::Image(*value.downcast::<ImageData>().map_err(|_| {
            anyhow::anyhow!("selected image loader returned the wrong payload type")
        })?),
        AssetKind::Sound => LoadedAsset::Sound(*value.downcast::<SoundData>().map_err(|_| {
            anyhow::anyhow!("selected sound loader returned the wrong payload type")
        })?),
        AssetKind::Font => LoadedAsset::Font(*value.downcast::<TtfFontData>().map_err(|_| {
            anyhow::anyhow!("selected font loader returned the wrong payload type")
        })?),
        AssetKind::Binary => {
            LoadedAsset::Binary(*value.downcast::<BinaryAssetData>().map_err(|_| {
                anyhow::anyhow!("selected binary loader returned the wrong payload type")
            })?)
        }
    })
}

pub fn decode_image_data(path: &str, bytes: &[u8]) -> Result<ImageData> {
    let (width, height, pixels) = decode_rgba8(path, bytes)?;
    ImageData::rgba8(width, height, pixels)
}

/// PNG or JPEG bytes to `(width, height, RGBA8 pixels)`, chosen by extension.
pub(crate) fn decode_rgba8(path: &str, bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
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
    Ok((width, height, image.into_raw()))
}

pub fn decode_sound_data(path: &str, bytes: Vec<u8>) -> Result<SoundData> {
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "wav" | "wave" => decode_wav(path, &bytes),
        "ogg" => route_ogg(bytes),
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
        // A collection loads its first face; other faces go through
        // `TtfFontData::from_collection` and `Renderer::create_ttf_font`.
        "ttf" | "ttc" => TtfFontData::from_bytes(bytes),
        _ => {
            anyhow::bail!("unsupported font format for {path:?}; built-in formats are TTF and TTC")
        }
    }
}
