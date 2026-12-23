//! The picture a game's window has in its title bar and on the taskbar.
//!
//! It is part of `GameConfig` as the bytes of a PNG file, because the window
//! opens before the game can load anything (ADR 0104). The host that opens
//! the window decodes it. The icons a system shows for a program that is not
//! running belong to its package: an Android app takes its own from
//! `cargo rge apk`.

use anyhow::Context;

use crate::{ImageData, Result};

/// The icon of the game's window, on Windows and on Linux with X11.
///
/// Use a square PNG of 128×128 or 256×256 pixels, transparent where the icon
/// has no color: the host makes the smaller sizes from it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WindowIcon {
    png: &'static [u8],
}

impl WindowIcon {
    /// The icon in the bytes of a PNG file, usually from `include_bytes!`.
    /// They are read when the window opens. Bytes that are not a square PNG
    /// leave the window without an icon, and the host logs why.
    pub const fn png(bytes: &'static [u8]) -> Self {
        Self { png: bytes }
    }

    /// The icon's pixels, for the host that opens the window.
    pub fn decode(self) -> Result<ImageData> {
        let image = image::load_from_memory_with_format(self.png, image::ImageFormat::Png)
            .context("the window icon is not a PNG image")?
            .to_rgba8();
        let (width, height) = image.dimensions();
        anyhow::ensure!(
            width == height,
            "the window icon must be square, not {width}x{height}"
        );
        ImageData::rgba8(width, height, image.into_raw())
    }
}

/// The size only: a file's bytes would fill the log of whoever prints a
/// `GameConfig`.
impl std::fmt::Debug for WindowIcon {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "WindowIcon({} bytes)", self.png.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> &'static [u8] {
        let mut bytes = Vec::new();
        image::RgbaImage::from_pixel(width, height, image::Rgba([1, 2, 3, 4]))
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes.leak()
    }

    #[test]
    fn a_square_png_gives_its_pixels() {
        let image = WindowIcon::png(png(2, 2)).decode().unwrap();
        assert_eq!(image.dimensions(), (2, 2));
        assert_eq!(image.pixels(), [1, 2, 3, 4].repeat(4));
    }

    #[test]
    fn other_bytes_and_other_shapes_are_errors() {
        let error = |bytes| WindowIcon::png(bytes).decode().unwrap_err().to_string();
        assert!(error(b"GIF89a").contains("not a PNG"));
        assert!(error(png(2, 1)).contains("square, not 2x1"));
    }

    #[test]
    fn printing_it_leaves_the_bytes_out() {
        assert_eq!(
            format!("{:?}", WindowIcon::png(&[0; 9])),
            "WindowIcon(9 bytes)"
        );
    }
}
