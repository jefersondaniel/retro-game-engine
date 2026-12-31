//! Linearly filtered images blend across the seams the engine makes: the
//! joins between an oversized image's tiles, and the edges of a repeat
//! (ADR 0062).
//!
//! Exercise extraction without a GPU, against a model of what the GPU does
//! with what extraction hands it: a bilinear sample between the four nearest
//! texel centres, clamped at the texture's edges. A tiled sprite must show
//! what the same sprite shows untiled, and a repeating mesh what a sample that
//! wraps around the image shows.

use super::*;
use glam::Vec4;

/// RGBA texels that differ from each of their neighbours: red grows across,
/// green down, and blue alternates.
fn distinct_image(width: u32, height: u32) -> Result<ImageData> {
    let pixels = (0..height)
        .flat_map(|y| {
            (0..width).flat_map(move |x| {
                [
                    (20 * x + 7) as u8,
                    (25 * y + 3) as u8,
                    if (x + y) % 2 == 0 { 230 } else { 10 },
                    255,
                ]
            })
        })
        .collect();
    Ok(ImageData::rgba8(width, height, pixels)?.with_filter(TextureFilter::Linear))
}

fn capped_renderer(max: u32) -> Result<Renderer> {
    test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(max, max),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })
}

fn snapshot(texture: &RenderTexture) -> &ImageSnapshot {
    let RenderTexture::Image { snapshot, .. } = texture else {
        panic!("expected an image texture");
    };
    snapshot
}

/// A bilinear sample at texel coordinate `at` of an RGBA texture, where
/// `column` and `row` turn an index past an edge back into one inside it.
fn bilinear(
    texture: &ImageSnapshot,
    at: Vec2,
    column: impl Fn(i64, u32) -> u32,
    row: impl Fn(i64, u32) -> u32,
) -> Vec4 {
    let centre = at - Vec2::splat(0.5);
    let (left, top) = (centre.x.floor(), centre.y.floor());
    let fraction = centre - vec2(left, top);
    let value = |x: i64, y: i64| {
        let start =
            ((row(y, texture.height) * texture.width + column(x, texture.width)) * 4) as usize;
        let channels = &texture.pixels.read()[start..start + 4];
        Vec4::new(
            channels[0] as f32,
            channels[1] as f32,
            channels[2] as f32,
            channels[3] as f32,
        )
    };
    let (x, y) = (left as i64, top as i64);
    let above = value(x, y).lerp(value(x + 1, y), fraction.x);
    let below = value(x, y + 1).lerp(value(x + 1, y + 1), fraction.x);
    above.lerp(below, fraction.y)
}

/// Clamping to the edge (`CLAMP_TO_EDGE`), as every engine texture samples.
fn clamped(index: i64, size: u32) -> u32 {
    index.clamp(0, size as i64 - 1) as u32
}

/// Wrapping around (`REPEAT`), the sample a repeating image should show.
fn wrapped(index: i64, size: u32) -> u32 {
    index.rem_euclid(size as i64) as u32
}

/// How an axis that `wrap` repeats or clamps turns an index past its edge
/// back into one inside it.
fn along(wrap: TextureWrap) -> fn(i64, u32) -> u32 {
    match wrap {
        TextureWrap::Repeat => wrapped,
        TextureWrap::ClampToEdge => clamped,
    }
}

/// What `quad` shows at `point`, if it covers it: the sample at the texel
/// coordinate its corners map there.
fn quad_sample(quad: &RenderQuad, point: Vec2) -> Option<Vec4> {
    let [top_left, top_right, bottom_left, _] = quad.positions;
    let (across, down) = (top_right - top_left, bottom_left - top_left);
    let offset = point - top_left;
    let u = offset.dot(across) / across.length_squared();
    let v = offset.dot(down) / down.length_squared();
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return None;
    }
    let rect = quad.source_rect;
    let at = vec2(
        rect.x as f32 + u * rect.width as f32,
        rect.y as f32 + v * rect.height as f32,
    );
    Some(bilinear(snapshot(&quad.texture), at, clamped, clamped))
}

