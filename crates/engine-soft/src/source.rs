//! Where a draw's texels come from, and copying a run of them into a row.
//!
//! The engine keeps every texture as CPU data (`RenderTexture` snapshots), so
//! this backend reads them in place: nothing is uploaded or copied ahead of a
//! draw. Indexed images stay 8-bit and are looked up through their palette row
//! here, texel by texel (ADR 0030). Sampling is nearest; `TextureFilter::Linear`
//! is not implemented yet and draws as nearest.

use engine_core::RenderTexture;

use crate::quad::Source;

/// Fixed-point texel coordinate: 32 integer bits, 32 fractional. A step is
/// two instructions on a 32-bit processor (add, add with carry) and the texel
/// number is the high word, so this costs what 16.16 did.
pub(crate) type Fixed = i64;
pub(crate) const FIXED_SHIFT: u32 = 32;
pub(crate) const FIXED_ONE: Fixed = 1 << FIXED_SHIFT;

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
        palette: &'a [[u8; 4]; 256],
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
            RenderTexture::Image { snapshot, .. } => rgba(
                snapshot.pixels.in_memory()?,
                snapshot.width,
                snapshot.height,
            ),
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
                let (entries, _) = palette.pixels.get(row..row + 1024)?.as_chunks::<4>();
                let palette: &[[u8; 4]; 256] = entries.try_into().ok()?;
                let texels = indices.indices.in_memory()?;
                (texels.len() >= indices.width as usize * indices.height as usize).then_some(
                    Self::Indexed {
                        indices: texels,
                        width: indices.width,
                        height: indices.height,
                        palette,
                    },
                )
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

    /// The texel at `at`, counted along the texture's rows, as four bytes;
    /// an indexed texture's is looked up.
    pub(crate) fn texel(self, at: usize) -> [u8; 4] {
        match self {
            Self::Rgba { pixels, .. } => pixels.as_chunks::<4>().0[at],
            Self::Indexed {
                indices, palette, ..
            } => palette[indices[at] as usize],
        }
    }

    /// The palette index at `at` of an indexed texture; 0 of any other.
    pub(crate) fn index(self, at: usize) -> u8 {
        match self {
            Self::Indexed { indices, .. } => indices[at],
            Self::Rgba { .. } => 0,
        }
    }

    /// The palette of an indexed texture.
    pub(crate) fn palette(self) -> Option<&'a [[u8; 4]; 256]> {
        match self {
            Self::Indexed { palette, .. } => Some(palette),
            Self::Rgba { .. } => None,
        }
    }

    /// The `count` palette indices starting at `(x, y)`, left to right, of an
    /// indexed texture.
    pub(crate) fn index_row(self, x: usize, y: usize, count: usize) -> Option<&'a [u8]> {
        match self {
            Self::Indexed { indices, width, .. } => {
                let start = y * width as usize + x;
                indices.get(start..start + count)
            }
            Self::Rgba { .. } => None,
        }
    }

    /// `fetch` for the palette indices of an indexed texture, one byte a
    /// pixel: the same texels, not yet looked up. `clamp_to` is the source
    /// rectangle of a span that is not `inside` (see `fetch_clamped`).
    #[inline(never)]
    pub(crate) fn gather(
        self,
        out: &mut [u8],
        (mut u, mut v): (Fixed, Fixed),
        (du, dv): (Fixed, Fixed),
        clamp_to: Option<Source>,
    ) {
        let Self::Indexed { indices, width, .. } = self else {
            return;
        };
        let width = width as usize;
        let column = |u: Fixed| (u >> FIXED_SHIFT) as usize;
        match clamp_to {
            Some(source) => {
                let clamp = |value: Fixed, low: u32, count: u32| {
                    (value >> FIXED_SHIFT).clamp(low as i64, low as i64 + count as i64 - 1) as usize
                };
                for index in out {
                    let x = clamp(u, source.x, source.width);
                    let y = clamp(v, source.y, source.height);
                    *index = indices[y * width + x];
                    u = u.saturating_add(du);
                    v = v.saturating_add(dv);
                }
            }
            None if dv == 0 => {
                let start = column(v) * width;
                let row = &indices[start..start + width];
                for index in out {
                    *index = row[column(u)];
                    u = u.wrapping_add(du);
                }
            }
            None => {
                for index in out {
                    *index = indices[column(v) * width + column(u)];
                    u = u.wrapping_add(du);
                    v = v.wrapping_add(dv);
                }
            }
        }
    }

    /// Copy one texel per output pixel into `out`, starting at the fixed-point
    /// texel `(u, v)` and stepping `(du, dv)` per pixel.
    ///
    /// The caller guarantees that every texel read is inside the texture: the
    /// first and the last are, and the path between them is a straight line
    /// (`Span::inside`). Breaking that panics; it reads nothing out of bounds.
    #[inline(never)]
    pub(crate) fn fetch(self, out: &mut [u8], mut u: Fixed, mut v: Fixed, du: Fixed, dv: Fixed) {
        let (out, _) = out.as_chunks_mut::<4>();
        let column = |u: Fixed| (u >> FIXED_SHIFT) as usize;
        match self {
            // One texture row, which is every upright quad: the row is found
            // once, and a texel is one bounds check and one word.
            Self::Rgba { pixels, width, .. } if dv == 0 => {
                let start = column(v) * width as usize * 4;
                let (row, _) = pixels[start..start + width as usize * 4].as_chunks::<4>();
                for texel in out {
                    *texel = row[column(u)];
                    u = u.wrapping_add(du);
                }
            }
            Self::Rgba { pixels, width, .. } => {
                let (texels, _) = pixels.as_chunks::<4>();
                let width = width as usize;
                for texel in out {
                    *texel = texels[column(v) * width + column(u)];
                    u = u.wrapping_add(du);
                    v = v.wrapping_add(dv);
                }
            }
            Self::Indexed {
                indices,
                width,
                palette,
                ..
            } if dv == 0 => {
                let start = column(v) * width as usize;
                let row = &indices[start..start + width as usize];
                for texel in out {
                    *texel = palette[row[column(u)] as usize];
                    u = u.wrapping_add(du);
                }
            }
            Self::Indexed {
                indices,
                width,
                palette,
                ..
            } => {
                let width = width as usize;
                for texel in out {
                    *texel = palette[indices[column(v) * width + column(u)] as usize];
                    u = u.wrapping_add(du);
                    v = v.wrapping_add(dv);
                }
            }
        }
    }

    /// `fetch` for a span that is not `inside`: each texel is clamped to
    /// `source`, which the caller has checked is inside the texture. Slower,
    /// and rare: a span whose end texel rounds to just outside the source.
    #[inline(never)]
    pub(crate) fn fetch_clamped(
        self,
        out: &mut [u8],
        (mut u, mut v): (Fixed, Fixed),
        (du, dv): (Fixed, Fixed),
        source: Source,
    ) {
        let (out, _) = out.as_chunks_mut::<4>();
        let (width, _) = self.size();
        let clamp = |value: Fixed, low: u32, count: u32| {
            (value >> FIXED_SHIFT).clamp(low as i64, low as i64 + count as i64 - 1) as usize
        };
        for texel in out {
            let x = clamp(u, source.x, source.width);
            let y = clamp(v, source.y, source.height);
            let at = y * width as usize + x;
            *texel = match self {
                Self::Rgba { pixels, .. } => pixels.as_chunks::<4>().0[at],
                Self::Indexed {
                    indices, palette, ..
                } => palette[indices[at] as usize],
            };
            u = u.saturating_add(du);
            v = v.saturating_add(dv);
        }
    }
}
