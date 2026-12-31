//! The texels of a texture, held in memory or made when a host asks for them.
//!
//! A host that draws on the GPU needs a texture's texels to upload them, and
//! again when the GPU's copy is gone: the texture budget took it, or the
//! graphics context was lost. The renderer also cuts tiles and repeating copies
//! from them. Keeping them in memory in between holds every picture twice. A
//! game that can make a picture's texels again, by decoding its file once more,
//! says how with `ImageData::made_again_by`, and the renderer then holds only
//! that (`PixelSource`): the first use takes the texels the image was created
//! with, and later ones ask for them.
//!
//! A host that draws on the CPU reads texels every frame, so its images keep
//! them whatever the game gives (`RendererBackendCaps::uploads_textures`).
//!
//! An opaque grey picture is held, and uploaded, at one byte per texel where
//! the GPU can draw it so (`grey_texels.rs`). Only the host's upload sees that
//! (`TexturePixels::read_for_upload`): `read` gives RGBA8 to everyone else.

use std::fmt;
use std::ops::Deref;
use std::sync::{Arc, Mutex, PoisonError};

use crate::grey_texels::{is_opaque_grey, one_byte_each, reduce_to_one_byte_each, rgba8};

/// Makes a texture's texels again: the same bytes each time, or `None` when
/// it can't.
#[derive(Clone)]
pub struct PixelSource(Arc<dyn Fn() -> Option<Vec<u8>> + Send + Sync>);

impl PixelSource {
    pub fn new(make: impl Fn() -> Option<Vec<u8>> + Send + Sync + 'static) -> Self {
        Self(Arc::new(make))
    }
}

impl fmt::Debug for PixelSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PixelSource").finish_non_exhaustive()
    }
}

/// Two sources are equal when they are clones of one.
impl PartialEq for PixelSource {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for PixelSource {}

/// A texture's texels, which cloning shares.
#[derive(Debug, Clone)]
pub struct TexturePixels {
    kept: Kept,
    /// They are an opaque grey picture's, whose texture takes one byte per
    /// texel. What is in memory is so too; what a source makes is RGBA8.
    grey: bool,
}

#[derive(Debug, Clone)]
enum Kept {
    InMemory(Arc<[u8]>),
    MadeAgain(Arc<MadeAgain>),
}

#[derive(Debug)]
struct MadeAgain {
    /// How many bytes the source makes.
    len: usize,
    /// The texels the image was created with, until something reads them.
    first: Mutex<Option<Arc<[u8]>>>,
    source: PixelSource,
}

impl TexturePixels {
    /// `pixels` for the first read, and what `source` makes for later ones.
    pub(crate) fn made_again(pixels: Arc<[u8]>, source: PixelSource) -> Self {
        Self::new(pixels, Some(source), false)
    }

    /// An opaque grey picture's, from its RGBA8 `pixels` and what makes those
    /// again if the game said.
    pub(crate) fn opaque_grey(pixels: &[u8], source: Option<PixelSource>) -> Self {
        Self::new(one_byte_each(pixels), source, true)
    }

    fn new(first: Arc<[u8]>, source: Option<PixelSource>, grey: bool) -> Self {
        let kept = match source {
            Some(source) => Kept::MadeAgain(Arc::new(MadeAgain {
                len: first.len() * if grey { 4 } else { 1 },
                first: Mutex::new(Some(first)),
                source,
            })),
            None => Kept::InMemory(first),
        };
        Self { kept, grey }
    }

    /// Whether a texture of them takes one byte per texel, being an opaque
    /// grey picture's (`RendererBackendCaps::grey_textures`).
    pub fn is_grey(&self) -> bool {
        self.grey
    }

