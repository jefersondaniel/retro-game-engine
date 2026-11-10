//! CPU image shrinking for `ImageData::shrunk_to_fit` and
//! `IndexedImageData::shrunk_to_fit`.
//!
//! The engine never shrinks images on its own: a game calls these helpers
//! when it decides an image must fit a size, typically
//! `Renderer::max_texture_size` for an image a mesh draws. They run once per
//! image, off the per-frame path, so clarity wins over speed here.
//!
//! `Average` is an area-weighted box filter over premultiplied alpha, so
//! transparent pixels do not darken the edges of what they surround. Straight
//! pixels are weighted by their alpha on the way in and divided by it on the
//! way out; premultiplied ones (`AlphaMode::Premultiplied`) already are, and
//! stay premultiplied.
//! `Nearest` copies one source pixel per output pixel and is the only option
//! for palette indices, which cannot be averaged.

use crate::image::AlphaMode;

/// The largest size with the same aspect ratio whose longer side is at most
/// `max_side`. Sizes that already fit are returned unchanged.
pub(crate) fn fitted_size(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    if width <= max_side && height <= max_side {
        return (width, height);
    }
    let scale_side = |side: u32, long: u32| -> u32 {
        let scaled =
            (u64::from(side) * u64::from(max_side) + u64::from(long) / 2) / u64::from(long);
        (scaled as u32).clamp(1, max_side)
    };
    if width >= height {
        (max_side, scale_side(height, width))
    } else {
        (scale_side(width, height), max_side)
    }
}

/// Source pixels covering one output pixel along one axis, with how much of
/// each one the output pixel covers.
struct Span {
    first: usize,
    weights: Vec<f32>,
    total: f32,
}

fn spans(source: u32, target: u32) -> Vec<Span> {
    let ratio = f64::from(source) / f64::from(target);
    (0..target)
        .map(|index| {
            let start = f64::from(index) * ratio;
            let end = f64::from(index + 1) * ratio;
            let first = start.floor() as usize;
            let last = (end.ceil() as usize).min(source as usize);
            let weights: Vec<f32> = (first..last)
                .map(|pixel| {
                    let low = start.max(pixel as f64);
                    let high = end.min(pixel as f64 + 1.0);
                    (high - low).max(0.0) as f32
                })
                .collect();
            let total = weights.iter().sum();
            Span {
                first,
                weights,
                total,
            }
        })
        .collect()
}

/// Shrink RGBA8 pixels by averaging the area each output pixel covers.
pub(crate) fn average_rgba8(
    pixels: &[u8],
    (width, height): (u32, u32),
    (target_width, target_height): (u32, u32),
    alpha_mode: AlphaMode,
) -> Vec<u8> {
    let premultiplied = alpha_mode == AlphaMode::Premultiplied;
    let columns = spans(width, target_width);
    let rows = spans(height, target_height);
    let row_bytes = width as usize * 4;
    let mut out = vec![0u8; target_width as usize * target_height as usize * 4];
    // Per output row: premultiplied color sums and alpha sums, weighted.
    let mut sums = vec![[0.0f32; 4]; target_width as usize];
    for (out_row, row_span) in out.chunks_exact_mut(target_width as usize * 4).zip(&rows) {
        sums.fill([0.0; 4]);
        for (offset, &row_weight) in row_span.weights.iter().enumerate() {
            let start = (row_span.first + offset) * row_bytes;
            let source_row = &pixels[start..start + row_bytes];
            for (sum, column) in sums.iter_mut().zip(&columns) {
                for (offset, &column_weight) in column.weights.iter().enumerate() {
                    let pixel = &source_row[(column.first + offset) * 4..][..4];
                    let alpha = f32::from(pixel[3]) * column_weight * row_weight;
                    // Premultiplied colors already carry their alpha.
                    let color_weight = if premultiplied {
                        column_weight * row_weight
                    } else {
                        alpha
                    };
                    sum[0] += f32::from(pixel[0]) * color_weight;
                    sum[1] += f32::from(pixel[1]) * color_weight;
                    sum[2] += f32::from(pixel[2]) * color_weight;
                    sum[3] += alpha;
                }
            }
        }
        for ((pixel, sum), column) in out_row.chunks_exact_mut(4).zip(&sums).zip(&columns) {
            let alpha_sum = sum[3];
            let area = column.total * row_span.total;
            if premultiplied {
                for channel in 0..3 {
                    pixel[channel] = to_byte(sum[channel] / area);
                }
            } else if alpha_sum > 0.0 {
                for channel in 0..3 {
                    pixel[channel] = to_byte(sum[channel] / alpha_sum);
                }
            }
            pixel[3] = to_byte(alpha_sum / area);
        }
    }
    out
}

