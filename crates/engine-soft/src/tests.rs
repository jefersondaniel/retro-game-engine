//! Whole frames drawn from a real `Renderer`: what a game asks for against
//! the pixels that come out.

use super::*;
use engine_core::host::RuntimeBuilder;
use engine_core::{
    vec2, ImageData, LayerColor, LayerConfig, RendererConfig, SpriteInit, SpriteMutation,
    SpriteSource, Transform2D, ViewportConfig,
};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 8;

struct Scene {
    renderer: Renderer,
    soft: SoftRenderer,
    pixels: Vec<u8>,
}

impl Scene {
    fn new() -> Self {
        let soft = SoftRenderer::new();
        let mut builder = RuntimeBuilder::new().unwrap();
        let renderer = builder
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: uvec2(WIDTH, HEIGHT),
                    ..ViewportConfig::default()
                },
                clear_color: Color::rgba(0.0, 0.0, 1.0, 1.0),
                backend_caps: soft.backend_caps(),
            })
            .unwrap();
        Self {
            renderer,
            soft,
            pixels: vec![0x55; (WIDTH * HEIGHT * 4) as usize],
        }
    }

    fn image(&mut self, width: u32, height: u32, pixels: Vec<u8>) -> SpriteSource {
        let data = ImageData::rgba8(width, height, pixels).unwrap();
        SpriteSource::Image(self.renderer.create_image(data).unwrap())
    }

    fn draw(&mut self) -> FrameReport {
        self.draw_over(LastFrame::Gone)
    }

    fn draw_over(&mut self, last: LastFrame) -> FrameReport {
        self.renderer.prepare().unwrap();
        let mut frame =
            FrameBuffer::new(&mut self.pixels, WIDTH, HEIGHT, WIDTH as usize * 4).unwrap();
        self.soft
            .render(&mut self.renderer, &mut frame, last)
            .unwrap()
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * WIDTH + x) * 4) as usize;
        self.pixels[start..start + 4].try_into().unwrap()
    }
}

