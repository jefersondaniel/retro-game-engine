//! Whole frames with meshes in them, drawn from a real `Renderer`: against
//! the sprites that should give the same bytes, and against the texel the
//! GL hosts' shader would pick.

use super::*;
use engine_core::host::RuntimeBuilder;
use engine_core::{
    vec2, BlendMode, ColorTransform, Image, ImageData, IndexedImageData, LayerConfig, LayerId,
    MaskPolicy, MeshGeometry, MeshInit, MeshSource, MeshVertex, MeshWrap, Palette, RendererConfig,
    SpriteInit, SpriteSource, TextureWrap, ViewportConfig,
};

const WIDTH: u32 = 40;
const HEIGHT: u32 = 24;

struct Scene {
    renderer: Renderer,
    soft: SoftRenderer,
    layer: LayerId,
    pixels: Vec<u8>,
}

impl Scene {
    fn new(band_rows: u32, threads: u32) -> Self {
        let mut soft = SoftRenderer::with_band_rows(band_rows);
        soft.set_threads(threads);
        let mut renderer = RuntimeBuilder::new()
            .unwrap()
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: uvec2(WIDTH, HEIGHT),
                    ..ViewportConfig::default()
                },
                clear_color: Color::rgba(0.2, 0.4, 0.6, 1.0),
                backend_caps: soft.backend_caps(),
            })
            .unwrap();
        let layer = renderer.create_layer(LayerConfig::default()).unwrap();
        Self {
            renderer,
            soft,
            layer,
            pixels: vec![0x55; (WIDTH * HEIGHT * 4) as usize],
        }
    }

    fn draw(&mut self, kept_as: Option<u64>) -> FrameReport {
        self.renderer.prepare().unwrap();
        let mut frame =
            FrameBuffer::new(&mut self.pixels, WIDTH, HEIGHT, WIDTH as usize * 4).unwrap();
        if let Some(key) = kept_as {
            frame = frame.kept_as(key);
        }
        self.soft
            .render(&mut self.renderer, &mut frame, LastFrame::Gone)
            .unwrap()
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * WIDTH + x) * 4) as usize;
        self.pixels[start..start + 4].try_into().unwrap()
    }

    /// An image whose texel `(x, y)` is `texel(x, y)`.
    fn image(&mut self, width: u32, height: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let pixels = (0..width * height)
            .flat_map(|at| texel(at % width, at / width))
            .collect();
        let data = ImageData::rgba8(width, height, pixels).unwrap();
        self.renderer.create_image(data).unwrap()
    }
}

/// Texels that are all different, some of them translucent.
fn mixed(x: u32, y: u32) -> [u8; 4] {
    let alpha = match (x + y) % 3 {
        0 => 255,
        1 => 140,
        _ => 0,
    };
    [
        (x * 37 + 20) as u8,
        (y * 53 + 10) as u8,
        (x * y * 7) as u8,
        alpha,
    ]
}

/// Opaque texels that say where they are: red the column, green the row.
fn placed(x: u32, y: u32) -> [u8; 4] {
    [x as u8 * 10, y as u8 * 10, 99, 255]
}

fn vertex(x: f32, y: f32, u: f32, v: f32) -> MeshVertex {
    MeshVertex::new(vec2(x, y), vec2(u, v), Color::WHITE)
}

/// The two triangles of the rectangle from `(0, 0)` to `size`, showing
/// texture coordinates `from` at its top left to `to` at its bottom right.
fn rectangle(size: (f32, f32), from: (f32, f32), to: (f32, f32)) -> MeshGeometry {
    halves(size, from, to, true)
}

