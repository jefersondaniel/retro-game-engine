//! The copy to an output against a pixel-at-a-time statement of the same
//! rule, and the cases that are easy to get wrong by one.

use super::*;
use engine_core::uvec2;

const BARS: Color = Color::rgba(0.2, 0.4, 0.6, 0.5);
const BAR: u32 = 0x0033_6699;

/// A picture whose every pixel differs: red counts columns, green rows, blue
/// is their sum, and alpha is never zero, so a top byte that leaks shows.
fn picture(order: PixelOrder, size: UVec2) -> Image {
    let pixels = (0..size.y)
        .flat_map(|y| (0..size.x).map(move |x| (x, y)))
        .flat_map(|(x, y)| order.of([x as u8 * 3 + 1, y as u8 * 5 + 2, (x + y) as u8 + 7, 200]))
        .collect();
    Image::holding(order, size, pixels)
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> PhysicalScissorRect {
    PhysicalScissorRect {
        x,
        y,
        width,
        height,
    }
}

/// What `show` should give, one output pixel at a time, in floating point.
fn expected(
    image: &Image,
    size: UVec2,
    content: PhysicalScissorRect,
    colour: PresentColor,
) -> Vec<u32> {
    let picture = image.size();
    let channel = |byte: u8, multiply: f32, add: f32| {
        let value = (byte as f32 / 255.0 * multiply + add).clamp(0.0, 1.0);
        (value * 255.0).round() as u32
    };
    let (multiply, add) = (colour.multiply_color(), colour.add_color());
    let mut out = Vec::new();
    for y in 0..size.y as i32 {
        for x in 0..size.x as i32 {
            let inside = x >= content.x
                && y >= content.y
                && x < content.x + content.width as i32
                && y < content.y + content.height as i32;
            if !inside || picture.x == 0 || picture.y == 0 {
                out.push(BAR);
                continue;
            }
            let along = |at: i32, from: i32, shown: u32, of: u32| {
                ((at - from) as f64 + 0.5) * of as f64 / shown as f64
            };
            let column = along(x, content.x, content.width, picture.x).floor() as usize;
            let row = along(y, content.y, content.height, picture.y).floor() as usize;
            let at = (row * picture.x as usize + column) * 4;
            let bytes = &image.pixels()[at..at + 4];
            let [red, green, blue, _] = image.order().of([bytes[0], bytes[1], bytes[2], bytes[3]]);
            out.push(
                channel(red, multiply.r, add.r) << 16
                    | channel(green, multiply.g, add.g) << 8
                    | channel(blue, multiply.b, add.b),
            );
        }
    }
    out
}

#[test]
fn every_output_pixel_is_the_nearest_picture_pixel_or_a_bar() {
    let colours = [
        PresentColor::identity(),
        PresentColor::tint(Color::rgba(0.5, 0.25, 1.0, 1.0)).add(Color::rgba(0.1, 0.0, 0.3, 0.0)),
    ];
    // (picture, output, where the content goes)
    let cases = [
        // Pixel for pixel.
        (uvec2(8, 4), uvec2(8, 4), rect(0, 0, 8, 4)),
        // Two and a half times, with bars above and below.
        (uvec2(8, 4), uvec2(20, 14), rect(0, 2, 20, 10)),
        // Smaller than the picture, bars at the sides.
        (uvec2(8, 4), uvec2(9, 3), rect(2, 0, 5, 3)),
        // Unequal scales.
        (uvec2(8, 4), uvec2(24, 8), rect(0, 0, 24, 8)),
        // Content reaching past every edge of the output.
        (uvec2(8, 4), uvec2(10, 6), rect(-3, -2, 16, 10)),
        // Pixel for pixel, and cut off at the left and the top.
        (uvec2(8, 4), uvec2(6, 3), rect(-2, -1, 8, 4)),
        // Content that misses the output, and content of no size.
        (uvec2(8, 4), uvec2(5, 5), rect(7, 0, 8, 4)),
        (uvec2(8, 4), uvec2(5, 5), rect(1, 1, 0, 3)),
    ];
    // One presenter for them all, as a host whose window is resized has.
    let mut presenter = Presenter::new();
    for order in [PixelOrder::Rgba, PixelOrder::Bgra] {
        for colour in colours {
            for (picture_size, size, content) in cases {
                let image = picture(order, picture_size);
                // Filled with a value no pixel takes, so one left out shows.
                let mut out = vec![0xdead_beef; (size.x * size.y) as usize];
                presenter.show(&image, &mut out, size, content, BARS, colour);
                assert_eq!(
                    out,
                    expected(&image, size, content, colour),
                    "{order:?} {picture_size} on {size} at {content:?}"
                );
            }
        }
    }
}

#[test]
fn columns_at_two_and_a_half_times_split_as_the_centres_fall() {
    let image = picture(PixelOrder::Bgra, uvec2(4, 1));
    let mut out = vec![0; 10];
    let content = rect(0, 0, 10, 1);
    Presenter::new().show(
        &image,
        &mut out,
        uvec2(10, 1),
        content,
        BARS,
        PresentColor::identity(),
    );
    // Red is 3·column + 1.
    let columns: Vec<u32> = out.iter().map(|pixel| ((pixel >> 16) - 1) / 3).collect();
    assert_eq!(columns, [0, 0, 1, 1, 1, 2, 2, 3, 3, 3]);
}

#[test]
fn the_top_byte_is_zero_and_the_picture_is_not_changed() {
    let image = picture(PixelOrder::Bgra, uvec2(8, 4));
    let before = image.pixels().to_vec();
    let mut out = vec![0xffff_ffff; 8 * 4];
    let colour = PresentColor::tint(Color::rgba(0.5, 0.5, 0.5, 1.0));
    for colour in [PresentColor::identity(), colour] {
        Presenter::new().show(
            &image,
            &mut out,
            uvec2(8, 4),
            rect(0, 0, 8, 4),
            BARS,
            colour,
        );
        assert!(out.iter().all(|pixel| pixel >> 24 == 0));
    }
    assert_eq!(image.pixels(), before);
}

#[test]
fn the_present_colour_changes_the_picture_and_not_the_bars() {
    let white = Image::holding(PixelOrder::Rgba, uvec2(1, 1), vec![255, 255, 255, 255]);
    let mut out = vec![0; 3];
    let show = |out: &mut [u32], colour| {
        Presenter::new().show(&white, out, uvec2(3, 1), rect(1, 0, 1, 1), BARS, colour);
    };
    show(
        &mut out,
        PresentColor::tint(Color::rgba(0.5, 1.0, 0.0, 1.0)),
    );
    assert_eq!(out, [BAR, 0x0080_ff00, BAR]);
    // The add comes after the multiply and stops at white.
    let faded = PresentColor::tint(Color::rgba(0.5, 0.5, 0.5, 1.0));
    show(&mut out, faded.add(Color::rgba(0.25, 0.75, 0.0, 0.0)));
    assert_eq!(out, [BAR, 0x00bf_ff80, BAR]);
}

#[test]
fn shown_pixels_come_back_as_opaque_bytes() {
    assert_eq!(
        rgba8(&[0x0012_3456, BAR]),
        [0x12, 0x34, 0x56, 255, 0x33, 0x66, 0x99, 255]
    );
}
