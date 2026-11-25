//! What a host's kept image tells the renderer about the frame before, seen
//! in the pixels that come out.

use super::*;
use engine_core::host::RuntimeBuilder;
use engine_core::{
    uvec2, vec2, ClearMode, Color, ImageData, ItemId, LayerConfig, Projection, RendererConfig,
    SpriteInit, SpriteMutation, SpriteSource, ViewportConfig,
};

const SIZE: UVec2 = uvec2(8, 4);
const CLEAR: [u8; 4] = [0, 0, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

struct Scene {
    renderer: Renderer,
    soft: SoftRenderer,
    image: Image,
    dot: ItemId,
}

impl Scene {
    /// A blue viewport of 8x4 with one red pixel at (1, 1).
    fn new() -> Self {
        let soft = SoftRenderer::new();
        let mut builder = RuntimeBuilder::new().unwrap();
        let mut renderer = builder
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: SIZE,
                    projection: Projection::IntegerScale,
                },
                clear_color: Color::rgba(0.0, 0.0, 1.0, 1.0),
                backend_caps: soft.backend_caps(),
            })
            .unwrap();
        let red = renderer
            .create_image(ImageData::rgba8(1, 1, RED.to_vec()).unwrap())
            .unwrap();
        let layer = renderer.create_layer(LayerConfig::default()).unwrap();
        let dot = renderer
            .create_sprite(
                SpriteSource::Image(red),
                SpriteInit::new(layer).position(vec2(1.0, 1.0)),
            )
            .unwrap();
        Self {
            renderer,
            soft,
            image: Image::new(PixelOrder::Rgba),
            dot,
        }
    }

    fn draw(&mut self, size: UVec2, kept: bool) -> FrameReport {
        self.renderer.prepare().unwrap();
        self.image
            .draw(&mut self.soft, &mut self.renderer, size, kept)
            .unwrap()
    }

    fn move_dot(&mut self, x: f32) {
        self.renderer
            .update_sprite(self.dot, SpriteMutation::new().position(vec2(x, 1.0)))
            .unwrap();
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * self.image.size().x + x) * 4) as usize;
        self.image.pixels()[at..at + 4].try_into().unwrap()
    }
}

#[test]
fn the_viewport_covers_an_image_of_any_shape() {
    let mut scene = Scene::new();
    // Three times as wide, twice as high: a size the game's own projection
    // (whole multiples, both ways alike) would put bars in.
    scene.draw(uvec2(24, 8), false);
    assert_eq!(scene.image.size(), uvec2(24, 8));
    for (x, y) in [(3, 2), (5, 3)] {
        assert_eq!(scene.pixel(x, y), RED);
    }
    for (x, y) in [(2, 2), (6, 2), (3, 1), (3, 4), (0, 0), (23, 7)] {
        assert_eq!(scene.pixel(x, y), CLEAR);
    }
}

#[test]
fn a_frame_that_is_not_cleared_draws_over_a_kept_image_only() {
    let mut scene = Scene::new();
    // Cleared frames, not kept: the GL hosts draw these straight to the
    // output and have no image of them.
    scene.draw(SIZE, false);
    scene.renderer.set_clear_mode(ClearMode::Never);
    scene.move_dot(3.0);
    // The first frame that is not cleared starts from the clear colour.
    scene.draw(SIZE, true);
    assert_eq!(scene.pixel(1, 1), CLEAR);
    assert_eq!(scene.pixel(3, 1), RED);
    // The next is drawn over it.
    scene.move_dot(5.0);
    scene.draw(SIZE, true);
    assert_eq!(scene.pixel(3, 1), RED);
    assert_eq!(scene.pixel(5, 1), RED);
    // A frame that is not kept in between ends that.
    scene.move_dot(6.0);
    scene.draw(SIZE, false);
    scene.draw(SIZE, true);
    assert_eq!(scene.pixel(3, 1), CLEAR);
    assert_eq!(scene.pixel(6, 1), RED);
}