/// What a frame's quads show at each pixel centre of a `size` screen, in
/// row-major order; `None` where none covers it.
fn shown(quads: &[RenderQuad], size: UVec2) -> Vec<Option<Vec4>> {
    (0..size.y)
        .flat_map(|y| (0..size.x).map(move |x| vec2(x as f32 + 0.5, y as f32 + 0.5)))
        .map(|point| quads.iter().find_map(|quad| quad_sample(quad, point)))
        .collect()
}

/// Every differing pixel of two frames, with what each shows.
fn differences(
    tiled: &[Option<Vec4>],
    whole: &[Option<Vec4>],
) -> Vec<(usize, Option<Vec4>, Option<Vec4>)> {
    tiled
        .iter()
        .zip(whole)
        .enumerate()
        .filter(|(_, (tiled, whole))| match (tiled, whole) {
            (Some(tiled), Some(whole)) => (*tiled - *whole).abs().max_element() > 1e-3,
            (tiled, whole) => tiled.is_some() != whole.is_some(),
        })
        .map(|(index, (tiled, whole))| (index, *tiled, *whole))
        .collect()
}

/// One frame of `init`'s sprite over `source`, made with `renderer`'s caps.
fn frame_of(
    mut renderer: Renderer,
    image: ImageData,
    region: Option<SpriteRegionRect>,
    init: impl Fn(LayerId) -> SpriteInit,
) -> Result<Vec<RenderQuad>> {
    let image = renderer.create_image(image)?;
    let source = match region {
        Some(rect) => {
            let sheet = renderer.create_sprite_sheet(image)?;
            SpriteSource::SpriteRegion(renderer.sprite_region(&sheet, rect)?)
        }
        None => SpriteSource::Image(image),
    };
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(source, init(layer))?;
    Ok(renderer.render_quads())
}

/// A case's name, the part of the image it draws, and how it places it.
type Placement = (
    &'static str,
    Option<SpriteRegionRect>,
    fn(LayerId) -> SpriteInit,
);

#[test]
fn a_tiled_linear_sprite_shows_what_it_shows_untiled() -> Result<()> {
    const SCREEN: UVec2 = uvec2(64, 40);
    // Eleven by seven texels in tiles of at most four: joins both ways.
    let (width, height) = (11, 7);
    let placements: [Placement; 4] = [
        ("enlarged at a fraction of a pixel", None, |layer| {
            SpriteInit::new(layer)
                .position(vec2(2.3, 1.6))
                .scale(vec2(4.6, 3.3))
        }),
        ("flipped both ways", None, |layer| {
            SpriteInit::new(layer)
                // Mirrored around its position: it reaches left and up.
                .position(vec2(50.7, 35.2))
                .scale(vec2(3.4, 4.1))
                .flip_h(true)
                .flip_v(true)
        }),
        ("shrunk", None, |layer| {
            SpriteInit::new(layer)
                .position(vec2(5.2, 4.9))
                .scale_uniform(0.7)
        }),
        (
            "a region across joins, flipped across",
            Some(SpriteRegionRect::new(2, 1, 7, 5)?),
            |layer| {
                SpriteInit::new(layer)
                    .position(vec2(45.4, 0.8))
                    .scale_uniform(5.3)
                    .flip_h(true)
            },
        ),
    ];
    for (case, region, init) in placements {
        let tiled = frame_of(
            capped_renderer(4)?,
            distinct_image(width, height)?,
            region,
            init,
        )?;
        let whole = frame_of(
            test_renderer(RendererConfig::default())?,
            distinct_image(width, height)?,
            region,
            init,
        )?;
        assert!(tiled.len() > 1, "{case}: the capped renderer tiles");
        assert_eq!(whole.len(), 1, "{case}");
        for quad in &tiled {
            let texture = snapshot(&quad.texture);
            assert!(texture.width <= 4 && texture.height <= 4, "{case}");
        }
        let differing = differences(&shown(&tiled, SCREEN), &shown(&whole, SCREEN));
        assert!(differing.is_empty(), "{case}: {differing:?}");
    }
    Ok(())
}