const BLUE: [u8; 4] = [0, 0, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

/// A 2x2 image: red, green on top; white, half-transparent white below.
fn four_texels() -> Vec<u8> {
    [RED, GREEN, [255, 255, 255, 255], [255, 255, 255, 128]].concat()
}

#[test]
fn an_empty_scene_is_the_clear_colour() {
    let mut scene = Scene::new();
    let report = scene.draw();
    assert!(report.drew);
    assert_eq!(scene.pixel(0, 0), BLUE);
    assert_eq!(scene.pixel(WIDTH - 1, HEIGHT - 1), BLUE);
}

#[test]
fn a_sprite_lands_where_it_is_placed() {
    let mut scene = Scene::new();
    let image = scene.image(2, 2, four_texels());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(image, SpriteInit::new(layer).position(vec2(3.0, 2.0)))
        .unwrap();
    let report = scene.draw();
    assert_eq!(report.stats.primitive_counts.quads, 1);
    assert_eq!(
        (report.spans, report.pixels, report.shaded_quads),
        (2, 4, 0)
    );
    assert_eq!(scene.pixel(3, 2), RED);
    assert_eq!(scene.pixel(4, 2), GREEN);
    assert_eq!(scene.pixel(3, 3), [255, 255, 255, 255]);
    // Half-transparent white over the blue clear colour.
    assert_eq!(scene.pixel(4, 3), [128, 128, 255, 255]);
    for (x, y) in [(2, 2), (5, 2), (3, 1), (3, 4)] {
        assert_eq!(scene.pixel(x, y), BLUE, "({x}, {y}) is outside the sprite");
    }
}

#[test]
fn a_mirrored_sprite_swaps_its_columns() {
    let mut scene = Scene::new();
    let image = scene.image(2, 2, four_texels());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    let sprite = scene
        .renderer
        .create_sprite(image, SpriteInit::new(layer).position(vec2(3.0, 2.0)))
        .unwrap();
    scene
        .renderer
        .update_sprite(sprite, SpriteMutation::new().flip_h(true))
        .unwrap();
    scene.draw();
    // A flip mirrors about the origin, the top-left corner here.
    assert_eq!(scene.pixel(2, 2), RED);
    assert_eq!(scene.pixel(1, 2), GREEN);
    assert_eq!(scene.pixel(3, 2), BLUE);
}

#[test]
fn a_scaled_sprite_repeats_texels_and_the_layer_moves_it() {
    let mut scene = Scene::new();
    let image = scene.image(2, 2, four_texels());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(
            image,
            SpriteInit::new(layer)
                .position(vec2(0.0, 0.0))
                .scale(vec2(3.0, 2.0)),
        )
        .unwrap();
    scene
        .renderer
        .set_layer_transform(layer, Transform2D::translation(vec2(4.0, 1.0)))
        .unwrap();
    scene.draw();
    for x in 4..7 {
        assert_eq!(scene.pixel(x, 1), RED);
        assert_eq!(scene.pixel(x, 2), RED);
    }
    for x in 7..10 {
        assert_eq!(scene.pixel(x, 1), GREEN);
    }
    assert_eq!(scene.pixel(3, 1), BLUE);
    assert_eq!(scene.pixel(10, 1), BLUE);
    assert_eq!(scene.pixel(4, 5), BLUE);
}

#[test]
fn a_sprite_off_the_edge_is_cut_at_the_frame() {
    let mut scene = Scene::new();
    let image = scene.image(2, 2, four_texels());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(
            image.clone(),
            SpriteInit::new(layer).position(vec2(-1.0, -1.0)),
        )
        .unwrap();
    scene
        .renderer
        .create_sprite(
            image,
            SpriteInit::new(layer).position(vec2(WIDTH as f32 - 1.0, HEIGHT as f32 - 1.0)),
        )
        .unwrap();
    let report = scene.draw();
    assert_eq!(report.pixels, 2);
    // The bottom-right texel of the first, the top-left of the second.
    assert_eq!(scene.pixel(0, 0), [128, 128, 255, 255]);
    assert_eq!(scene.pixel(WIDTH - 1, HEIGHT - 1), RED);
}

#[test]
fn later_sprites_draw_over_earlier_ones() {
    let mut scene = Scene::new();
    let red = scene.image(1, 1, RED.to_vec());
    let green = scene.image(1, 1, GREEN.to_vec());
    let back = scene
        .renderer
        .create_layer(LayerConfig { priority: 0 })
        .unwrap();
    let front = scene
        .renderer
        .create_layer(LayerConfig { priority: 10 })
        .unwrap();
    // Created front first: the layer priority decides, not creation order.
    scene
        .renderer
        .create_sprite(green, SpriteInit::new(front).position(vec2(5.0, 5.0)))
        .unwrap();
    scene
        .renderer
        .create_sprite(red, SpriteInit::new(back).position(vec2(5.0, 5.0)))
        .unwrap();
    scene.draw();
    assert_eq!(scene.pixel(5, 5), GREEN);
}

#[test]
fn a_tinted_layer_blends_in_integers() {
    let mut scene = Scene::new();
    let white = scene.image(1, 1, vec![255, 255, 255, 255]);
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(white, SpriteInit::new(layer).position(vec2(1.0, 1.0)))
        .unwrap();
    scene
        .renderer
        .set_layer_color(layer, LayerColor::tint(Color::rgba(1.0, 0.0, 0.0, 0.5)))
        .unwrap();
    let report = scene.draw();
    assert_eq!(report.shaded_quads, 0);
    // Half-opaque red over blue.
    assert_eq!(scene.pixel(1, 1), [128, 0, 127, 255]);
}

/// Tints, fades and flashes through the integer path against the same draws
/// through the floating-point colour stage: within 3 in 255. The last colour
/// is one that reaches 3 (red 245 at alpha 245 over black: 216 for 213).
#[test]
fn integer_tints_match_the_colour_stage() {
    use crate::shade::{Shade, Tint};
    use engine_core::{AlphaMode, BlendMode, ColorTransform};
    let colours = [
        (Color::rgba(1.0, 0.0, 0.0, 0.5), Color::rgb(0.0, 0.0, 0.0)),
        (Color::rgba(0.3, 0.7, 0.9, 1.0), Color::rgb(0.0, 0.0, 0.0)),
        (
            Color::rgba(0.25, 0.25, 0.25, 1.0),
            Color::rgb(0.75, 0.6, 0.0),
        ),
        (Color::rgba(1.0, 1.0, 1.0, 0.37), Color::rgb(1.0, 0.1, 0.5)),
        (
            Color::rgba(241.51 / 255.0, 1.0, 1.0, 241.51 / 255.0),
            Color::rgb(2.51 / 255.0, 0.0, 0.0),
        ),
    ];
    let mut worst = 0;
    for (multiply, add) in colours {
        let transform = ColorTransform::identity().add(add);
        let tint = Tint::of(multiply, transform, BlendMode::Alpha).unwrap();
        let shade = Shade::new(multiply, transform, AlphaMode::Straight, BlendMode::Alpha);
        for texel in (0..=255u8).step_by(5) {
            for alpha in (0..=255u8).step_by(5) {
                for under in [0u8, 90, 255] {
                    let src = [texel, 255 - texel, texel / 2, alpha];
                    let mut fast = [under; 4];
                    crate::span::over_straight_tinted(&mut fast, &src, &tint.bytes);
                    let mut shaded = src;
                    shade.apply(&mut shaded);
                    let mut reference = [under; 4];
                    crate::span::combine_premultiplied(
                        &mut reference,
                        &shaded,
                        crate::span::Combine::Over,
                        false,
                    );
                    for channel in 0..4 {
                        let difference = fast[channel].abs_diff(reference[channel]);
                        assert!(
                            difference <= 3,
                            "{multiply:?} + {add:?}: texel {src:?} over {under}: {fast:?} against {reference:?}"
                        );
                        worst = worst.max(difference);
                    }
                }
            }
        }
    }
    assert_eq!(worst, 3);
}

/// A quad that covers no pixel centre is a primitive the core handed over,
/// and not a draw.
#[test]
fn a_quad_between_pixel_centres_is_counted_as_a_primitive_and_not_a_draw() {
    let mut scene = Scene::new();
    let red = scene.image(1, 1, RED.to_vec());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    for (position, scale) in [(vec2(1.0, 1.0), 1.0), (vec2(3.6, 3.6), 0.25)] {
        let init = SpriteInit::new(layer)
            .position(position)
            .scale(vec2(scale, scale));
        scene.renderer.create_sprite(red.clone(), init).unwrap();
    }
    let report = scene.draw();
    assert_eq!(report.stats.primitive_counts.quads, 2);
    assert_eq!((report.stats.draw_calls, report.stats.batches), (1, 1));
    assert_eq!((report.drawn_quads, report.spans), (1, 1));
}

/// Invert, desaturate, the other blend modes and blend weights on a
/// straight-alpha image are done in fixed point; only a premultiplied image
/// with a colour effect is left to the floating-point stage.
#[test]
fn only_effects_on_premultiplied_images_take_the_slow_stage() {
    use engine_core::{BlendMode, ColorTransform};
    let draw = |data: ImageData, init: fn(SpriteInit) -> SpriteInit| {
        let mut scene = Scene::new();
        let image = SpriteSource::Image(scene.renderer.create_image(data).unwrap());
        let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
        let sprite = init(SpriteInit::new(layer).position(vec2(1.0, 1.0)));
        scene.renderer.create_sprite(image, sprite).unwrap();
        let report = scene.draw();
        (report.shaded_quads, scene.pixel(1, 1))
    };
    let white = || ImageData::rgba8(1, 1, vec![255, 255, 255, 255]).unwrap();
    let grey = || ImageData::rgba8(1, 1, vec![200, 100, 0, 255]).unwrap();
    let inverted = |init: SpriteInit| init.color_transform(ColorTransform::inverted());
    assert_eq!(draw(white(), inverted), (0, [0, 0, 0, 255]));
    // 0.299 of 200 and 0.587 of 100.
    let grey_scale = |init: SpriteInit| init.color_transform(ColorTransform::grayscale(1.0));
    assert_eq!(draw(grey(), grey_scale), (0, [119, 119, 119, 255]));
    let subtract = |init: SpriteInit| init.blend(BlendMode::Subtract);
    assert_eq!(draw(grey(), subtract), (0, [0, 0, 255, 255]));
    let multiply = |init: SpriteInit| init.blend(BlendMode::Multiply);
    assert_eq!(draw(grey(), multiply), (0, [0, 0, 0, 255]));
    let premultiplied = ImageData::premultiplied_rgba8(1, 1, vec![255, 255, 255, 255]).unwrap();
    assert_eq!(draw(premultiplied, inverted), (1, [0, 0, 0, 255]));
}

#[test]
fn a_repeated_frame_writes_nothing_when_the_buffer_holds_the_last() {
    let mut scene = Scene::new();
    scene.draw();
    scene.pixels[0] = 77;
    scene.renderer.repeat_frame();
    let report = scene.draw_over(LastFrame::InFrame);
    assert!(!report.drew);
    assert_eq!(scene.pixels[0], 77);
    // Without the last frame in the buffer, the request cannot be honoured.
    scene.renderer.repeat_frame();
    assert!(scene.draw_over(LastFrame::Gone).drew);
    assert_eq!(scene.pixel(0, 0), BLUE);
    // A host that shows the last frame from another buffer: a repeat is not
    // drawn, and a frame that is drawn starts from the clear colour even
    // when the game does not clear, since this buffer holds something else.
    scene.renderer.repeat_frame();
    assert!(!scene.draw_over(LastFrame::Shown).drew);
    scene.renderer.set_clear_mode(engine_core::ClearMode::Never);
    scene.pixels.fill(7);
    assert!(scene.draw_over(LastFrame::Shown).drew);
    assert!(!scene.pixels.contains(&7));
}

/// Sprites that straddle band edges, one of them rotated, one mirrored, one
/// tinted: the frame must not depend on how high the bands are, or on how many
/// threads draw them.
#[test]
fn the_frame_is_the_same_whatever_the_band_height_and_thread_count() {
    let draw_with = |band_rows: u32, threads: u32, clear_mode: ClearMode| {
        let mut scene = Scene::new();
        scene.soft = SoftRenderer::with_band_rows(band_rows);
        assert_eq!(scene.soft.set_threads(threads), threads);
        scene.renderer.set_clear_mode(clear_mode);
        let image = scene.image(2, 2, four_texels());
        let back = scene
            .renderer
            .create_layer(LayerConfig { priority: 0 })
            .unwrap();
        let front = scene
            .renderer
            .create_layer(LayerConfig { priority: 5 })
            .unwrap();
        scene
            .renderer
            .set_layer_color(front, LayerColor::tint(Color::rgba(1.0, 0.5, 0.25, 0.75)))
            .unwrap();
        for (layer, x, y, scale, rotation) in [
            (back, 0.0, 0.0, 4.0, 0.0),
            (back, 9.0, 2.0, 2.5, 0.6),
            (front, 3.0, 1.0, 3.0, 0.0),
            (front, 12.0, 5.0, 1.0, 0.0),
        ] {
            let init = SpriteInit::new(layer)
                .position(vec2(x, y))
                .scale(vec2(scale, scale))
                .rotation(rotation);
            scene.renderer.create_sprite(image.clone(), init).unwrap();
        }
        let mirrored = scene
            .renderer
            .create_sprite(
                image,
                SpriteInit::new(back)
                    .position(vec2(8.0, 6.0))
                    .scale(vec2(3.0, 1.0)),
            )
            .unwrap();
        scene
            .renderer
            .update_sprite(mirrored, SpriteMutation::new().flip_h(true))
            .unwrap();
        // Twice: the second frame draws over the first under ClearMode::Never.
        scene.draw();
        let report = scene.draw_over(LastFrame::InFrame);
        (scene.pixels, report.pixels, report.spans)
    };
    for clear_mode in [ClearMode::Always, ClearMode::Never] {
        let whole = draw_with(HEIGHT, 1, clear_mode);
        assert!(whole.1 > 60, "the scene should cover much of the frame");
        for band_rows in [1, 2, 3, 5] {
            for threads in [1, 2] {
                // Several times: which thread gets which band varies.
                for _ in 0..if threads == 2 { 20 } else { 1 } {
                    assert_eq!(
                        draw_with(band_rows, threads, clear_mode),
                        whole,
                        "{band_rows} rows a band, {threads} threads, {clear_mode:?}"
                    );
                }
            }
        }
    }
}

/// A scene drawn into buffers the renderer was told about: frames go to two
/// buffers in turn, as a host that flips does, while a sprite moves, stops,
/// changes colour and has its image rewritten. Every frame must be the bytes
/// a renderer that skips nothing draws, and bands must really be skipped.
#[test]
fn bands_the_buffer_already_holds_are_left_alone_and_the_frame_is_the_same() {
    fn build(band_rows: u32) -> (Scene, engine_core::ItemId, engine_core::LayerId) {
        let mut scene = Scene::new();
        scene.soft = SoftRenderer::with_band_rows(band_rows);
        let image = scene.image(2, 2, four_texels());
        let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
        // A sprite that stays, at the bottom, and one that moves, at the top.
        scene
            .renderer
            .create_sprite(
                image.clone(),
                SpriteInit::new(layer).position(vec2(1.0, 6.0)),
            )
            .unwrap();
        let mover = scene
            .renderer
            .create_sprite(image, SpriteInit::new(layer).position(vec2(2.0, 0.0)))
            .unwrap();
        (scene, mover, layer)
    }
    let (mut kept, kept_mover, kept_layer) = build(2);
    let (mut fresh, fresh_mover, fresh_layer) = build(2);
    let mut buffers = [
        vec![0x55u8; (WIDTH * HEIGHT * 4) as usize],
        vec![0xAAu8; (WIDTH * HEIGHT * 4) as usize],
    ];
    let mut kept_counts = Vec::new();
    // What happens before each frame: (x of the mover, tint the layer?)
    let steps = [
        (2.0, false),
        (2.0, false),
        (2.0, false),
        (5.0, false),
        (5.0, false),
        (5.0, false),
        (5.0, true),
        (5.0, true),
        (5.0, true),
    ];
    for (frame, (x, tinted)) in steps.into_iter().enumerate() {
        for (scene, mover, layer) in [
            (&mut kept, kept_mover, kept_layer),
            (&mut fresh, fresh_mover, fresh_layer),
        ] {
            scene
                .renderer
                .update_sprite(mover, SpriteMutation::new().position(vec2(x, 0.0)))
                .unwrap();
            let color = if tinted {
                Color::rgba(1.0, 0.5, 0.5, 1.0)
            } else {
                Color::WHITE
            };
            scene
                .renderer
                .set_layer_color(layer, LayerColor::tint(color))
                .unwrap();
        }
        fresh.draw();

        kept.renderer.prepare().unwrap();
        let buffer = &mut buffers[frame % 2];
        let mut target = FrameBuffer::new(buffer, WIDTH, HEIGHT, WIDTH as usize * 4)
            .unwrap()
            .kept_as(frame as u64 % 2);
        let report = kept
            .soft
            .render(&mut kept.renderer, &mut target, LastFrame::Gone)
            .unwrap();
        assert_eq!(report.bands, 4);
        kept_counts.push(report.kept_bands);
        assert_eq!(*buffer, fresh.pixels, "frame {frame}");
    }
    // Frames 0 and 1 fill each buffer. Frame 2 finds buffer 0 current. The
    // move at frame 3 changes the top band, in one buffer and then the other;
    // the tint at frame 6 changes every band that has a sprite.
    assert_eq!(kept_counts, [0, 0, 4, 3, 3, 4, 2, 2, 4]);
}

/// A skipped band is not touched: garbage written into it stays, which is
/// why a host must only name a buffer nothing else writes.
#[test]
fn a_kept_band_is_not_written() {
    let mut scene = Scene::new();
    for _ in 0..2 {
        scene.renderer.prepare().unwrap();
        let mut frame = FrameBuffer::new(&mut scene.pixels, WIDTH, HEIGHT, WIDTH as usize * 4)
            .unwrap()
            .kept_as(9);
        scene
            .soft
            .render(&mut scene.renderer, &mut frame, LastFrame::Gone)
            .unwrap();
    }
    scene.pixels[0] = 77;
    scene.renderer.prepare().unwrap();
    let mut frame = FrameBuffer::new(&mut scene.pixels, WIDTH, HEIGHT, WIDTH as usize * 4)
        .unwrap()
        .kept_as(9);
    let report = scene
        .soft
        .render(&mut scene.renderer, &mut frame, LastFrame::Gone)
        .unwrap();
    assert_eq!(report.kept_bands, report.bands);
    assert_eq!(scene.pixels[0], 77);
    // The same frame without the promise is drawn whole.
    assert_eq!(scene.draw().kept_bands, 0);
    assert_eq!(scene.pixel(0, 0), BLUE);
}

/// Giving an indexed sprite another palette changes the texels it draws
/// without moving anything: the bands showing it are drawn again, the others
/// are not. This is also the one test here that draws an indexed image.
#[test]
fn a_new_palette_redraws_the_bands_that_show_it() {
    use engine_core::{IndexedImageData, MaskPolicy, Palette};
    let palette = |colour: Color| {
        let mut colours = vec![Color::rgba(0.0, 0.0, 0.0, 0.0); 256];
        colours[1] = colour;
        Palette::from_colors(colours).unwrap()
    };
    let mut scene = Scene::new();
    scene.soft = SoftRenderer::with_band_rows(2);
    let indexed = scene
        .renderer
        .create_indexed_image(IndexedImageData::new(2, 1, vec![1, 0]).unwrap())
        .unwrap();
    let variant = scene
        .renderer
        .palette_variant(
            indexed,
            palette(Color::rgb(1.0, 0.0, 0.0)),
            MaskPolicy::Index0Transparent,
        )
        .unwrap();
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(
            SpriteSource::PaletteVariant(variant),
            SpriteInit::new(layer).position(vec2(3.0, 5.0)),
        )
        .unwrap();
    let draw = |scene: &mut Scene| {
        scene.renderer.prepare().unwrap();
        let mut frame = FrameBuffer::new(&mut scene.pixels, WIDTH, HEIGHT, WIDTH as usize * 4)
            .unwrap()
            .kept_as(1);
        scene
            .soft
            .render(&mut scene.renderer, &mut frame, LastFrame::Gone)
            .unwrap()
    };
    draw(&mut scene);
    assert_eq!(scene.pixel(3, 5), RED);
    // Index 0 is transparent: the clear colour shows.
    assert_eq!(scene.pixel(4, 5), BLUE);
    assert_eq!(draw(&mut scene).kept_bands, 4);
    scene
        .renderer
        .update_palette_variant(variant, palette(Color::rgb(0.0, 1.0, 0.0)))
        .unwrap();
    assert_eq!(draw(&mut scene).kept_bands, 3);
    assert_eq!(scene.pixel(3, 5), GREEN);
}

/// One texel drawn at (2, 2) with `blend`, over the blue clear colour.
fn blended(data: ImageData, blend: engine_core::BlendMode) -> [u8; 4] {
    let mut scene = Scene::new();
    let image = SpriteSource::Image(scene.renderer.create_image(data).unwrap());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(
            image,
            SpriteInit::new(layer).position(vec2(2.0, 2.0)).blend(blend),
        )
        .unwrap();
    scene.draw();
    scene.pixel(2, 2)
}

/// Blend weights scale colour and coverage apart (ADR 0059): with weights
/// (1, 1) the source adds all its colour and covers nothing, as `Add` does.
/// The colour must not be clamped to that coverage on its way to the frame.
#[test]
fn additive_weights_keep_the_source_colour() {
    use engine_core::BlendMode;
    let weights = BlendMode::alpha_src_dst(1.0, 1.0).unwrap();
    let red = vec![255, 0, 0, 255];
    for data in [
        ImageData::rgba8(1, 1, red.clone()).unwrap(),
        ImageData::premultiplied_rgba8(1, 1, red).unwrap(),
    ] {
        assert_eq!(blended(data.clone(), weights), [255, 0, 255, 255]);
        assert_eq!(blended(data, BlendMode::Add), [255, 0, 255, 255]);
    }
    // Half the source over a quarter of the frame: 128 red, 64 blue.
    let half = BlendMode::alpha_src_dst(0.5, 0.25).unwrap();
    let data = ImageData::rgba8(1, 1, vec![255, 0, 0, 255]).unwrap();
    assert_eq!(blended(data, half), [128, 0, 64, 255]);
}

/// A premultiplied texel whose colour exceeds its alpha is clamped to it
/// where it is sampled, in every blend mode, as the shader does.
#[test]
fn premultiplied_colour_above_its_alpha_is_clamped_in_every_mode() {
    use engine_core::BlendMode;
    let texel = || ImageData::premultiplied_rgba8(1, 1, vec![240, 0, 0, 16]).unwrap();
    assert_eq!(blended(texel(), BlendMode::None), [16, 0, 0, 16]);
    assert_eq!(blended(texel(), BlendMode::Alpha), [16, 0, 239, 255]);
    assert_eq!(blended(texel(), BlendMode::Add), [16, 0, 255, 255]);
    // Subtracting takes 16 from red, which the blue clear colour has none of.
    assert_eq!(blended(texel(), BlendMode::Subtract), [0, 0, 255, 255]);
}

/// The clip's edges are the ones the GL scissor uses: the same routine, so
/// the same rounding. A 10 by 5 viewport shown 12 by 6 pixels has a scale of
/// 1.2, which as an `f32` is a little over 1.2: a clip whose right edge is 5
/// must still end at pixel 6, not 7.
#[test]
fn a_clip_ends_where_the_shared_scissor_does() {
    use engine_core::{ClipRect, ItemClip};
    let mut soft = SoftRenderer::new();
    let mut renderer = RuntimeBuilder::new()
        .unwrap()
        .take_renderer(RendererConfig {
            viewport: ViewportConfig {
                size: uvec2(10, 5),
                ..ViewportConfig::default()
            },
            clear_color: Color::rgba(0.0, 0.0, 1.0, 1.0),
            backend_caps: soft.backend_caps(),
        })
        .unwrap();
    let image = renderer
        .create_image(ImageData::rgba8(1, 1, RED.to_vec()).unwrap())
        .unwrap();
    let layer = renderer.create_layer(LayerConfig::default()).unwrap();
    let clip = ItemClip::Screen(ClipRect {
        x: 0.0,
        y: 0.0,
        width: 5.0,
        height: 5.0,
    });
    renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).scale(vec2(10.0, 5.0)).clip(clip),
        )
        .unwrap();
    renderer.prepare().unwrap();
    let mut pixels = vec![0u8; 12 * 6 * 4];
    let mut frame = FrameBuffer::new(&mut pixels, 12, 6, 48).unwrap();
    soft.render(&mut renderer, &mut frame, LastFrame::Gone)
        .unwrap();
    let column = |x: usize| pixels[x * 4..x * 4 + 4].to_vec();
    assert_eq!(column(5), RED);
    assert_eq!(column(6), BLUE, "the clip ends at pixel 6");
}