/// `rectangle`, with its two triangles one after the other, which the
/// renderer draws as one rectangle, or with a triangle of no area between
/// them, which makes it draw each on its own.
fn halves(size: (f32, f32), from: (f32, f32), to: (f32, f32), together: bool) -> MeshGeometry {
    let corners = vec![
        vertex(0.0, 0.0, from.0, from.1),
        vertex(size.0, 0.0, to.0, from.1),
        vertex(size.0, size.1, to.0, to.1),
        vertex(0.0, size.1, from.0, to.1),
    ];
    let indices = match together {
        true => vec![0, 1, 2, 0, 2, 3],
        false => vec![0, 1, 2, 0, 0, 0, 0, 2, 3],
    };
    MeshGeometry::indexed_triangles(corners, indices).unwrap()
}

/// A mesh that is a sprite's rectangle draws the sprite's bytes: every
/// texture kind, colour path and blend a quad has, at whole and fractional
/// places, enlarged, and mirrored where the two rules for a tie agree.
#[test]
fn a_mesh_of_a_sprites_rectangle_draws_what_the_sprite_does() {
    const SIZE: (u32, u32) = (6, 5);
    let fade = Color::rgba(1.0, 1.0, 1.0, 0.5);
    let tint = Color::rgba(0.9, 0.4, 0.7, 0.8);
    let flash = ColorTransform::identity().add(Color::rgb(0.3, 0.2, 0.1));
    let grey = ColorTransform::identity().desaturate(1.0);
    type Style = (Color, ColorTransform, BlendMode);
    let styles: [Style; 8] = [
        (Color::WHITE, ColorTransform::identity(), BlendMode::Alpha),
        (fade, ColorTransform::identity(), BlendMode::Alpha),
        (tint, ColorTransform::identity(), BlendMode::Alpha),
        (Color::WHITE, flash, BlendMode::Alpha),
        (tint, grey, BlendMode::Alpha),
        (Color::WHITE, ColorTransform::identity(), BlendMode::Add),
        (tint, ColorTransform::identity(), BlendMode::Subtract),
        (Color::WHITE, flash, BlendMode::Multiply),
    ];
    let places = [
        (vec2(3.0, 2.0), 1.0, false),
        (vec2(5.25, 3.5), 1.0, false),
        (vec2(2.0, 1.0), 3.0, false),
        (vec2(1.75, 0.25), 2.5, false),
        (vec2(4.0, 6.0), 1.0, true),
        (vec2(7.0, 2.0), 4.0, true),
    ];
    for (indexed, together) in [(false, true), (true, true), (false, false), (true, false)] {
        for (style, &(color, transform, blend)) in styles.iter().enumerate() {
            for &(position, scale, mirrored) in &places {
                let frame = |as_mesh: bool| {
                    let mut scene = Scene::new(3, 1);
                    let (sprite, mesh) = match indexed {
                        false => {
                            let image = scene.image(SIZE.0, SIZE.1, mixed);
                            (SpriteSource::Image(image), MeshSource::Image(image))
                        }
                        true => {
                            let indices = (0..SIZE.0 * SIZE.1).map(|at| (at * 11 % 256) as u8);
                            let data = IndexedImageData::new(SIZE.0, SIZE.1, indices.collect());
                            let image = scene.renderer.create_indexed_image(data.unwrap()).unwrap();
                            let colours = (0..256u32).map(|index| {
                                let [r, g, b, a] =
                                    mixed(index, index / 7).map(|byte| byte as f32 / 255.0);
                                Color::rgba(r, g, b, a)
                            });
                            let palette =
                                Palette::from_colors(colours.collect::<Vec<_>>()).unwrap();
                            let variant = scene
                                .renderer
                                .palette_variant(image, palette, MaskPolicy::Index0Transparent)
                                .unwrap();
                            (
                                SpriteSource::PaletteVariant(variant),
                                MeshSource::PaletteVariant(variant),
                            )
                        }
                    };
                    let size = (SIZE.0 as f32 * scale, SIZE.1 as f32 * scale);
                    if as_mesh {
                        let (from, to) = match mirrored {
                            true => ((1.0, 0.0), (0.0, 1.0)),
                            false => ((0.0, 0.0), (1.0, 1.0)),
                        };
                        let geometry = halves(size, from, to, together);
                        let init = MeshInit::new(scene.layer, mesh, geometry)
                            .position(position)
                            .color_mod(color)
                            .color_transform(transform)
                            .blend(blend);
                        scene.renderer.create_mesh(init).unwrap();
                    } else {
                        // A sprite mirrors about its origin: moved over, it
                        // covers the same pixels.
                        let position = match mirrored {
                            true => position + vec2(size.0, 0.0),
                            false => position,
                        };
                        let init = SpriteInit::new(scene.layer)
                            .position(position)
                            .scale(vec2(scale, scale))
                            .flip_h(mirrored)
                            .color_mod(color)
                            .color_transform(transform)
                            .blend(blend);
                        scene.renderer.create_sprite(sprite, init).unwrap();
                    }
                    let report = scene.draw(None);
                    assert!(report.pixels > 20, "the scene draws");
                    if as_mesh {
                        let triangles = if together { 1 } else { 2 };
                        assert_eq!(report.mesh_triangles, triangles);
                    }
                    scene.pixels
                };
                assert!(
                    frame(true) == frame(false),
                    "indexed {indexed}, as one {together}, style {style}, at {position:?} \
                     x{scale}, mirrored {mirrored}"
                );
            }
        }
    }
}

