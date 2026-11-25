//! A frame whose bytes are in another order (`PixelOrder::Bgra`) is the
//! frame in red, green, blue, alpha with red and blue exchanged: whatever
//! starts it, whether the buffer is padded, drawn over or kept.

use super::*;
use engine_core::host::RuntimeBuilder;
use engine_core::{
    vec2, ImageData, ItemId, LayerConfig, RendererConfig, SpriteInit, SpriteMutation, SpriteSource,
    ViewportConfig,
};

const WIDTH: u32 = 12;
const HEIGHT: u32 = 8;
/// A row longer than its pixels, as a host's buffer may be.
const STRIDE: usize = WIDTH as usize * 4 + 12;

/// One scene and the buffer one renderer draws it into.
struct Scene {
    renderer: Renderer,
    soft: SoftRenderer,
    pixels: Vec<u8>,
    order: PixelOrder,
    mover: ItemId,
}

impl Scene {
    /// A clear colour that is not opaque and has no two channels alike,
    /// under a sprite of pure red, pure blue and two translucent texels. The
    /// sprite covers rows 1 and 2, so of the four bands of two rows the upper
    /// two hold a quad and the lower two only the clear colour, which is
    /// written another way.
    fn new(order: PixelOrder) -> Self {
        let soft = SoftRenderer::with_band_rows(2);
        let mut builder = RuntimeBuilder::new().unwrap();
        let mut renderer = builder
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: uvec2(WIDTH, HEIGHT),
                    ..ViewportConfig::default()
                },
                clear_color: Color::rgba(0.1, 0.4, 0.8, 0.6),
                backend_caps: soft.backend_caps(),
            })
            .unwrap();
        let texels = [
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [200, 30, 10, 128],
            [10, 30, 200, 64],
        ]
        .concat();
        let image = renderer
            .create_image(ImageData::rgba8(2, 2, texels).unwrap())
            .unwrap();
        let layer = renderer.create_layer(LayerConfig::default()).unwrap();
        let mover = renderer
            .create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer).position(vec2(3.0, 1.0)),
            )
            .unwrap();
        Self {
            renderer,
            soft,
            // Bytes no frame leaves behind, so a pixel not written shows.
            pixels: vec![0x5a; STRIDE * HEIGHT as usize],
            order,
            mover,
        }
    }

    fn draw(&mut self, last: LastFrame, key: Option<u64>) -> FrameReport {
        self.renderer.prepare().unwrap();
        let mut frame = FrameBuffer::new(&mut self.pixels, WIDTH, HEIGHT, STRIDE)
            .unwrap()
            .in_order(self.order);
        if let Some(key) = key {
            frame = frame.kept_as(key);
        }
        self.soft
            .render(&mut self.renderer, &mut frame, last)
            .unwrap()
    }

    fn move_to(&mut self, x: f32) {
        self.renderer
            .update_sprite(self.mover, SpriteMutation::new().position(vec2(x, 1.0)))
            .unwrap();
    }

    /// The frame's pixels as red, green, blue, alpha, without the padding.
    fn rgba(&self) -> Vec<[u8; 4]> {
        self.pixels
            .chunks(STRIDE)
            .flat_map(|row| row[..WIDTH as usize * 4].chunks_exact(4))
            .map(|pixel| self.order.of([pixel[0], pixel[1], pixel[2], pixel[3]]))
            .collect()
    }

    fn padding(&self) -> Vec<u8> {
        self.pixels
            .chunks(STRIDE)
            .flat_map(|row| row.iter().skip(WIDTH as usize * 4))
            .copied()
            .collect()
    }
}

fn pair() -> (Scene, Scene) {
    (Scene::new(PixelOrder::Rgba), Scene::new(PixelOrder::Bgra))
}

#[test]
fn a_cleared_frame_in_the_other_order_is_the_same_picture() {
    let (mut plain, mut exchanged) = pair();
    plain.draw(LastFrame::Gone, None);
    exchanged.draw(LastFrame::Gone, None);
    assert_eq!(plain.rgba(), exchanged.rgba());
    // The picture is one the exchange changes: the first row is the clear
    // colour, red 26 and blue 204, and it lies blue first in memory.
    assert_eq!(&plain.pixels[..4], &[26, 102, 204, 153]);
    assert_eq!(&exchanged.pixels[..4], &[204, 102, 26, 153]);
    // Opaque red and opaque blue, the two a wrong order would swap.
    let at = |scene: &Scene, x: usize| scene.rgba()[WIDTH as usize + x];
    assert_eq!(at(&exchanged, 3), [255, 0, 0, 255]);
    assert_eq!(at(&exchanged, 4), [0, 0, 255, 255]);
    // Nothing is written past a row's pixels.
    assert!(exchanged.padding().iter().all(|&byte| byte == 0x5a));
}

#[test]
fn a_frame_drawn_over_the_last_reads_it_in_its_own_order() {
    let (mut plain, mut exchanged) = pair();
    for scene in [&mut plain, &mut exchanged] {
        scene.draw(LastFrame::Gone, None);
        // The translucent texels now blend with what the frame holds, and
        // the sprite's old place stays: both come from reading the buffer.
        scene.renderer.set_clear_mode(ClearMode::Never);
        scene.move_to(4.0);
        scene.draw(LastFrame::InFrame, None);
        scene.move_to(5.0);
        scene.draw(LastFrame::InFrame, None);
    }
    assert_eq!(plain.rgba(), exchanged.rgba());
    // The trail is there: the first frame's red texel was not erased.
    assert_eq!(exchanged.rgba()[WIDTH as usize + 3], [255, 0, 0, 255]);
    assert!(exchanged.padding().iter().all(|&byte| byte == 0x5a));
}

#[test]
fn kept_bands_are_kept_in_either_order() {
    let (mut plain, mut exchanged) = pair();
    let mut kept = Vec::new();
    for scene in [&mut plain, &mut exchanged] {
        scene.draw(LastFrame::Gone, Some(1));
        scene.move_to(7.0);
        let report = scene.draw(LastFrame::Gone, Some(1));
        kept.push((report.kept_bands, report.bands));
    }
    // The sprite's two bands are drawn again; the two below them are left.
    assert_eq!(kept, [(2, 4), (2, 4)]);
    assert_eq!(plain.rgba(), exchanged.rgba());
}

#[test]
fn a_kept_buffer_read_in_the_other_order_is_drawn_whole() {
    let mut scene = Scene::new(PixelOrder::Rgba);
    scene.draw(LastFrame::Gone, Some(1));
    let before = scene.rgba();
    // The same buffer under the same key, now said to be in the other order:
    // none of its bands hold this frame.
    scene.order = PixelOrder::Bgra;
    let report = scene.draw(LastFrame::Gone, Some(1));
    assert_eq!(report.kept_bands, 0);
    assert_eq!(scene.rgba(), before);
    // And from then on it is kept as usual.
    let report = scene.draw(LastFrame::Gone, Some(1));
    assert_eq!(report.kept_bands, report.bands);
}

#[test]
fn copying_in_order_exchanges_red_and_blue_and_undoes_itself() {
    let source: Vec<u8> = (0..40).collect();
    let mut once = vec![0; 40];
    crate::span::copy_in_order(&mut once, &source, PixelOrder::Bgra);
    assert_eq!(&once[..8], &[2, 1, 0, 3, 6, 5, 4, 7]);
    let mut twice = vec![0; 40];
    crate::span::copy_in_order(&mut twice, &once, PixelOrder::Bgra);
    assert_eq!(twice, source);
    crate::span::copy_in_order(&mut once, &source, PixelOrder::Rgba);
    assert_eq!(once, source);
}
