//! The image a host keeps a game's picture in, when what it shows is a copy
//! of that picture and not the buffer the renderer drew into: a window, or a
//! frontend that is handed a frame.
//!
//! [`Image`] owns the pixels and remembers what they hold, so the host only
//! says how large the picture is this frame and whether the engine's rules
//! call for it to be kept (ADR 0060). From that it tells the renderer what is
//! left of the last frame, which is the part that is easy to get wrong:
//!
//! - A picture of a new size starts from the clear colour.
//! - Only a kept image holds the frame before. The GL hosts draw a cleared
//!   frame straight to the output where the rules keep no image, and have
//!   nothing of it afterwards; here the pixels are still in memory, and they
//!   are treated as gone all the same, so the picture is the one GL shows.
//! - So a frame the game asks to repeat is left as it is only in a kept
//!   image; anywhere else it is drawn, and shows what changed.
//! - And a frame that is not cleared (`ClearMode::Never`) is drawn over the
//!   last one only if that one was a kept image too: the first such frame
//!   after cleared ones starts from the clear colour.
//!
//! None of this costs drawing: the pixels are named to the renderer
//! ([`FrameBuffer::kept_as`]), so a band that would come out the same is not
//! drawn again, kept image or not. A host that wants to know whether the
//! picture changed at all asks [`FrameReport::unchanged`].
//!
//! What belongs elsewhere: where the picture goes on the output and how it is
//! scaled (`present.rs`), and choosing the picture's size, which is the
//! host's reading of `RenderResolution` ([`Image::size_for`] helps).

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{ensure, Result};
use engine_core::{RenderResolution, Renderer, UVec2};

use crate::{FrameBuffer, FrameReport, LastFrame, PixelOrder, SoftRenderer, MAX_SIDE};

/// A number nothing in this process has had before: a name for an image's
/// pixels, and what a renderer is known by.
///
/// A renderer remembers what it drew under a name and leaves alone a band
/// that would come out the same. Were two images to share a name, the second
/// would be taken to hold the first one's picture and be left blank; so
/// would an image and what it held before [`Image::forget`]. A counter
/// shared by all of them rules both out, whichever renderer draws which.
/// It starts high to stay clear of the small numbers a host gives buffers
/// it names itself ([`FrameBuffer::kept_as`]): a host that names buffers
/// and also keeps an `Image` with one renderer keeps its names below that.
pub(crate) fn fresh_key() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1 << 32);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A game's picture, in memory the host owns.
pub struct Image {
    /// A pixel a word, so the bytes are aligned for an output that reads
    /// them as 32-bit pixels ([`Image::words`]).
    words: Vec<u32>,
    size: UVec2,
    order: PixelOrder,
    /// The name the renderer knows these pixels by; a new one whenever they
    /// stop being what it last drew into them.
    key: u64,
    last: LastFrame,
    /// The renderer that drew these pixels, if one has
    /// (`SoftRenderer::identity`).
    drawn_by: Option<u64>,
}

impl Image {
    /// An image with no picture yet, whose pixels will be in `order`.
    pub fn new(order: PixelOrder) -> Self {
        Self {
            words: Vec::new(),
            size: UVec2::ZERO,
            order,
            key: fresh_key(),
            last: LastFrame::Gone,
            drawn_by: None,
        }
    }