/// A sprite turned a quarter turn by the engine has corners a hair off the
/// pixel grid, with pixel centres on its edges: the spans whose end texel
/// rounds to outside the image are read with clamping, so every covered pixel
/// shows a texel of the image and the frame has as many of each as the image.
#[test]
fn a_quarter_turned_sprite_shows_every_texel_once() {
    let mut scene = Scene::new();
    let mut texels = Vec::new();
    for _ in 0..3 {
        texels.extend_from_slice(&RED);
        texels.extend_from_slice(&GREEN);
    }
    let image = scene
        .renderer
        .create_image(ImageData::rgba8(2, 3, texels).unwrap())
        .unwrap();
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    for (turn, at) in [
        (1.0f32, vec2(6.5, 2.5)),
        (3.0, vec2(10.5, 5.5)),
        (2.0, vec2(4.5, 7.5)),
    ] {
        scene
            .renderer
            .create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer)
                    .position(at)
                    .rotation(turn * std::f32::consts::FRAC_PI_2),
            )
            .unwrap();
    }
    scene.draw();
    let count = |colour: [u8; 4]| {
        scene
            .pixels
            .chunks_exact(4)
            .filter(|pixel| *pixel == colour)
            .count()
    };
    assert_eq!((count(RED), count(GREEN)), (9, 9));
    assert_eq!(count(BLUE), (WIDTH * HEIGHT) as usize - 18);
}