#[test]
fn a_nearest_image_is_tiled_without_borders() -> Result<()> {
    let image = distinct_image(11, 7)?.with_filter(TextureFilter::Nearest);
    let tiled = frame_of(capped_renderer(4)?, image, None, SpriteInit::new)?;
    let rects = tiled
        .iter()
        .map(|quad| {
            let texture = snapshot(&quad.texture);
            (quad.source_rect, uvec2(texture.width, texture.height))
        })
        .collect::<Vec<_>>();
    assert_eq!(rects.len(), 6, "eleven by seven in tiles of four by four");
    for (rect, size) in rects {
        assert_eq!((rect.x, rect.y), (0, 0));
        assert_eq!(uvec2(rect.width, rect.height), size);
    }
    Ok(())
}

/// Along an axis a linear repeat covers whole (its copy has no border
/// there), the texture's size in texels; 0 along the others. The GL backend
/// hands the shader this as `u_repeat_seams`.
fn seam(wrap: TextureWrap, extent: f32, texels: u32) -> f32 {
    match wrap {
        TextureWrap::Repeat if extent >= 1.0 => texels as f32,
        _ => 0.0,
    }
}

/// The shader's two coordinates along one axis and the weight of the second:
/// within half a texel of a seam, the centres of the last texel and the
/// first; elsewhere, the coordinate twice.
fn seam_coordinates(coordinate: f32, texels: f32) -> (f32, f32, f32) {
    let texel = coordinate * texels;
    if texels > 0.0 && (texel < 0.5 || texel > texels - 0.5) {
        let weight = if texel < 0.5 {
            texel + 0.5
        } else {
            texel - (texels - 0.5)
        };
        return ((texels - 0.5) / texels, 0.5 / texels, weight);
    }
    (coordinate, coordinate, 0.0)
}

/// What a repeating mesh shows at `uv`: the sample of its texture at the
/// point one repeat maps `uv` to, as the shader's repeat does: wrapped along
/// an axis that repeats, clamped to the repeat along one that doesn't, and
/// blended by the shader across a seam with no border.
fn repeat_sample(mesh: &RenderMesh, uv: Vec2) -> Vec4 {
    let texture = snapshot(&mesh.texture);
    let rect = mesh.repeat_rect;
    let axis = |wrap, coordinate: f32| match wrap {
        TextureWrap::Repeat => coordinate - coordinate.floor(),
        TextureWrap::ClampToEdge => coordinate.clamp(0.0, 1.0),
    };
    let repeated = vec2(
        axis(mesh.wrap.horizontal, uv.x),
        axis(mesh.wrap.vertical, uv.y),
    );
    let at = vec2(rect.x, rect.y) + repeated * vec2(rect.width, rect.height);
    let size = vec2(texture.width as f32, texture.height as f32);
    let hardware = |at: Vec2| bilinear(texture, at * size, clamped, clamped);
    let (across, down) = (
        seam(mesh.wrap.horizontal, rect.width, texture.width),
        seam(mesh.wrap.vertical, rect.height, texture.height),
    );
    if across == 0.0 && down == 0.0 {
        return hardware(at);
    }
    let (left, right, across_weight) = seam_coordinates(at.x, across);
    let (top, bottom, down_weight) = seam_coordinates(at.y, down);
    let above = hardware(vec2(left, top)).lerp(hardware(vec2(right, top)), across_weight);
    let below = hardware(vec2(left, bottom)).lerp(hardware(vec2(right, bottom)), across_weight);
    above.lerp(below, down_weight)
}

/// A mesh drawing `data` once, repeating as `wrap` says, made by `renderer`.
fn repeating_mesh(mut renderer: Renderer, data: ImageData, wrap: MeshWrap) -> Result<RenderMesh> {
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(data)?;
    renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?).wrap(wrap),
    )?;
    let primitives = renderer.render_primitives();
    let [RenderPrimitive::Mesh(mesh)] = primitives.as_slice() else {
        panic!("expected one mesh");
    };
    Ok(mesh.clone())
}

/// `width` by `height` texels of [`distinct_image`], as a snapshot to sample.
fn original(width: u32, height: u32) -> Result<ImageSnapshot> {
    Ok(ImageSnapshot {
        changes: Default::default(),
        id: 0,
        revision: 0,
        width,
        height,
        pixels: distinct_image(width, height)?.pixels().to_vec().into(),
    })
}