/// Past the edge of its texture, a mesh shows it again along an axis that
/// repeats and its edge along one that does not; each pixel shows the texel
/// the coordinate at its centre is in.
#[test]
fn a_mesh_repeats_or_stays_at_the_edge_past_its_texture() {
    const SIZE: (u32, u32) = (4, 2);
    for (across, down) in [(true, false), (false, true), (true, true), (false, false)] {
        for mirrored in [false, true] {
            let mut scene = Scene::new(3, 1);
            let image = scene.image(SIZE.0, SIZE.1, placed);
            // A texel a pixel: from a texel and a quarter before the texture
            // to well past it, both ways.
            let (wide, high) = (30.0, 9.0);
            let (first_u, first_v) = (-1.25, -1.5);
            let (mut from, mut to) = (
                (first_u / SIZE.0 as f32, first_v / SIZE.1 as f32),
                (
                    (first_u + wide) / SIZE.0 as f32,
                    (first_v + high) / SIZE.1 as f32,
                ),
            );
            if mirrored {
                std::mem::swap(&mut from.0, &mut to.0);
            }
            let wrap = |repeats: bool| match repeats {
                true => TextureWrap::Repeat,
                false => TextureWrap::ClampToEdge,
            };
            let init = MeshInit::new(
                scene.layer,
                MeshSource::Image(image),
                rectangle((wide, high), from, to),
            )
            .position(vec2(2.0, 3.0))
            .wrap(MeshWrap::new(wrap(across), wrap(down)));
            scene.renderer.create_mesh(init).unwrap();
            scene.draw(None);
            let texel = |coordinate: f32, size: u32, repeats: bool| {
                let whole = coordinate.floor() as i32;
                match repeats {
                    true => whole.rem_euclid(size as i32) as u32,
                    false => whole.clamp(0, size as i32 - 1) as u32,
                }
            };
            for y in 0..high as u32 {
                for x in 0..wide as u32 {
                    let along = match mirrored {
                        true => first_u + wide - (x as f32 + 0.5),
                        false => first_u + x as f32 + 0.5,
                    };
                    let expected = placed(
                        texel(along, SIZE.0, across),
                        texel(first_v + y as f32 + 0.5, SIZE.1, down),
                    );
                    assert_eq!(
                        scene.pixel(2 + x, 3 + y),
                        expected,
                        "({x}, {y}), repeating ({across}, {down}), mirrored {mirrored}"
                    );
                }
            }
        }
    }
}