#[test]
fn a_repeated_frame_is_left_alone_only_in_a_kept_image() {
    let mut scene = Scene::new();
    // (kept, the repeat is honoured): an image that is not kept holds no
    // frame to repeat, and neither does the first kept one after it.
    for (kept, repeated) in [
        (false, false),
        (false, false),
        (true, false),
        (true, true),
        (true, true),
        (false, false),
        (true, false),
    ] {
        scene.renderer.repeat_frame();
        assert_eq!(!scene.draw(SIZE, kept).drew, repeated);
    }
    assert_eq!(scene.pixel(1, 1), RED);
    // A repeat that is drawn shows what changed, as it does on GL.
    scene.move_dot(4.0);
    scene.renderer.repeat_frame();
    scene.draw(SIZE, false);
    assert_eq!(scene.pixel(4, 1), RED);
    assert_eq!(scene.pixel(1, 1), CLEAR);
    // One that is honoured does not.
    scene.draw(SIZE, true);
    scene.move_dot(6.0);
    scene.renderer.repeat_frame();
    assert!(scene.draw(SIZE, true).unchanged());
    assert_eq!(scene.pixel(4, 1), RED);
    // A new size is a new picture, drawn as the scene now is.
    scene.renderer.repeat_frame();
    assert!(scene.draw(uvec2(16, 8), true).drew);
    assert_eq!(scene.pixel(12, 2), RED);
    // And so is one the host forgot.
    scene.image.forget();
    scene.renderer.repeat_frame();
    assert!(scene.draw(uvec2(16, 8), true).drew);
}

#[test]
fn a_drawn_frame_that_changed_nothing_says_so() {
    let mut scene = Scene::new();
    assert!(!scene.draw(SIZE, false).unchanged());
    assert!(scene.draw(SIZE, false).unchanged());
    scene.move_dot(3.0);
    assert!(!scene.draw(SIZE, false).unchanged());
}

#[test]
fn a_new_size_starts_from_the_clear_colour_and_keeps_no_band() {
    let mut scene = Scene::new();
    scene.renderer.set_clear_mode(ClearMode::Never);
    scene.draw(SIZE, true);
    scene.move_dot(3.0);
    let report = scene.draw(uvec2(16, 8), true);
    assert_eq!(report.kept_bands, 0);
    // The dot's old place, at the new scale, was not carried over.
    assert_eq!(scene.pixel(2, 2), CLEAR);
    assert_eq!(scene.pixel(6, 2), RED);
}

#[test]
fn a_still_picture_is_not_drawn_again() {
    let mut scene = Scene::new();
    scene.draw(SIZE, false);
    let report = scene.draw(SIZE, false);
    assert_eq!(report.kept_bands, report.bands);
}

#[test]
fn the_size_follows_the_render_resolution() {
    let scene = Scene::new();
    let size = |resolution, output| Image::size_for(&scene.renderer, resolution, output).0;
    // 8x4 in whole multiples on 30x20 is 24x12.
    assert_eq!(size(RenderResolution::Output, uvec2(30, 20)), uvec2(24, 12));
    assert_eq!(size(RenderResolution::Logical, uvec2(30, 20)), SIZE);
    assert_eq!(size(RenderResolution::LogicalCapped, uvec2(30, 20)), SIZE);
    // Cleared frames are kept only where the engine keeps an image of them.
    let kept = |resolution| Image::size_for(&scene.renderer, resolution, uvec2(30, 20)).1;
    assert!(!kept(RenderResolution::Output));
    assert!(kept(RenderResolution::Logical));
}

#[test]
fn a_picture_wider_than_the_renderer_draws_is_shortened_in_proportion() {
    assert_eq!(within_the_renderer(uvec2(5120, 2880)), uvec2(4096, 2304));
    assert_eq!(within_the_renderer(uvec2(2160, 8192)), uvec2(1080, 4096));
    assert_eq!(within_the_renderer(uvec2(4096, 4096)), uvec2(4096, 4096));
    assert_eq!(within_the_renderer(uvec2(100000, 1)), uvec2(4096, 1));
}

