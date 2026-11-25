//! Which texel of a mesh's part of a texture a coordinate shows: rounded
//! down, as GL's nearest sampling does, then brought inside the part by
//! repeating it or by staying at its edge.

use super::STEPPED_BELOW;
use crate::source::{Fixed, FIXED_SHIFT};

/// The part of a texture a mesh draws, in texels, and what a coordinate
/// outside it shows along each axis: the part again (`true`) or its edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sampling {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub repeats: (bool, bool),
}

impl Sampling {
    /// `part` is `(x, y, width, height)` in texture coordinates, of a texture
    /// of `size` texels. `None` when it is empty or not inside the texture.
    pub(crate) fn new(
        part: (f32, f32, f32, f32),
        size: (u32, u32),
        repeats: (bool, bool),
    ) -> Option<Self> {
        let texels = |value: f32, size: u32| (value as f64 * size as f64).round();
        let (x, y) = (texels(part.0, size.0), texels(part.1, size.1));
        let (width, height) = (texels(part.2, size.0), texels(part.3, size.1));
        let inside = x >= 0.0
            && y >= 0.0
            && width >= 1.0
            && height >= 1.0
            && x + width <= size.0 as f64
            && y + height <= size.1 as f64;
        inside.then_some(Self {
            x: x as u32,
            y: y as u32,
            width: width as u32,
            height: height as u32,
            repeats,
        })
    }

    /// The part's size as fixed-point coordinates.
    pub(crate) fn limits(&self) -> (Fixed, Fixed) {
        (
            (self.width as Fixed) << FIXED_SHIFT,
            (self.height as Fixed) << FIXED_SHIFT,
        )
    }

    /// The column of the part a coordinate along it shows, and the row.
    pub(crate) fn column(&self, value: f64) -> usize {
        wrapped(value, self.width, self.repeats.0)
    }

    pub(crate) fn row(&self, value: f64) -> usize {
        wrapped(value, self.height, self.repeats.1)
    }
}

/// The texel of `size` a coordinate shows: rounded down, then brought inside
/// by repeating or by staying at the edge.
fn wrapped(mut value: f64, size: u32, repeats: bool) -> usize {
    if repeats && value.abs() >= STEPPED_BELOW {
        // Before it is narrowed: a 32-bit integer would saturate, and every
        // texel past that would be the last one.
        value -= (value / size as f64).floor() * size as f64;
    }
    // Saturating; a value that is not a number is texel 0.
    let truncated = value as i32;
    let whole = truncated.saturating_sub((truncated as f64 > value) as i32);
    match repeats {
        true => whole.rem_euclid(size as i32) as usize,
        false => whole.clamp(0, size as i32 - 1) as usize,
    }
}
