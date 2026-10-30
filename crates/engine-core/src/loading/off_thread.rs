//! Built-in decoding as an engine `Job`, for hosts whose load pump runs on
//! the game thread (wasm). The job is registered for every game under the
//! reserved `engine.` prefix, so the copy of the game inside a Web Worker can
//! run it. Only built-in PNG/JPEG images go this way: their output is plain
//! pixels, while custom loader outputs are arbitrary Rust types that cannot
//! cross into another wasm memory.

use serde::{Deserialize, Serialize};

use super::builtin::decode_rgba8;
use crate::{ImageData, Job, Result};

/// Decodes `(path, file bytes)` into RGBA8 pixels.
#[doc(hidden)]
pub struct ImageDecodeJob;

impl Job for ImageDecodeJob {
    const NAME: &'static str = "engine.decode-image";
    type Input = (String, Vec<u8>);
    type Output = DecodedImage;

    fn run((path, bytes): (String, Vec<u8>)) -> Result<DecodedImage> {
        let (width, height, pixels) = decode_rgba8(&path, &bytes)?;
        Ok(DecodedImage {
            width,
            height,
            pixels,
        })
    }
}

#[doc(hidden)]
#[derive(Debug, Serialize, Deserialize)]
pub struct DecodedImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl DecodedImage {
    pub fn into_image_data(self) -> Result<ImageData> {
        ImageData::rgba8(self.width, self.height, self.pixels)
    }
}
