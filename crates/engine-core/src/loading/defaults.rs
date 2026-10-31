//! Pure payload adapters registered alongside application loaders.
//!
//! Selection and duplicate policy live in `registry`; these adapters only read
//! supplied streams and decode bytes. The binary adapter is a terminal fallback
//! for unregistered extensions, including paths with no extension.

use std::any::Any;
use std::io::Read;

use super::{BoxedLoader, LoadDeps, Loader, LoaderRoute, StreamPayload};
use crate::{BinaryAssetData, ImageData, Result, SoundData, TtfFontData};

// Hosts already own a Vec: defaults consume it directly instead of copying it
// through Read::read_to_end. Custom loaders retain the public stream contract.
pub(super) type ByteDecoder = fn(&str, Vec<u8>) -> Result<Box<dyn Any + Send + Sync>>;

fn bytes(mut stream: StreamPayload) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    Ok(bytes)
}

struct ImageLoader;
impl Loader for ImageLoader {
    type Output = ImageData;
    fn extensions(&self) -> &'static [&'static str] {
        &["png", "jpg", "jpeg"]
    }
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> Result<ImageData> {
        super::builtin::decode_image_data(&deps.parent_path, &bytes(stream)?)
    }
}

struct SoundLoader {
    extensions: &'static [&'static str],
}
impl Loader for SoundLoader {
    type Output = SoundData;
    fn extensions(&self) -> &'static [&'static str] {
        self.extensions
    }
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> Result<SoundData> {
        super::builtin::decode_sound_data(&deps.parent_path, bytes(stream)?)
    }
}

struct FontLoader;
impl Loader for FontLoader {
    type Output = TtfFontData;
    fn extensions(&self) -> &'static [&'static str] {
        &["ttf", "ttc"]
    }
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> Result<TtfFontData> {
        super::builtin::decode_font_data(&deps.parent_path, bytes(stream)?)
    }
}

struct BinaryLoader;
impl Loader for BinaryLoader {
    type Output = BinaryAssetData;
    fn extensions(&self) -> &'static [&'static str] {
        &[]
    }
    fn load(&self, stream: StreamPayload, _: &LoadDeps) -> Result<BinaryAssetData> {
        Ok(BinaryAssetData::new(bytes(stream)?))
    }
}

pub(super) fn binary_loader() -> BoxedLoader {
    BoxedLoader::built_in(BinaryLoader, LoaderRoute::Binary, |_, bytes| {
        Ok(Box::new(BinaryAssetData::new(bytes)))
    })
}

pub(super) fn loaders() -> [BoxedLoader; 4] {
    [
        BoxedLoader::built_in(ImageLoader, LoaderRoute::BuiltIn, |path, bytes| {
            Ok(Box::new(super::builtin::decode_image_data(path, &bytes)?))
        }),
        BoxedLoader::built_in(
            SoundLoader {
                extensions: &["wav", "wave", "ogg"],
            },
            LoaderRoute::BuiltIn,
            |path, bytes| Ok(Box::new(super::builtin::decode_sound_data(path, bytes)?)),
        ),
        BoxedLoader::built_in(
            SoundLoader {
                extensions: &["mp3"],
            },
            LoaderRoute::BuiltInWasmStreamedMp3,
            |path, bytes| Ok(Box::new(super::builtin::decode_sound_data(path, bytes)?)),
        ),
        BoxedLoader::built_in(FontLoader, LoaderRoute::BuiltIn, |path, bytes| {
            Ok(Box::new(super::builtin::decode_font_data(path, bytes)?))
        }),
    ]
}