/// Checks `mesh` against a bilinear sample of the image that wraps or clamps
/// as `wrap` says, beside each edge of a repeat and inside it, in several
/// repeats.
fn assert_repeats(case: &str, mesh: &RenderMesh, image: &ImageSnapshot, wrap: MeshWrap) {
    let size = vec2(image.width as f32, image.height as f32);
    for u in [0.01, 0.2, 0.5, 0.99, 1.0, 1.03, -0.02, 2.97] {
        for v in [0.03, 0.5, 0.98, 1.01, -0.04] {
            let uv = vec2(u, v);
            let expected = bilinear(
                image,
                uv * size,
                along(wrap.horizontal),
                along(wrap.vertical),
            );
            let actual = repeat_sample(mesh, uv);
            assert!(
                (actual - expected).abs().max_element() < 1e-2,
                "{case}, {wrap:?}, at {uv}: {actual} for {expected}"
            );
        }
    }
}

#[test]
fn a_repeating_linear_mesh_blends_its_seams_at_the_texture_size_limit() -> Result<()> {
    const LIMIT: u32 = 8;
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
    let down = MeshWrap::new(TextureWrap::ClampToEdge, TextureWrap::Repeat);
    // Room for a border both ways, only one way, or neither; and a repeating
    // axis beside a clamped one that fills the limit.
    for (width, height) in [
        (LIMIT - 2, LIMIT - 2),
        (LIMIT - 1, LIMIT - 1),
        (LIMIT, LIMIT),
        (LIMIT - 2, LIMIT),
        (LIMIT, LIMIT - 1),
        (LIMIT - 1, 3),
    ] {
        for wrap in [MeshWrap::REPEAT, across, down] {
            let case = format!("{width}x{height} under {LIMIT}");
            let mesh = repeating_mesh(
                capped_renderer(LIMIT)?,
                distinct_image(width, height)?,
                wrap,
            )?;
            let texture = snapshot(&mesh.texture);
            assert!(
                texture.width <= LIMIT && texture.height <= LIMIT,
                "{case}: a copy within the limit"
            );
            assert_repeats(&case, &mesh, &original(width, height)?, wrap);
        }
    }
    Ok(())
}

#[test]
fn a_repeating_linear_mesh_blends_across_the_repeat_and_not_across_a_clamped_edge() -> Result<()> {
    let wraps = [
        MeshWrap::REPEAT,
        MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge),
        MeshWrap::new(TextureWrap::ClampToEdge, TextureWrap::Repeat),
    ];
    // Sizes that are powers of two and sizes that aren't, packed in an atlas
    // page with other images and on their own, repeating both ways or one.
    for (width, height) in [(2, 2), (3, 5), (4, 1)] {
        for (packed, wrap) in [false, true]
            .into_iter()
            .flat_map(|packed| wraps.map(|wrap| (packed, wrap)))
        {
            let mut renderer = test_renderer(RendererConfig::default())?;
            let layer = renderer.create_layer(LayerConfig::default())?;
            let data = distinct_image(width, height)?;
            let image = if packed {
                let atlas = renderer.create_atlas()?;
                renderer.create_image_in(atlas, distinct_image(6, 6)?)?;
                renderer.create_image_in(atlas, data)?
            } else {
                renderer.create_image(data)?
            };
            renderer.create_mesh(
                MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?).wrap(wrap),
            )?;
            let primitives = renderer.render_primitives();
            let [RenderPrimitive::Mesh(mesh)] = primitives.as_slice() else {
                panic!("expected one mesh");
            };
            let case = format!("{width}x{height}, packed {packed}");
            assert_repeats(&case, mesh, &original(width, height)?, wrap);
        }
    }
    Ok(())
}

#[test]
fn a_repeating_nearest_mesh_samples_its_image_as_before() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(distinct_image(3, 5)?.with_filter(TextureFilter::Nearest))?;
    renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .wrap(TextureWrap::Repeat),
    )?;
    let primitives = renderer.render_primitives();
    let [RenderPrimitive::Mesh(mesh)] = primitives.as_slice() else {
        panic!("expected one mesh");
    };
    let texture = snapshot(&mesh.texture);
    assert_eq!(Some(texture.id), renderer.image_texture_id(image));
    assert_eq!(mesh.repeat_rect, UvRect::WHOLE);
    Ok(())
}