/// A mesh seen in perspective shows each pixel the texel the shader would:
/// coordinates weighted by `1 / w`, across a row and down the frame.
#[test]
fn a_mesh_in_perspective_shows_the_texels_the_shader_would() {
    const TEXELS: u32 = 16;
    for along_rows in [true, false] {
        let mut scene = Scene::new(2, 1);
        // A strip of texels, along the way the weight changes.
        let image = match along_rows {
            true => scene.image(TEXELS, 1, placed),
            false => scene.image(1, TEXELS, placed),
        };
        let (wide, high) = (32.0f32, 20.0f32);
        // The weight is 1 at one side and 3 at the other.
        let mut corners = [
            vertex(0.0, 0.0, 0.0, 0.0),
            vertex(wide, 0.0, 1.0, 0.0),
            vertex(wide, high, 1.0, 1.0),
            vertex(0.0, high, 0.0, 1.0),
        ];
        let far = match along_rows {
            true => [1, 2],
            false => [2, 3],
        };
        for corner in far {
            corners[corner].w = 3.0;
        }
        let geometry = MeshGeometry::indexed_triangles(corners.to_vec(), vec![0, 1, 2, 0, 2, 3]);
        let init = MeshInit::new(scene.layer, MeshSource::Image(image), geometry.unwrap())
            .position(vec2(4.0, 2.0));
        scene.renderer.create_mesh(init).unwrap();
        scene.draw(None);
        let mut checked = 0;
        for y in 0..high as u32 {
            for x in 0..wide as u32 {
                // How far along, on the frame, and what that is of the strip.
                let on_frame = match along_rows {
                    true => (x as f32 + 0.5) / wide,
                    false => (y as f32 + 0.5) / high,
                };
                let weighted = on_frame / 3.0;
                let along = weighted / (1.0 - on_frame + weighted) * TEXELS as f32;
                if (along - along.round()).abs() < 0.01 {
                    continue;
                }
                let expected = match along_rows {
                    true => placed(along as u32, 0),
                    false => placed(0, along as u32),
                };
                assert_eq!(
                    scene.pixel(4 + x, 2 + y),
                    expected,
                    "({x}, {y}), rows {along_rows}"
                );
                checked += 1;
            }
        }
        assert!(checked > 500);
    }
}

/// Corners of one colour are a tint, and draw what a tinted sprite does;
/// corners that differ shade from one to the other.
#[test]
fn vertex_colours_tint_and_shade() {
    let white = |_, _| [255, 255, 255, 255];
    let tint = Color::rgba(0.2, 0.9, 0.5, 0.6);
    let frame = |as_mesh: bool| {
        let mut scene = Scene::new(3, 1);
        let image = scene.image(8, 8, mixed);
        if as_mesh {
            let mut geometry = rectangle((8.0, 8.0), (0.0, 0.0), (1.0, 1.0))
                .vertices()
                .to_vec();
            for vertex in &mut geometry {
                vertex.color = tint;
            }
            let geometry = MeshGeometry::indexed_triangles(geometry, vec![0, 1, 2, 0, 2, 3]);
            let init = MeshInit::new(scene.layer, MeshSource::Image(image), geometry.unwrap());
            scene
                .renderer
                .create_mesh(init.position(vec2(5.0, 4.0)))
                .unwrap();
        } else {
            let init = SpriteInit::new(scene.layer)
                .position(vec2(5.0, 4.0))
                .color_mod(tint);
            scene
                .renderer
                .create_sprite(SpriteSource::Image(image), init)
                .unwrap();
        }
        let report = scene.draw(None);
        assert_eq!(report.shaded_quads, 0);
        scene.pixels
    };
    assert!(frame(true) == frame(false));

    // Black on the left to white on the right, over an opaque white image,
    // replacing the frame: each pixel is the colour at its centre.
    let mut scene = Scene::new(3, 1);
    let image = scene.image(2, 2, white);
    let wide = 32.0;
    let mut corners = rectangle((wide, 6.0), (0.0, 0.0), (1.0, 1.0))
        .vertices()
        .to_vec();
    for corner in [0, 3] {
        corners[corner].color = Color::rgba(0.0, 0.0, 0.0, 1.0);
    }
    let geometry = MeshGeometry::indexed_triangles(corners, vec![0, 1, 2, 0, 2, 3]).unwrap();
    let init = MeshInit::new(scene.layer, MeshSource::Image(image), geometry)
        .position(vec2(4.0, 3.0))
        .blend(BlendMode::None);
    scene.renderer.create_mesh(init).unwrap();
    scene.draw(None);
    for y in 0..6 {
        for x in 0..wide as u32 {
            let expected = ((x as f32 + 0.5) / wide * 255.0).round() as i32;
            let [red, green, blue, alpha] = scene.pixel(4 + x, 3 + y);
            assert!(
                (red as i32 - expected).abs() <= 1,
                "({x}, {y}): {red} for {expected}"
            );
            assert_eq!((green, blue, alpha), (red, red, 255));
        }
    }
}

