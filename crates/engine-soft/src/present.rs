//! Copying a drawn picture to an output of 32-bit pixels: a window's buffer,
//! or the frame handed to a frontend.
//!
//! [`Presenter::show`] does in one pass what the GL hosts' present step does
//! (ADR 0040, ADR 0049): the picture goes over the rectangle the game's
//! projection gives it, scaled to fit by taking the nearest pixel, the rest of
//! the output takes the clear colour, and the present colour (a multiply and
//! an add over the whole picture) is applied on the way. Output pixels are
//! `0x00RRGGBB`, the top byte zero, which is what window systems ask for and
//! what libretro's XRGB8888 allows.
//!
//! Nothing is allocated per frame: the one table, which picture column each
//! output column shows, is kept and rebuilt only when the sizes change. Rows
//! that show the same picture row are copied from the first of them.
//!
//! Not done: `PresentFilter::Linear`, which is shown as nearest.

use engine_core::{Color, PhysicalScissorRect, PresentColor, UVec2};

use crate::image::Image;
use crate::PixelOrder;

/// What the column table was built for: the picture's width, and where the
/// content starts, how wide it is and which of its columns are on the output.
type Columns = (u32, i32, u32, usize, usize);

/// Copies pictures to outputs. One a host, kept between frames.
#[derive(Default)]
pub struct Presenter {
    /// For each output column that shows the picture, the picture's column.
    columns: Vec<u32>,
    built_for: Option<Columns>,
}

/// A present colour as a table a channel: what each byte becomes.
struct Tables {
    red: [u8; 256],
    green: [u8; 256],
    blue: [u8; 256],
}

impl Tables {
    /// `byte / 255 · multiply + add`, held to the range and rounded: what the
    /// GL present step computes in floating point and its framebuffer stores.
    fn of(colour: PresentColor) -> Self {
        let (multiply, add) = (colour.multiply_color(), colour.add_color());
        let table = |multiply: f32, add: f32| {
            std::array::from_fn(|byte| {
                let value = byte as f32 / 255.0 * multiply + add;
                (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
            })
        };
        Self {
            red: table(multiply.r, add.r),
            green: table(multiply.g, add.g),
            blue: table(multiply.b, add.b),
        }
    }
}

/// A colour as an output pixel.
fn word(color: Color) -> u32 {
    let byte = |value: f32| ((value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8) as u32;
    byte(color.r) << 16 | byte(color.g) << 8 | byte(color.b)
}

/// The picture pixel an output pixel shows: the one under its centre.
fn nearest(at: i64, shown: u32, of: u32) -> usize {
    (((2 * at + 1) * of as i64) / (2 * shown as i64)) as usize
}

impl Presenter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fill `out`, `size.y` rows of `size.x` pixels, with `image` over
    /// `content` and `bars` around it, through `colour`.
    ///
    /// `content` is where the game's projection puts the viewport on this
    /// output (`ProjectionFit::content_rect_physical`); it may reach past
    /// the output, and what does is cut off. The bars take the clear colour
    /// as it is: the present colour is for the picture.
    pub fn show(
        &mut self,
        image: &Image,
        out: &mut [u32],
        size: UVec2,
        content: PhysicalScissorRect,
        bars: Color,
        colour: PresentColor,
    ) {
        let (width, height) = (size.x as usize, size.y as usize);
        let out = &mut out[..width * height];
        let bar = word(bars);
        let picture = image.size();
        let clip = |from: i32, length: u32, limit: usize| {
            let start = from.clamp(0, limit as i32) as usize;
            let end = (from as i64 + length as i64).clamp(0, limit as i64) as usize;
            (start, end.max(start))
        };
        let (x0, x1) = clip(content.x, content.width, width);
        let (y0, y1) = clip(content.y, content.height, height);
        if picture.x == 0 || picture.y == 0 || x0 == x1 || y0 == y1 {
            return out.fill(bar);
        }
        let wanted = (picture.x, content.x, content.width, x0, x1);
        if self.built_for != Some(wanted) {
            self.columns.clear();
            self.columns
                .extend((x0..x1).map(|x| {
                    nearest(x as i64 - content.x as i64, content.width, picture.x) as u32
                }));
            self.built_for = Some(wanted);
        }
        // A picture shown pixel for pixel across is read in order, with no
        // table: the loop the compiler turns into vector code.
        let straight = content.width == picture.x;
        let tables = (!colour.is_identity()).then(|| Tables::of(colour));
        let row_bytes = picture.x as usize * 4;
        // The picture row the output row before this one shows, and that
        // output row: rows that repeat a picture row are copied from it.
        let mut above: Option<(usize, usize)> = None;
        for y in 0..height {
            let start = y * width;
            if y < y0 || y >= y1 {
                out[start..start + width].fill(bar);
                continue;
            }
            let from = nearest(y as i64 - content.y as i64, content.height, picture.y);
            if let Some((row, at)) = above {
                if row == from {
                    out.copy_within(at * width..(at + 1) * width, start);
                    continue;
                }
            }
            above = Some((from, y));
            let row = &mut out[start..start + width];
            row[..x0].fill(bar);
            row[x1..].fill(bar);
            let shown = &mut row[x0..x1];
            let texels = &image.pixels()[from * row_bytes..(from + 1) * row_bytes];
            let first = match straight {
                // The first content column on the output, which is not the
                // picture's first when the content starts left of the output.
                true => (x0 as i64 - content.x as i64) as usize,
                false => 0,
            };
            let columns = (!straight).then_some(&self.columns[..]);
            match (image.order(), &tables) {
                (PixelOrder::Bgra, None) => {
                    copy(shown, texels, first, columns, |pixel| pixel & 0x00ff_ffff)
                }
                (PixelOrder::Rgba, None) => copy(shown, texels, first, columns, |pixel| {
                    (pixel & 0xff00) | (pixel & 0xff) << 16 | (pixel >> 16 & 0xff)
                }),
                (order, Some(tables)) => {
                    // Which byte of the picture's word is red, and which blue.
                    let (red, blue) = match order {
                        PixelOrder::Rgba => (0, 16),
                        PixelOrder::Bgra => (16, 0),
                    };
                    copy(shown, texels, first, columns, |pixel| {
                        (tables.red[(pixel >> red & 0xff) as usize] as u32) << 16
                            | (tables.green[(pixel >> 8 & 0xff) as usize] as u32) << 8
                            | tables.blue[(pixel >> blue & 0xff) as usize] as u32
                    })
                }
            }
        }
    }
}

/// One output row from one picture row: `shown[i]` is the picture's pixel
/// `columns[i]`, or `first + i` where there is no table, through `pack`.
#[inline(always)]
fn copy(
    shown: &mut [u32],
    texels: &[u8],
    first: usize,
    columns: Option<&[u32]>,
    pack: impl Fn(u32) -> u32,
) {
    let read = |pixel: &[u8]| u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
    match columns {
        None => {
            let texels = texels[first * 4..].chunks_exact(4);
            for (out, pixel) in shown.iter_mut().zip(texels) {
                *out = pack(read(pixel));
            }
        }
        Some(columns) => {
            for (out, &column) in shown.iter_mut().zip(columns) {
                let at = column as usize * 4;
                *out = pack(read(&texels[at..at + 4]));
            }
        }
    }
}

/// Output pixels as bytes of red, green, blue and an opaque alpha, for a
/// host that saves what it showed.
pub fn rgba8(shown: &[u32]) -> Vec<u8> {
    let bytes = |pixel: &u32| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8, 255];
    shown.iter().flat_map(bytes).collect()
}

#[cfg(test)]
#[path = "present_tests.rs"]
mod tests;