    /// How many bytes a texture of them takes, without making them.
    pub fn len(&self) -> usize {
        match &self.kept {
            Kept::InMemory(pixels) => pixels.len(),
            Kept::MadeAgain(made) if self.grey => made.len / 4,
            Kept::MadeAgain(made) => made.len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `none` in place of the texels, for a texture that stays on the GPU and
    /// still says what it takes there (`is_grey`).
    pub fn let_go(&self, none: Arc<[u8]>) -> Self {
        Self {
            kept: Kept::InMemory(none),
            grey: self.grey,
        }
    }

    /// The texels as `read` gives them, when they are in memory so; `None`
    /// when reading them takes making them. Always there on a host that draws
    /// on the CPU.
    pub fn in_memory(&self) -> Option<&[u8]> {
        match &self.kept {
            Kept::InMemory(pixels) if !self.grey => Some(pixels),
            Kept::InMemory(_) | Kept::MadeAgain(_) => None,
        }
    }

    /// The same texels, in memory from now on: made now if they aren't. For a
    /// host that needs them many times over, such as for one step of a fade
    /// after another, to hold for that long.
    pub fn kept_in_memory(&self) -> Self {
        match self.in_memory() {
            Some(_) => self.clone(),
            None => self.read().into_arc().into(),
        }
    }

    /// The texels, made if they aren't in memory, which can take as long as
    /// decoding a picture: read them only to upload or copy them, and let
    /// them go after. A source that makes none, or the wrong number of
    /// bytes, gives transparent ones and a warning. An image's are RGBA8,
    /// however its texture holds them.
    pub fn read(&self) -> ReadPixels {
        let texels = self.read_for_upload();
        if texels.is_grey() {
            return ReadPixels {
                texels: Read::Made(rgba8(&texels)),
                grey: false,
            };
        }
        texels
    }

    /// The texels as the host uploads them, which is as `read` gives them
    /// but for an opaque grey picture's (`is_grey`): those are one byte each,
    /// unless its source didn't make them again. They are transparent then,
    /// which one byte can't say, and `ReadPixels::is_grey` is false.
    pub fn read_for_upload(&self) -> ReadPixels {
        let made = match &self.kept {
            Kept::InMemory(pixels) => {
                return ReadPixels {
                    texels: Read::Shared(pixels.clone()),
                    grey: self.grey,
                }
            }
            Kept::MadeAgain(made) => made,
        };
        let first = made
            .first
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(first) = first {
            return ReadPixels {
                texels: Read::Shared(first),
                grey: self.grey,
            };
        }
        // A grey picture is looked at again: a texture of one byte per texel
        // can't hold what a source makes that breaks its promise.
        let again = (made.source.0)()
            .filter(|pixels| pixels.len() == made.len)
            .filter(|pixels| !self.grey || is_opaque_grey(pixels));
        let Some(mut again) = again else {
            log::warn!(
                "an image's {} bytes could not be made again; it is transparent",
                made.len
            );
            return ReadPixels {
                texels: Read::Made(vec![0; made.len]),
                grey: false,
            };
        };
        if self.grey {
            reduce_to_one_byte_each(&mut again);
        }
        ReadPixels {
            texels: Read::Made(again),
            grey: self.grey,
        }
    }
}

impl From<Arc<[u8]>> for TexturePixels {
    fn from(pixels: Arc<[u8]>) -> Self {
        Self::new(pixels, None, false)
    }
}

impl From<Vec<u8>> for TexturePixels {
    fn from(pixels: Vec<u8>) -> Self {
        Arc::<[u8]>::from(pixels).into()
    }
}

/// Equal when they are the same bytes in memory, or the same texels made
/// again; comparing makes none.
impl PartialEq for TexturePixels {
    fn eq(&self, other: &Self) -> bool {
        self.grey == other.grey
            && match (&self.kept, &other.kept) {
                (Kept::InMemory(a), Kept::InMemory(b)) => a == b,
                (Kept::MadeAgain(a), Kept::MadeAgain(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

impl Eq for TexturePixels {}

/// Texels read from `TexturePixels`, freed with it unless they stay in
/// memory anyway.
#[derive(Debug, Clone)]
pub struct ReadPixels {
    texels: Read,
    grey: bool,
}

#[derive(Debug, Clone)]
enum Read {
    Shared(Arc<[u8]>),
    Made(Vec<u8>),
}

impl ReadPixels {
    /// Whether they are an opaque grey picture's at one byte per texel, which
    /// only `TexturePixels::read_for_upload` gives.
    pub fn is_grey(&self) -> bool {
        self.grey
    }

    pub(crate) fn into_arc(self) -> Arc<[u8]> {
        match self.texels {
            Read::Shared(pixels) => pixels,
            Read::Made(pixels) => pixels.into(),
        }
    }
}

impl Deref for ReadPixels {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match &self.texels {
            Read::Shared(pixels) => pixels,
            Read::Made(pixels) => pixels,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn the_first_read_gives_the_first_texels_and_later_ones_make_them() {
        let made = Arc::new(AtomicUsize::new(0));
        let count = made.clone();
        let first: Arc<[u8]> = Arc::from([1, 2, 3, 4]);
        let held = Arc::downgrade(&first);
        let pixels = TexturePixels::made_again(
            first,
            PixelSource::new(move || {
                count.fetch_add(1, Ordering::Relaxed);
                Some(vec![1, 2, 3, 4])
            }),
        );
        assert_eq!((pixels.len(), pixels.in_memory()), (4, None));
        assert_eq!(&*pixels.clone().read(), [1, 2, 3, 4]);
        assert_eq!(made.load(Ordering::Relaxed), 0);
        assert!(held.upgrade().is_none(), "the first texels are let go");
        assert_eq!(&*pixels.read(), [1, 2, 3, 4]);
        assert_eq!(&*pixels.read(), [1, 2, 3, 4]);
        assert_eq!(made.load(Ordering::Relaxed), 2);
        let kept = pixels.kept_in_memory();
        assert_eq!(made.load(Ordering::Relaxed), 3);
        assert_eq!(&*kept.read(), [1, 2, 3, 4]);
        assert_eq!(kept.in_memory(), Some(&[1, 2, 3, 4][..]));
        assert_eq!(made.load(Ordering::Relaxed), 3, "kept texels are not made");
    }

    #[test]
    fn texels_that_cannot_be_made_again_are_transparent() {
        for source in [
            PixelSource::new(|| None),
            PixelSource::new(|| Some(vec![9; 3])),
        ] {
            let pixels = TexturePixels::made_again(Arc::from([7; 4]), source);
            pixels.read();
            assert_eq!(&*pixels.read(), [0; 4]);
        }
    }
}