/// A frame with meshes in it is the same bytes whatever the band height and
/// the thread count; a mesh that did not change keeps its bands, and one
/// whose vertices were edited is drawn again.
#[test]
fn meshes_are_drawn_the_same_in_any_bands_and_kept_when_unchanged() {
    let build = |band_rows: u32, threads: u32| {
        let mut scene = Scene::new(band_rows, threads);
        let image = scene.image(8, 4, mixed);
        let source = MeshSource::Image(image);
        // A strip that repeats across the frame.
        let strip = rectangle((WIDTH as f32, 6.0), (-0.3, 0.0), (2.9, 1.0));
        let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
        let init = MeshInit::new(scene.layer, source, strip).wrap(across);
        scene
            .renderer
            .create_mesh(init.position(vec2(0.0, 16.0)))
            .unwrap();
        // A fan of slanted triangles, some of whose corners are coloured.
        let mut fan = vec![vertex(12.0, 8.0, 0.5, 0.5)];
        for step in 0..7 {
            let turn = step as f32 * 1.05;
            let (x, y) = (12.0 + turn.cos() * 11.0, 8.0 + turn.sin() * 7.5);
            let mut corner = vertex(x, y, turn.cos() * 0.5 + 0.5, turn.sin() * 0.5 + 0.5);
            if step % 3 == 0 {
                corner.color = Color::rgba(1.0, 0.3, 0.2, 0.7);
            }
            fan.push(corner);
        }
        let indices = (1..7).flat_map(|step| [0, step, step + 1]).collect();
        let fan = MeshGeometry::indexed_triangles(fan, indices).unwrap();
        let fan = scene
            .renderer
            .create_mesh(MeshInit::new(scene.layer, source, fan).blend(BlendMode::Add))
            .unwrap();
        // A card in perspective.
        let mut card = rectangle((12.0, 12.0), (0.0, 0.0), (1.0, 1.0))
            .vertices()
            .to_vec();
        card[1].w = 2.5;
        card[2].w = 1.5;
        let card = MeshGeometry::indexed_triangles(card, vec![0, 1, 2, 0, 2, 3]).unwrap();
        let init = MeshInit::new(scene.layer, source, card).position(vec2(26.0, 1.0));
        scene.renderer.create_mesh(init).unwrap();
        (scene, fan)
    };
    let whole = {
        let (mut scene, _) = build(HEIGHT, 1);
        let report = scene.draw(None);
        assert_eq!(report.stats.primitive_counts.meshes, 3);
        assert_eq!((report.drawn_meshes, report.stats.draw_calls), (3, 3));
        // The strip's two triangles are drawn as one rectangle.
        assert_eq!(report.mesh_triangles, 9);
        assert!(report.pixels > 500, "the scene covers much of the frame");
        scene.pixels
    };
    for band_rows in [1, 2, 3, 5] {
        for threads in [1, 2] {
            for _ in 0..if threads == 2 { 10 } else { 1 } {
                let (mut scene, _) = build(band_rows, threads);
                scene.draw(None);
                assert!(
                    scene.pixels == whole,
                    "{band_rows} rows a band, {threads} threads"
                );
            }
        }
    }

    let (mut scene, fan) = build(2, 1);
    scene.draw(Some(4));
    let again = scene.draw(Some(4));
    assert_eq!(again.kept_bands, again.bands, "nothing changed");
    assert_eq!((again.drawn_meshes, again.pixels), (0, 0));
    assert!(scene.pixels == whole);
    // An edit that changes nothing keeps them too.
    scene.renderer.update_mesh_vertices(fan, |_| {}).unwrap();
    assert_eq!(scene.draw(Some(4)).kept_bands, again.bands);
    // One that moves a corner redraws the fan's bands and no others.
    scene
        .renderer
        .update_mesh_vertices(fan, |vertices| vertices[0].position.x += 1.0)
        .unwrap();
    let edited = scene.draw(Some(4));
    assert!(edited.kept_bands > 0 && edited.kept_bands < edited.bands);
    let kept = std::mem::take(&mut scene.pixels);
    scene.pixels = vec![0; kept.len()];
    scene.draw(None);
    assert!(
        scene.pixels == kept,
        "the kept frame is the frame drawn whole"
    );
    assert!(kept != whole);
}

