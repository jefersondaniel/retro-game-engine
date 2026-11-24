//! Fingerprints of what a frame draws, so bands that did not change can be
//! left alone.
//!
//! A band's pixels are a function of the quads that touch it, in order, and of
//! the colour it starts from. So if all of that is the same as when the band
//! was last drawn into a buffer, the buffer already holds the band, and
//! erasing, blending and writing it again is wasted work: in most 2D frames
//! that is most of the screen (a still background, a HUD, the sky).
//!
//! A quad's fingerprint is a 64-bit hash of everything that reaches its pixels:
//! where it is, which texels it reads, the texture's identity and revision
//! (ADR 0045: a texture's revision changes whenever its pixels do), its colour,
//! colour transform, blend mode and clip. A band's signature folds the
//! fingerprints of its quads in draw order.
//!
//! Two different bands could in principle hash alike, and a changed band would
//! then be skipped for a frame. With 64 bits and a few hundred comparisons a
//! frame, that is one wrong band in tens of millions of years of play; the
//! alternative, keeping every band's full description, costs memory and a
//! comparison pass for no visible gain.

use std::hash::{Hash, Hasher};

use engine_core::{Color, ColorTransform, RenderMesh, RenderQuad, RenderTexture};

/// A fast 64-bit hash: rotate, xor, multiply a word at a time. The inputs
/// here are short runs of machine words, where it is a few instructions each.
#[derive(Clone, Copy)]
pub(crate) struct Fold(u64);

impl Fold {
    const MULTIPLIER: u64 = 0x517c_c1b7_2722_0a95;

    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn word(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(Self::MULTIPLIER);
    }

    fn float(&mut self, value: f32) {
        self.word(value.to_bits() as u64);
    }

    /// The hash, with its high bits mixed down: the multiply leaves the low
    /// bits of the last word weakly spread.
    pub(crate) fn value(self) -> u64 {
        let mixed = self.0 ^ (self.0 >> 32);
        mixed.wrapping_mul(Self::MULTIPLIER) ^ (mixed >> 29)
    }
}

impl Hasher for Fold {
    fn finish(&self) -> u64 {
        self.value()
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.word(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.word(value as u64);
    }

    fn write_u32(&mut self, value: u32) {
        self.word(value as u64);
    }

    fn write_i32(&mut self, value: i32) {
        self.word(value as u32 as u64);
    }

    fn write_u64(&mut self, value: u64) {
        self.word(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.word(value as u64);
    }
}

/// Everything about `quad` that decides the pixels it draws.
pub(crate) fn of_quad(quad: &RenderQuad) -> u64 {
    let mut fold = Fold::new(0);
    texture(&mut fold, &quad.texture);
    let from = quad.source_rect;
    fold.word(from.x as u64 | (from.y as u64) << 32);
    fold.word(from.width as u64 | (from.height as u64) << 32);
    for corner in quad.positions {
        fold.float(corner.x);
        fold.float(corner.y);
    }
    colour(&mut fold, quad.color_mod, quad.color_transform);
    quad.state.hash(&mut fold);
    fold.value()
}

/// Everything about `mesh` that decides the pixels it draws. Its triangles
/// are stood for by the geometry's revision (`MeshGeometry::revision`), so
/// this costs the same whatever their number.
pub(crate) fn of_mesh(mesh: &RenderMesh) -> u64 {
    let mut fold = Fold::new(5);
    texture(&mut fold, &mesh.texture);
    fold.word(mesh.wrap.horizontal as u64 | (mesh.wrap.vertical as u64) << 8);
    let transform = mesh.transform;
    for value in [
        transform.m11,
        transform.m12,
        transform.m21,
        transform.m22,
        transform.tx,
        transform.ty,
    ] {
        fold.float(value);
    }
    for part in [mesh.uv_rect, mesh.repeat_rect] {
        for value in [part.x, part.y, part.width, part.height] {
            fold.float(value);
        }
    }
    colour(&mut fold, mesh.color_mod, mesh.color_transform);
    mesh.state.hash(&mut fold);
    fold.word(mesh.geometry.revision());
    fold.value()
}

/// The fingerprint of one triangle of a mesh whose fingerprint is `mesh`:
/// the triangle `number` of its indices.
pub(crate) fn of_part(mesh: u64, number: usize) -> u64 {
    let mut fold = Fold::new(mesh);
    fold.word(number as u64);
    fold.value()
}

fn texture(fold: &mut Fold, texture: &RenderTexture) {
    match texture {
        RenderTexture::Image {
            snapshot,
            filter,
            alpha,
        } => {
            fold.word(1);
            fold.word(snapshot.id);
            fold.word(snapshot.revision);
            fold.word(*filter as u64 | (*alpha as u64) << 8);
        }
        RenderTexture::Indexed {
            indices,
            palette,
            palette_row,
        } => {
            fold.word(2);
            fold.word(indices.id);
            fold.word(indices.revision);
            fold.word(palette.id);
            fold.word(palette.revision);
            fold.word(*palette_row as u64);
        }
        RenderTexture::GlyphAtlas { page, filter } => {
            fold.word(3);
            fold.word(page.id);
            fold.word(page.version);
            fold.word(*filter as u64);
        }
        RenderTexture::BitmapFontPage {
            page,
            filter,
            alpha,
        } => {
            fold.word(4);
            fold.word(page.font_id);
            fold.word(page.page_id as u64);
            fold.word(page.revision);
            fold.word(*filter as u64 | (*alpha as u64) << 8);
        }
    }
}

fn colour(fold: &mut Fold, tint: Color, transform: ColorTransform) {
    for value in [tint.r, tint.g, tint.b, tint.a] {
        fold.float(value);
    }
    let (add, weights) = (transform.add_color(), transform.grayscale_weights());
    for value in [
        add.r,
        add.g,
        add.b,
        transform.desaturate_amount(),
        weights.red(),
        weights.green(),
        weights.blue(),
    ] {
        fold.float(value);
    }
    fold.word(transform.is_inverted() as u64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_another_order_hash_differently() {
        let hash = |words: &[u64]| {
            let mut fold = Fold::new(7);
            words.iter().for_each(|&word| fold.word(word));
            fold.value()
        };
        assert_ne!(hash(&[1, 2]), hash(&[2, 1]));
        assert_ne!(hash(&[1]), hash(&[1, 0]));
        assert_ne!(hash(&[0]), hash(&[]));
        assert_eq!(hash(&[5, 9]), hash(&[5, 9]));
    }

    /// Small changes spread over the whole word, low bits included.
    #[test]
    fn neighbouring_values_differ_in_many_bits() {
        let hash = |word: u64| {
            let mut fold = Fold::new(0);
            fold.word(word);
            fold.value()
        };
        for value in 0..200u64 {
            let changed = (hash(value) ^ hash(value + 1)).count_ones();
            assert!((12..=52).contains(&changed), "{value}: {changed} bits");
        }
    }
}
