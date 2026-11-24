//! Where a draw's texels come from, and copying a run of them into a row.
//!
//! The engine keeps every texture as CPU data (`RenderTexture` snapshots), so
//! this backend reads them in place: nothing is uploaded or copied ahead of a
//! draw. Indexed images stay 8-bit and are looked up through their palette row
//! here, texel by texel (ADR 0030). Sampling is nearest; `TextureFilter::Linear`
//! is not implemented yet and draws as nearest.

use engine_core::RenderTexture;

/// Fixed-point texel coordinate: 16 integer bits, 16 fractional.
pub(crate) const FIXED_ONE: i32 = 1 << 16;

/// One texture's pixels, borrowed for a draw.
#[derive(Clone, Copy)]
pub(crate) enum Texels<'a> {
    /// Four bytes a texel: R, G, B, A.
    Rgba {
        pixels: &'a [u8],
        width: u32,
        height: u32,
    },
    /// One index byte a texel, coloured by 256 straight-alpha RGBA entries.
    Indexed {
        indices: &'a [u8],
        width: u32,
        height: u32,
        palette_row: &'a [u8],
    },
}

impl<'a> Texels<'a> {
    /// `None` when the snapshot does not hold the pixels its size promises.
    pub(crate) fn of(texture: &'a RenderTexture) -> Option<Self> {
        let rgba = |pixels: &'a [u8], width: u32, height: u32| {
            (pixels.len() >= width as usize * height as usize * 4).then_some(Self::Rgba {
                pixels,
                width,
                height,
            })
        };
        match texture {
            RenderTexture::Image { snapshot, .. } => {
                rgba(&snapshot.pixels, snapshot.width, snapshot.height)
            }
            RenderTexture::GlyphAtlas { page, .. } => rgba(&page.pixels, page.width, page.height),
            RenderTexture::BitmapFontPage { page, .. } => {
                rgba(&page.pixels, page.width, page.height)
            }
            RenderTexture::Indexed {
                indices,
                palette,
                palette_row,
            } => {
                let row = *palette_row as usize * 1024;
                let palette_row = palette.pixels.get(row..row + 1024)?;
                (indices.indices.len() >= indices.width as usize * indices.height as usize)
                    .then_some(Self::Indexed {
                        indices: &indices.indices,
                        width: indices.width,
                        height: indices.height,
                        palette_row,
                    })
            }
        }
    }

    pub(crate) fn size(self) -> (u32, u32) {
        match self {
            Self::Rgba { width, height, .. } | Self::Indexed { width, height, .. } => {
                (width, height)
            }
        }
    }

    /// The `count` RGBA texels starting at `(x, y)`, left to right, when they
    /// can be read where they are.
    pub(crate) fn row(self, x: usize, y: usize, count: usize) -> Option<&'a [u8]> {
        match self {
            Self::Rgba { pixels, width, .. } => {
                let start = (y * width as usize + x) * 4;
                pixels.get(start..start + count * 4)
            }
            Self::Indexed { .. } => None,
        }
    }

    /// Copy one texel per output pixel into `out`, starting at the fixed-point
    /// texel `(u, v)` and stepping `(du, dv)` per pixel.
    ///
    /// The caller guarantees that every texel read is inside the texture: the
    /// first and the last are, and the path between them is a straight line.
    #[inline(never)]
    pub(crate) fn fetch(self, out: &mut [u8], mut u: i32, mut v: i32, du: i32, dv: i32) {
        match self {
            Self::Rgba { pixels, width, .. } => {
                let width = width as usize;
                for texel in out.chunks_exact_mut(4) {
                    let start = ((v >> 16) as usize * width + (u >> 16) as usize) * 4;
                    texel.copy_from_slice(&pixels[start..start + 4]);
                    u += du;
                    v += dv;
                }
            }
            Self::Indexed {
                indices,
                width,
                palette_row,
                ..
            } => {
                let width = width as usize;
                for texel in out.chunks_exact_mut(4) {
                    let index = indices[(v >> 16) as usize * width + (u >> 16) as usize] as usize;
                    texel.copy_from_slice(&palette_row[index * 4..index * 4 + 4]);
                    u += du;
                    v += dv;
                }
            }
        }
    }
}