/// A renderer that drew one image must not take another for it: the second
/// starts with nothing and is drawn whole, also when the first is gone and
/// when the scene, the size and the byte order are all the same.
#[test]
fn a_second_image_is_not_taken_for_the_first() {
    let mut scene = Scene::new();
    scene.draw(SIZE, true);
    assert_eq!(scene.pixel(1, 1), RED);

    scene.image = Image::new(PixelOrder::Rgba);
    let report = scene.draw(SIZE, true);
    assert_eq!(report.kept_bands, 0);
    assert!(!report.unchanged());
    assert_eq!(scene.pixel(1, 1), RED);
    assert_eq!(scene.pixel(0, 0), CLEAR);

    // And two alive at once, drawn in turn, each keep their own picture.
    let mut other = Image::new(PixelOrder::Rgba);
    scene.renderer.prepare().unwrap();
    let first = other
        .draw(&mut scene.soft, &mut scene.renderer, SIZE, true)
        .unwrap();
    assert_eq!(first.kept_bands, 0);
    assert_eq!(&other.pixels()[(SIZE.x as usize + 1) * 4..][..4], &RED);
}

/// A size the renderer cannot draw is refused before the picture held is
/// given up, and before memory is asked for that may not exist.
#[test]
fn a_size_that_cannot_be_drawn_leaves_the_image_as_it_was() {
    let mut scene = Scene::new();
    scene.draw(SIZE, true);
    let before = scene.image.pixels().to_vec();

    scene.renderer.prepare().unwrap();
    for size in [
        uvec2(8192, 8192),
        uvec2(u32::MAX, u32::MAX),
        uvec2(0, 4),
        uvec2(8, 0),
        uvec2(MAX_SIDE + 1, 1),
    ] {
        let refused = scene
            .image
            .draw(&mut scene.soft, &mut scene.renderer, size, true);
        assert!(refused.is_err(), "{size:?}");
        assert_eq!(scene.image.size(), SIZE);
        assert_eq!(scene.image.pixels(), before);
    }
    // And it is still the kept picture: nothing needs drawing again.
    let report = scene.draw(SIZE, true);
    assert!(report.unchanged());
}

/// An image handed from one renderer to another and back is drawn whole
/// each time: the first renderer remembers what it drew, and must not take
/// the other's picture for it when its own scene has not changed.
#[test]
fn an_image_drawn_by_another_renderer_is_drawn_again() {
    let mut scene = Scene::new();
    scene.draw(SIZE, true);
    assert_eq!(scene.pixel(1, 1), RED);

    // Another renderer draws another scene, its dot elsewhere, into the
    // same image.
    let mut other = Scene::new();
    other.move_dot(5.0);
    other.renderer.prepare().unwrap();
    let by_other = scene
        .image
        .draw(&mut other.soft, &mut other.renderer, SIZE, true)
        .unwrap();
    assert_eq!(by_other.kept_bands, 0);
    assert_eq!((scene.pixel(1, 1), scene.pixel(5, 1)), (CLEAR, RED));

    // The first one again, its scene exactly as it last drew it.
    let report = scene.draw(SIZE, true);
    assert_eq!(report.kept_bands, 0);
    assert_eq!((scene.pixel(1, 1), scene.pixel(5, 1)), (RED, CLEAR));
}

/// A change of renderer does not undo what the image holds: a frame the game
/// asks to repeat is still the picture in a kept image, whoever drew it.
#[test]
fn a_kept_image_still_holds_its_frame_for_another_renderer() {
    let mut scene = Scene::new();
    scene.draw(SIZE, true);
    assert_eq!(scene.pixel(1, 1), RED);

    let mut other = SoftRenderer::new();
    scene.move_dot(5.0);
    scene.renderer.repeat_frame();
    scene.renderer.prepare().unwrap();
    let repeated = scene
        .image
        .draw(&mut other, &mut scene.renderer, SIZE, true)
        .unwrap();
    assert!(!repeated.drew);
    assert_eq!((scene.pixel(1, 1), scene.pixel(5, 1)), (RED, CLEAR));

    // And the next frame it draws is drawn whole: it knows no band of it.
    let drawn = scene
        .image
        .draw(&mut other, &mut scene.renderer, SIZE, true)
        .unwrap();
    assert_eq!(drawn.kept_bands, 0);
    assert_eq!((scene.pixel(1, 1), scene.pixel(5, 1)), (CLEAR, RED));
}