    /// An image holding `pixels`, for tests of what is done with one.
    #[cfg(test)]
    pub(crate) fn holding(order: PixelOrder, size: UVec2, pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), size.x as usize * size.y as usize * 4);
        let word = |pixel: &[u8]| u32::from_ne_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
        Self {
            words: pixels.chunks_exact(4).map(word).collect(),
            size,
            order,
            key: fresh_key(),
            last: LastFrame::Gone,
            drawn_by: None,
        }
    }

    /// The size to draw the picture at for an output of `output` pixels, and
    /// whether the engine's rules keep it between frames.
    ///
    /// The size is the one the GL hosts draw at: the part of the output the
    /// viewport covers under `RenderResolution::Output`, the logical size
    /// under `Logical`, the smaller of the two under `LogicalCapped`. A side
    /// longer than the renderer can draw (4096 pixels) is shortened to that,
    /// and the other with it, and the copy to the output scales it back.
    pub fn size_for(
        renderer: &Renderer,
        resolution: RenderResolution,
        output: UVec2,
    ) -> (UVec2, bool) {
        let viewport = renderer.viewport();
        let kept = viewport
            .offscreen_fit(resolution, renderer.required_frame_image(), output)
            .is_some();
        let size = viewport
            .offscreen_fit(resolution, engine_core::FrameImage::Kept, output)
            .map_or(viewport.size, |image| image.physical_output_size);
        (within_the_renderer(size), kept)
    }

    /// Draw the renderer's scene as a picture of `size` pixels. `kept` says
    /// the picture is one the engine's rules keep between frames
    /// ([`Image::size_for`]).
    ///
    /// Allocates only when `size` changes. A size the renderer cannot draw
    /// (a side of nothing, or longer than 4096 pixels) is an error that
    /// leaves the image as it was.
    pub fn draw(
        &mut self,
        soft: &mut SoftRenderer,
        renderer: &mut Renderer,
        size: UVec2,
        kept: bool,
    ) -> Result<FrameReport> {
        if size != self.size {
            // Before anything is given up or asked for: the size is the
            // caller's, and the memory for a wrong one may not exist.
            ensure!(
                (1..=MAX_SIDE).contains(&size.x) && (1..=MAX_SIDE).contains(&size.y),
                "a picture must be between 1 and {MAX_SIDE} pixels a side, not {}x{}",
                size.x,
                size.y
            );
            self.words.clear();
            self.words.resize(size.x as usize * size.y as usize, 0);
            self.size = size;
            self.forget();
        }
        // Another renderer than the one that drew these pixels knows
        // nothing of them, and the one that did would know them wrongly
        // when it next draws: they get a new name, so that no band is
        // taken as drawn. The picture itself is as real as before, whoever
        // drew it: a kept image still holds the last frame.
        if self
            .drawn_by
            .is_some_and(|renderer| renderer != soft.identity())
        {
            self.key = fresh_key();
        }
        self.drawn_by = Some(soft.identity());
        let last = match kept {
            true => self.last,
            false => LastFrame::Gone,
        };
        let stride = size.x as usize * 4;
        let (order, key) = (self.order, self.key);
        let mut frame = FrameBuffer::new(self.bytes_mut(), size.x, size.y, stride)?
            .in_order(order)
            .kept_as(key);
        let report = soft.render_image(renderer, &mut frame, last)?;
        self.last = match kept {
            true => LastFrame::InFrame,
            false => LastFrame::Gone,
        };
        Ok(report)
    }

    /// Treat the pixels as holding nothing: the next frame is drawn whole,
    /// from the clear colour. For a graphics reset the game asked for.
    pub fn forget(&mut self) {
        self.key = fresh_key();
        self.last = LastFrame::Gone;
    }

    pub fn size(&self) -> UVec2 {
        self.size
    }

    pub fn order(&self) -> PixelOrder {
        self.order
    }

    /// The picture's bytes, rows packed, four a pixel in [`Image::order`].
    pub fn pixels(&self) -> &[u8] {
        // SAFETY: a `u32` is four initialised bytes with no padding, and
        // `u8` has no alignment to meet; the length is the same memory.
        unsafe { std::slice::from_raw_parts(self.words.as_ptr().cast(), self.words.len() * 4) }
    }

    /// The same memory a pixel a word. For an image in `PixelOrder::Bgra`
    /// on a little-endian processor a word is `0xAARRGGBB`: what libretro
    /// calls XRGB8888, which ignores the top byte.
    pub fn words(&self) -> &[u32] {
        &self.words
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as `pixels`, and any four bytes are a valid `u32`; the
        // exclusive borrow of `self` covers the view.
        unsafe {
            std::slice::from_raw_parts_mut(self.words.as_mut_ptr().cast(), self.words.len() * 4)
        }
    }
}

/// `size`, shortened in proportion until neither side passes what the
/// renderer draws.
fn within_the_renderer(size: UVec2) -> UVec2 {
    let longest = size.x.max(size.y);
    if longest <= MAX_SIDE {
        return size.max(UVec2::ONE);
    }
    let shorten =
        |side: u32| ((side as u64 * MAX_SIDE as u64 + longest as u64 / 2) / longest as u64) as u32;
    UVec2::new(shorten(size.x), shorten(size.y)).max(UVec2::ONE)
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