#[test]
fn a_frame_buffer_must_hold_its_pixels() {
    let mut pixels = vec![0u8; 16 * 8 * 4 - 1];
    assert!(FrameBuffer::new(&mut pixels, 16, 8, 64).is_err());
    let mut pixels = vec![0u8; 16 * 8 * 4];
    assert!(FrameBuffer::new(&mut pixels, 16, 8, 60).is_err());
    assert!(FrameBuffer::new(&mut pixels, 0, 8, 64).is_err());
    assert!(FrameBuffer::new(&mut pixels, 16, 8, 64).is_ok());
    // A stride too large to multiply is refused, not wrapped around.
    let mut one = [0u8; 4];
    assert!(FrameBuffer::new(&mut one, 1, 2, usize::MAX - 2).is_err());
}

/// An indexed image draws the bytes its colours would as an RGBA image,
/// however it is drawn: the palette loops, the palettes made for a colour
/// effect and the pixel-by-pixel paths small quads keep are one arithmetic.
#[test]
fn an_indexed_image_draws_what_its_colours_would() {
    for backdrop in [false, true] {
        indexed_draws_match_their_colours(backdrop);
    }
}

/// With `backdrop`, the palette is opaque throughout and the large sprite
/// fills the frame, which is what a backdrop is: it is copied without a test,
/// and the bands under it are not cleared first.
fn indexed_draws_match_their_colours(backdrop: bool) {
    use engine_core::{BlendMode, ColorTransform, IndexedImageData, MaskPolicy, Palette};
    const SIZE: (u32, u32) = (48, 24);
    // Opaque colours, colours with some alpha, and index 0 for nothing.
    let bytes: Vec<[u8; 4]> = (0..256u32)
        .map(|index| {
            let alpha = match index % 5 {
                0 if !backdrop => 255 - (index as u8 / 2),
                _ => 255,
            };
            [index as u8, (index * 7) as u8, 255 - index as u8, alpha]
        })
        .collect();
    let colours: Vec<Color> = bytes
        .iter()
        .map(|&[r, g, b, a]| {
            let unit = |byte: u8| byte as f32 / 255.0;
            Color::rgba(unit(r), unit(g), unit(b), unit(a))
        })
        .collect();
    // A large sprite, which gets a made palette, and a small one before it,
    // which does not.
    let large = match backdrop {
        true => (SIZE.0, SIZE.1, vec2(0.0, 0.0)),
        false => (20, 16, vec2(2.0, 3.0)),
    };
    // A small one after it too, which shares the palette made for the large.
    let shapes = [
        (6u32, 5u32, vec2(40.0, 2.0)),
        large,
        (5, 6, vec2(41.0, 16.0)),
    ];
    let mask = match backdrop {
        true => MaskPolicy::Opaque,
        false => MaskPolicy::Index0Transparent,
    };
    let indices = |width: u32, height: u32| {
        (0..width * height)
            .map(|at| (at * 11 % 256) as u8)
            .collect()
    };
    let frame = |indexed: bool, init: &dyn Fn(SpriteInit) -> SpriteInit| {
        let mut soft = SoftRenderer::with_band_rows(3);
        let mut renderer = RuntimeBuilder::new()
            .unwrap()
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: uvec2(SIZE.0, SIZE.1),
                    ..ViewportConfig::default()
                },
                clear_color: Color::rgba(0.2, 0.4, 0.6, 1.0),
                backend_caps: soft.backend_caps(),
            })
            .unwrap();
        let layer = renderer.create_layer(LayerConfig::default()).unwrap();
        for (width, height, position) in shapes {
            let indices: Vec<u8> = indices(width, height);
            let source = if indexed {
                let image = renderer
                    .create_indexed_image(IndexedImageData::new(width, height, indices).unwrap())
                    .unwrap();
                let palette = Palette::from_colors(colours.clone()).unwrap();
                let variant = renderer.palette_variant(image, palette, mask).unwrap();
                SpriteSource::PaletteVariant(variant)
            } else {
                let texel = |index: &u8| match index {
                    0 if !backdrop => [0; 4],
                    _ => bytes[*index as usize],
                };
                let pixels = indices.iter().flat_map(texel).collect();
                let data = ImageData::rgba8(width, height, pixels).unwrap();
                SpriteSource::Image(renderer.create_image(data).unwrap())
            };
            let sprite = init(SpriteInit::new(layer).position(position));
            renderer.create_sprite(source, sprite).unwrap();
        }
        renderer.prepare().unwrap();
        let mut pixels = vec![0u8; (SIZE.0 * SIZE.1 * 4) as usize];
        let mut buffer =
            FrameBuffer::new(&mut pixels, SIZE.0, SIZE.1, SIZE.0 as usize * 4).unwrap();
        let report = soft
            .render(&mut renderer, &mut buffer, LastFrame::Gone)
            .unwrap();
        (pixels, report)
    };
    let tint = Color::rgba(0.5, 1.0, 0.25, 0.75);
    let flash = ColorTransform::identity().add(Color::rgb(0.3, 0.0, 0.1));
    let draws: [(&str, &dyn Fn(SpriteInit) -> SpriteInit); 19] = [
        // Whole-number enlargements, whose runs are all one length, cut by
        // the frame's edges and read both ways.
        ("tripled", &|init| {
            init.scale(vec2(3.0, 3.0)).position(vec2(-7.0, -2.0))
        }),
        ("quadrupled and mirrored", &|init| {
            init.scale(vec2(4.0, 1.0))
                .flip_h(true)
                .position(vec2(50.0, 2.0))
        }),
        ("enlarged by two and a half", &|init| {
            init.scale(vec2(2.5, 1.0)).color_transform(flash)
        }),
        // Weights that leave colour with no coverage at all.
        ("added by weights", &|init| {
            init.blend(BlendMode::alpha_src_dst(1.0, 1.0).unwrap())
        }),
        ("doubled and mirrored", &|init| {
            init.scale(vec2(2.0, 2.0))
                .flip_h(true)
                .position(vec2(44.0, 1.0))
        }),
        ("plain", &|init| init),
        ("coloured", &|init| {
            init.color_mod(Color::rgb(0.5, 1.0, 0.25))
        }),
        ("weighted", &|init| {
            init.blend(BlendMode::alpha_src_dst(0.75, 0.5).unwrap())
                .flip_h(true)
        }),
        ("mirrored", &|init| init.flip_h(true)),
        ("upside down", &|init| init.flip_v(true)),
        ("doubled", &|init| init.scale(vec2(2.0, 2.0))),
        ("squeezed", &|init| init.scale(vec2(0.7, 1.3)).flip_h(true)),
        ("tinted", &|init| init.color_mod(tint)),
        ("tinted and mirrored", &|init| {
            init.color_mod(tint).color_transform(flash).flip_h(true)
        }),
        ("inverted", &|init| {
            init.color_transform(ColorTransform::inverted())
        }),
        ("grey and mirrored", &|init| {
            init.color_transform(ColorTransform::grayscale(0.5))
                .flip_h(true)
        }),
        ("added", &|init| init.blend(BlendMode::Add).color_mod(tint)),
        ("subtracted and doubled", &|init| {
            init.blend(BlendMode::Subtract).scale(vec2(2.0, 2.0))
        }),
        ("replacing", &|init| init.blend(BlendMode::None)),
    ];
    for (name, init) in draws {
        let (indexed, report) = frame(true, init);
        let (colours, _) = frame(false, init);
        assert!(indexed == colours, "{name}, backdrop {backdrop}");
        assert!(
            report
                .census
                .kinds()
                .all(|(_, read, _)| read.starts_with("indexed")),
            "{name}"
        );
    }
}