/// A mesh drawing one image of a sheet stays inside it: a coordinate at the
/// very end of its part shows the part's last texel, never the first texel
/// of the image beside it.
#[test]
fn a_mesh_on_part_of_a_sheet_never_shows_its_neighbour() {
    use engine_core::SpriteRegionRect;
    let mut scene = Scene::new(3, 1);
    // Four columns that say which they are; the mesh draws the middle two.
    let sheet_image = scene.image(4, 2, placed);
    let sheet = scene.renderer.create_sprite_sheet(sheet_image).unwrap();
    let rect = SpriteRegionRect::new(1, 0, 2, 2).unwrap();
    let region = scene.renderer.sprite_region(&sheet, rect).unwrap();
    // Every corner at the end of the part across, and at its end down.
    let init = MeshInit::new(
        scene.layer,
        MeshSource::SpriteRegion(region),
        rectangle((6.0, 4.0), (1.0, 1.0), (1.0, 1.0)),
    );
    scene
        .renderer
        .create_mesh(init.position(vec2(3.0, 2.0)))
        .unwrap();
    // And one drawn as it is, mirrored, whose first pixel is at that end.
    let init = MeshInit::new(
        scene.layer,
        MeshSource::SpriteRegion(region),
        rectangle((2.0, 2.0), (1.0, 0.0), (0.0, 1.0)),
    );
    scene
        .renderer
        .create_mesh(init.position(vec2(20.0, 2.0)))
        .unwrap();
    scene.draw(None);
    for y in 0..4 {
        for x in 0..6 {
            assert_eq!(scene.pixel(3 + x, 2 + y), placed(2, 1), "({x}, {y})");
        }
    }
    assert_eq!(scene.pixel(20, 2), placed(2, 0));
    assert_eq!(scene.pixel(21, 2), placed(1, 0));
}

/// Two triangles are drawn as one rectangle only when the fourth corner
/// shows exactly what the first triangle's mapping gives it: the nearest
/// number below it is another mapping, and can be another texel. Far along
/// a repeating texture, where a number's neighbours are further apart, it
/// is one.
#[test]
fn a_rectangle_whose_halves_differ_is_two_triangles() {
    // The start of a texel, 500 repeats of two columns along.
    const START: f32 = 500.5;
    let draw = |fourth: f32| {
        let mut scene = Scene::new(3, 1);
        let image = scene.image(2, 1, placed);
        // Split from the top right to the bottom left; the first triangle
        // shows that one place throughout.
        let corners = vec![
            vertex(0.0, 0.0, START, 0.5),
            vertex(2.0, 0.0, START, 0.5),
            vertex(0.0, 2.0, START, 0.5),
            vertex(2.0, 2.0, fourth, 0.5),
        ];
        let geometry = MeshGeometry::indexed_triangles(corners, vec![0, 1, 2, 1, 3, 2]).unwrap();
        let init = MeshInit::new(scene.layer, MeshSource::Image(image), geometry)
            .wrap(MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge));
        scene
            .renderer
            .create_mesh(init.position(vec2(4.0, 4.0)))
            .unwrap();
        let report = scene.draw(None);
        (report.mesh_triangles, scene.pixel(5, 5))
    };
    assert_eq!(draw(START), (1, placed(1, 0)));
    // The pixel in the second triangle is then short of that texel.
    let below = f32::from_bits(START.to_bits() - 1);
    assert_eq!(draw(below), (2, placed(0, 0)));
}