/// Shrink pixels of `bytes_per_pixel` bytes by copying the source pixel at
/// the center of each output pixel.
pub(crate) fn nearest(
    pixels: &[u8],
    bytes_per_pixel: usize,
    (width, height): (u32, u32),
    (target_width, target_height): (u32, u32),
) -> Vec<u8> {
    let center = |index: u32, source: u32, target: u32| -> usize {
        ((u64::from(index) * 2 + 1) * u64::from(source) / (u64::from(target) * 2)) as usize
    };
    let mut out =
        Vec::with_capacity(target_width as usize * target_height as usize * bytes_per_pixel);
    for y in 0..target_height {
        let row = center(y, height, target_height) * width as usize;
        for x in 0..target_width {
            let start = (row + center(x, width, target_width)) * bytes_per_pixel;
            out.extend_from_slice(&pixels[start..start + bytes_per_pixel]);
        }
    }
    out
}

fn to_byte(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImageData, IndexedImageData, ShrinkFilter};

    #[test]
    fn fitted_size_keeps_aspect_and_leaves_fitting_sizes_alone() {
        assert_eq!(fitted_size(8192, 2048, 4096), (4096, 1024));
        assert_eq!(fitted_size(1000, 3000, 300), (100, 300));
        assert_eq!(fitted_size(5000, 1, 100), (100, 1));
        assert_eq!(fitted_size(64, 32, 64), (64, 32));
    }

    #[test]
    fn average_blends_covered_pixels() -> crate::Result<()> {
        let data = ImageData::rgba8(
            2,
            2,
            [
                [255, 0, 0, 255],
                [0, 0, 255, 255],
                [255, 0, 0, 255],
                [0, 0, 255, 255],
            ]
            .concat(),
        )?;
        let shrunk = data.shrunk_to_fit(1, ShrinkFilter::Average)?;
        assert_eq!(shrunk.dimensions(), (1, 1));
        assert_eq!(shrunk.pixels(), &[128, 0, 128, 255]);
        Ok(())
    }

    #[test]
    fn average_ignores_the_color_of_transparent_pixels() -> crate::Result<()> {
        // A white pixel next to transparent black: the edge stays white, only
        // less opaque, instead of turning grey.
        let data = ImageData::rgba8(2, 1, [[255, 255, 255, 255], [0, 0, 0, 0]].concat())?;
        let shrunk = data.shrunk_to_fit(1, ShrinkFilter::Average)?;
        assert_eq!(shrunk.pixels(), &[255, 255, 255, 128]);
        Ok(())
    }

    #[test]
    fn average_handles_fractional_coverage() -> crate::Result<()> {
        // 3 pixels into 2: each output pixel covers 1.5 source pixels.
        let data = ImageData::rgba8(
            3,
            1,
            [[0, 0, 0, 255], [90, 90, 90, 255], [180, 180, 180, 255]].concat(),
        )?;
        let shrunk = data.shrunk_to_fit(2, ShrinkFilter::Average)?;
        assert_eq!(shrunk.pixels(), &[30, 30, 30, 255, 150, 150, 150, 255]);
        Ok(())
    }

    #[test]
    fn nearest_copies_center_pixels() -> crate::Result<()> {
        let indices = IndexedImageData::new(4, 2, vec![0, 1, 2, 3, 4, 5, 6, 7])?;
        let shrunk = indices.shrunk_to_fit(2)?;
        assert_eq!((shrunk.width(), shrunk.height()), (2, 1));
        assert_eq!(shrunk.indices(), &[5, 7]);

        let data = ImageData::rgba8(2, 1, [[1, 2, 3, 4], [5, 6, 7, 8]].concat())?;
        let shrunk = data.shrunk_to_fit(1, ShrinkFilter::Nearest)?;
        assert_eq!(shrunk.pixels(), &[5, 6, 7, 8]);
        Ok(())
    }

    #[test]
    fn fitting_images_are_shared_not_copied_and_zero_is_rejected() -> crate::Result<()> {
        let data = ImageData::rgba8(2, 2, vec![7; 16])?;
        let same = data.shrunk_to_fit(2, ShrinkFilter::Average)?;
        assert!(std::sync::Arc::ptr_eq(
            &data.pixels_arc(),
            &same.pixels_arc()
        ));
        assert!(data.shrunk_to_fit(0, ShrinkFilter::Nearest).is_err());
        Ok(())
    }
}