/// A tinted draw of a premultiplied image is done in integers, within two
/// in 255 of the colour stage.
#[test]
fn a_tint_of_a_premultiplied_image_matches_the_colour_stage() {
    use crate::shade::Shade;
    use engine_core::{AlphaMode, BlendMode, ColorTransform};
    let mut worst = 0;
    for tint in [
        Color::rgba(1.0, 0.0, 0.0, 0.5),
        Color::rgba(0.3, 0.7, 0.9, 1.0),
        Color::rgba(1.0, 1.0, 1.0, 0.37),
    ] {
        let by = [tint.r, tint.g, tint.b, tint.a].map(|value| (value * 255.0 + 0.5) as u8);
        let shade = Shade::new(
            tint,
            ColorTransform::identity(),
            AlphaMode::Premultiplied,
            BlendMode::Alpha,
        );
        for colour in (0..=255u8).step_by(3) {
            for alpha in (0..=255u8).step_by(3) {
                // The second channel is above its alpha, which a texture
                // may hold and the stage limits.
                let texel = [colour.min(alpha), colour, alpha / 2, alpha];
                let mut reference = texel;
                shade.apply(&mut reference);
                let fast = crate::span::multiplied(texel, by);
                for channel in 0..4 {
                    let difference = fast[channel].abs_diff(reference[channel]);
                    assert!(
                        difference <= 2,
                        "{tint:?}: {texel:?} gives {fast:?} against {reference:?}"
                    );
                    worst = worst.max(difference);
                }
            }
        }
    }
    assert!(worst >= 1);

    let mut scene = Scene::new();
    let data = ImageData::premultiplied_rgba8(1, 1, vec![200, 100, 0, 255]).unwrap();
    let image = SpriteSource::Image(scene.renderer.create_image(data).unwrap());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    let sprite = SpriteInit::new(layer)
        .position(vec2(1.0, 1.0))
        .color_mod(Color::rgba(0.5, 1.0, 1.0, 1.0));
    scene.renderer.create_sprite(image, sprite).unwrap();
    assert_eq!(scene.draw().shaded_quads, 0);
    assert_eq!(scene.pixel(1, 1), [100, 100, 0, 255]);
}