/// A mesh none of whose triangles holds a pixel centre is a primitive, and
/// not a draw call.
#[test]
fn a_mesh_between_pixel_centres_is_not_a_draw() {
    let mut scene = Scene::new(3, 1);
    let image = scene.image(2, 2, placed);
    let corners = vec![
        vertex(0.0, 0.125, 0.0, 0.0),
        vertex(2.0, 2.125, 1.0, 0.0),
        vertex(2.0, 2.25, 1.0, 1.0),
    ];
    let geometry = MeshGeometry::indexed_triangles(corners, vec![0, 1, 2]).unwrap();
    let init = MeshInit::new(scene.layer, MeshSource::Image(image), geometry);
    scene
        .renderer
        .create_mesh(init.position(vec2(3.0, 3.0)))
        .unwrap();
    let report = scene.draw(None);
    assert_eq!(report.stats.primitive_counts.meshes, 1);
    assert_eq!((report.drawn_meshes, report.stats.draw_calls), (0, 0));
    assert_eq!((report.spans, report.pixels), (0, 0));
}

/// Where a pixel's coordinate is exactly on the edge between two texels
/// and the step to it is not a number fixed point holds (a third of a texel
/// a pixel), a mesh shows what a sprite of the same picture shows there.
/// Which of the two texels that is, is within the millionth of a texel
/// stepping is good to (`quad.rs`), for both.
#[test]
fn a_mesh_and_a_sprite_agree_on_a_texels_edge() {
    let columns = |what: u8| {
        let mut scene = Scene::new(3, 1);
        let image = scene.image(2, 1, placed);
        match what {
            0 => {
                let init = SpriteInit::new(scene.layer)
                    .position(vec2(0.5, 2.0))
                    .scale(vec2(3.0, 3.0));
                scene
                    .renderer
                    .create_sprite(SpriteSource::Image(image), init)
                    .unwrap();
            }
            1 => {
                let init = MeshInit::new(
                    scene.layer,
                    MeshSource::Image(image),
                    rectangle((6.0, 3.0), (0.0, 0.0), (1.0, 1.0)),
                );
                scene
                    .renderer
                    .create_mesh(init.position(vec2(0.5, 2.0)))
                    .unwrap();
            }
            _ => {
                for (x, from, to) in [(0.5, 0.0, 0.5), (3.5, 0.5, 1.0)] {
                    let init = MeshInit::new(
                        scene.layer,
                        MeshSource::Image(image),
                        rectangle((3.0, 3.0), (from, 0.0), (to, 1.0)),
                    );
                    scene
                        .renderer
                        .create_mesh(init.position(vec2(x, 2.0)))
                        .unwrap();
                }
            }
        }
        scene.draw(None);
        (0..8)
            .map(|x| match scene.pixel(x, 3) {
                pixel if pixel == placed(0, 0) => '0',
                pixel if pixel == placed(1, 0) => '1',
                _ => '.',
            })
            .collect::<String>()
    };
    let (sprite, mesh) = (columns(0), columns(1));
    assert_eq!(sprite, mesh);
    // Three pixels a texel but for the one on the edge.
    assert!(mesh.starts_with("000") && mesh.ends_with("11.."), "{mesh}");
}