/// What a named buffer is remembered to hold depends on where the viewport
/// lands in it and on how its rows are laid out, not only on the quads: a
/// change of either redraws, and a frame nothing changed in draws no quad.
#[test]
fn a_buffer_is_remembered_for_one_viewport_and_one_layout() {
    use engine_core::Projection;
    let mut scene = Scene::new();
    let wide = scene.image(16, 8, [RED; 128].concat());
    let layer = scene.renderer.create_layer(LayerConfig::default()).unwrap();
    scene
        .renderer
        .create_sprite(wide, SpriteInit::new(layer))
        .unwrap();
    let mut kept = vec![0u8; (WIDTH * HEIGHT * 4) as usize + 64 * HEIGHT as usize];
    let mut fresh = kept.clone();
    let viewports = [
        (uvec2(16, 8), Projection::Letterbox, 0),
        (uvec2(15, 8), Projection::Letterbox, 0),
        (uvec2(14, 8), Projection::Letterbox, 0),
        (uvec2(16, 7), Projection::Letterbox, 0),
        (uvec2(5, 4), Projection::IntegerScale, 0),
        (uvec2(5, 4), Projection::Stretch, 0),
        // The same viewport in rows further apart.
        (uvec2(5, 4), Projection::Stretch, 8),
    ];
    for (size, projection, padding) in viewports {
        scene
            .renderer
            .set_logical_viewport(ViewportConfig { size, projection })
            .unwrap();
        let stride = WIDTH as usize * 4 + padding;
        let mut draw = |pixels: &mut [u8], key: Option<u64>| {
            scene.renderer.prepare().unwrap();
            let mut frame = FrameBuffer::new(pixels, WIDTH, HEIGHT, stride).unwrap();
            if let Some(key) = key {
                frame = frame.kept_as(key);
            }
            scene
                .soft
                .render(&mut scene.renderer, &mut frame, LastFrame::Gone)
                .unwrap()
        };
        draw(&mut kept, Some(3));
        fresh.fill(0);
        draw(&mut fresh, None);
        let rows = |pixels: &[u8]| -> Vec<Vec<u8>> {
            let rows = pixels.chunks(stride).take(HEIGHT as usize);
            rows.map(|row| row[..WIDTH as usize * 4].to_vec()).collect()
        };
        assert!(
            rows(&kept) == rows(&fresh),
            "{size} {projection:?} {padding}"
        );
        // Nothing changed: every band is kept, and no quad is a draw.
        let again = draw(&mut kept, Some(3));
        assert_eq!(again.kept_bands, again.bands);
        assert_eq!((again.drawn_quads, again.stats.draw_calls), (0, 0));
    }
}
