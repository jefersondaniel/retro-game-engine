//! Scenes for the paths the first ones leave out: atlas neighbors,
//! tiles, host limits, whole-run culling and unusual text.

use super::*;

/// Images packed in atlases, so that neighboring sprites share one page and
/// differ only in what else tells their textures apart: filter, alpha mode,
/// a sprite region's place on the page, or, on an indexed page, the palette
/// row. The frames give variants new palettes and add images to the color
/// atlas, which changes its page under the drawn sprites.
pub(super) fn atlas_variants_scene(renderer: &mut Renderer) -> Update {
    let colored = layer(renderer, 0);
    let paletted = layer(renderer, 1);
    let atlas = renderer.create_atlas().expect("atlas");
    let nearest = renderer
        .create_image_in(atlas, rgba_image(6, 5, 80))
        .expect("image");
    let linear = renderer
        .create_image_in(
            atlas,
            rgba_image(7, 5, 81).with_filter(TextureFilter::Linear),
        )
        .expect("image");
    let premultiplied = renderer
        .create_image_in(
            atlas,
            ImageData::premultiplied_rgba8(5, 6, pixels(5, 6, 82)).expect("image"),
        )
        .expect("image");
    let sheet_image = renderer
        .create_image_in(atlas, rgba_image(24, 16, 83))
        .expect("image");
    let sheet = renderer.create_sprite_sheet(sheet_image).expect("sheet");
    let regions: Vec<_> = [(3, 2, 9, 7), (12, 5, 10, 9)]
        .into_iter()
        .map(|(x, y, width, height)| {
            renderer
                .sprite_region(
                    &sheet,
                    SpriteRegionRect::new(x, y, width, height).expect("rect"),
                )
                .expect("region")
        })
        .collect();
    let sources = [
        SpriteSource::Image(nearest),
        SpriteSource::Image(linear),
        SpriteSource::Image(nearest),
        SpriteSource::Image(premultiplied),
        SpriteSource::Image(premultiplied),
        SpriteSource::SpriteRegion(regions[0]),
        SpriteSource::Image(nearest),
        SpriteSource::SpriteRegion(regions[1]),
        SpriteSource::Image(linear),
    ];
    let mut colored_sprites = Vec::new();
    for (index, source) in sources.into_iter().enumerate() {
        colored_sprites.push(
            renderer
                .create_sprite(
                    source,
                    SpriteInit::new(colored)
                        .z(index as i32)
                        .position(vec2(4.0 + index as f32 * 11.0, 6.0 + (index % 2) as f32)),
                )
                .expect("sprite"),
        );
    }

    let indexed_atlas = renderer
        .create_atlas_with(AtlasConfig {
            page_size: AtlasConfig::SMALLEST_PAGE_SIZE,
        })
        .expect("atlas");
    let first = renderer
        .create_indexed_image_in(indexed_atlas, indexed(8, 6, 84))
        .expect("indexed");
    let second = renderer
        .create_indexed_image_in(indexed_atlas, indexed(6, 8, 85))
        .expect("indexed");
    let variants: Vec<_> = [(first, 3), (first, 4), (second, 3), (second, 5)]
        .into_iter()
        .map(|(image, seed)| {
            renderer
                .palette_variant(image, palette(seed), MaskPolicy::Index0Transparent)
                .expect("variant")
        })
        .collect();
    for (index, variant) in [0, 1, 2, 3, 0, 3].into_iter().enumerate() {
        renderer
            .create_sprite(
                SpriteSource::PaletteVariant(variants[variant]),
                SpriteInit::new(paletted)
                    .z(index as i32)
                    .position(vec2(6.0 + index as f32 * 10.0, 50.0)),
            )
            .expect("sprite");
    }
    Box::new(move |renderer, frame| match frame {
        1 => renderer
            .update_palette_variant(variants[1], palette(6))
            .expect("palette"),
        2 => renderer
            .update_sprite(
                colored_sprites[4],
                SpriteMutation::new().position(vec2(40.0, 30.0)),
            )
            .expect("update"),
        3 => {
            // The page grows under the drawn sprites.
            for seed in 0..6 {
                renderer
                    .create_image_in(atlas, rgba_image(40, 40, 86 + seed))
                    .expect("image");
            }
        }
        4 => renderer
            .update_palette_variant(variants[3], palette(7))
            .expect("palette"),
        _ => {}
    })
}

/// The largest texture this scene's host allows: smaller than its images,
/// which therefore draw as tiles, and too small for a repeating 8 x 8
/// image's wrapped border, so its meshes need seams.
pub(super) const TILED_MAX_TEXTURE_SIZE: u32 = 8;

/// Sprites over images larger than a texture, drawn as tiles, one of them
/// partly culled; repeating meshes that need seams and differ only in
/// wrap; meshes of three and five vertices between sprites of one texture.
pub(super) fn tiled_and_seams_scene(renderer: &mut Renderer) -> Update {
    let tiled = layer(renderer, 0);
    let meshes = layer(renderer, 1);
    let nearest = renderer
        .create_image(rgba_image(20, 12, 90))
        .expect("image");
    let linear = renderer
        .create_image(rgba_image(20, 12, 91).with_filter(TextureFilter::Linear))
        .expect("image");
    let sheet_image = renderer
        .create_image(rgba_image(20, 12, 92))
        .expect("image");
    let sheet = renderer.create_sprite_sheet(sheet_image).expect("sheet");
    let region = renderer
        .sprite_region(&sheet, SpriteRegionRect::new(3, 2, 14, 9).expect("rect"))
        .expect("region");
    let big_indexed = renderer
        .create_indexed_image(indexed(18, 10, 93))
        .expect("indexed");
    let variant = renderer
        .palette_variant(big_indexed, palette(8), MaskPolicy::Index0Transparent)
        .expect("variant");
    let tiled_sprites = [
        (SpriteSource::Image(nearest), vec2(2.0, 2.0), 1.0),
        (SpriteSource::Image(linear), vec2(30.0, 2.0), 1.5),
        (SpriteSource::SpriteRegion(region), vec2(64.0, 2.0), 1.0),
        (SpriteSource::PaletteVariant(variant), vec2(90.0, 2.0), 1.0),
        // Its last tiles lie past the cull margin.
        (SpriteSource::Image(nearest), vec2(100.0, 60.0), 12.0),
    ];
    let mut sprites = Vec::new();
    for (index, (source, position, scale)) in tiled_sprites.into_iter().enumerate() {
        sprites.push(
            renderer
                .create_sprite(
                    source,
                    SpriteInit::new(tiled)
                        .z(index as i32)
                        .position(position)
                        .scale_uniform(scale)
                        .flip_h(index == 3),
                )
                .expect("sprite"),
        );
    }

    let repeating = renderer
        .create_image(rgba_image(8, 8, 94).with_filter(TextureFilter::Linear))
        .expect("image");
    let plain = renderer.create_image(rgba_image(8, 8, 95)).expect("image");
    let vertex = |x: f32, y: f32, u: f32, v: f32| {
        MeshVertex::new(
            vec2(x, y),
            vec2(u, v),
            Color::rgba(1.0, u * 0.5, v * 0.5, 1.0),
        )
    };
    let quad = |uv: f32| {
        MeshGeometry::indexed_triangles(
            vec![
                vertex(0.0, 0.0, 0.0, 0.0),
                vertex(16.0, 0.0, uv, 0.0),
                vertex(0.0, 10.0, 0.0, uv),
                vertex(16.0, 10.0, uv, uv),
            ],
            vec![0, 1, 2, 2, 1, 3],
        )
        .expect("geometry")
    };
    let triangle = MeshGeometry::indexed_triangles(
        vec![
            vertex(0.0, 0.0, 0.0, 0.0),
            vertex(12.0, 2.0, 1.0, 0.0),
            vertex(3.0, 9.0, 0.0, 1.0),
        ],
        vec![0, 1, 2],
    )
    .expect("geometry");
    let pentagon = MeshGeometry::indexed_triangles(
        vec![
            vertex(5.0, 0.0, 0.5, 0.0),
            vertex(10.0, 4.0, 1.0, 0.4),
            vertex(8.0, 10.0, 0.8, 1.0),
            vertex(2.0, 10.0, 0.2, 1.0),
            vertex(0.0, 4.0, 0.0, 0.4),
        ],
        vec![0, 1, 2, 0, 2, 3, 0, 3, 4],
    )
    .expect("geometry");
    let mut mesh_items = Vec::new();
    mesh_items.push(
        renderer
            .create_mesh(
                MeshInit::new(meshes, MeshSource::Image(repeating), quad(2.5))
                    .position(vec2(4.0, 70.0))
                    .wrap(MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge)),
            )
            .expect("mesh"),
    );
    mesh_items.push(
        renderer
            .create_mesh(
                MeshInit::new(meshes, MeshSource::Image(repeating), quad(2.5))
                    .z(1)
                    .position(vec2(24.0, 70.0))
                    .wrap(MeshWrap::new(TextureWrap::ClampToEdge, TextureWrap::Repeat)),
            )
            .expect("mesh"),
    );
    renderer
        .create_sprite(
            SpriteSource::Image(plain),
            SpriteInit::new(meshes).z(2).position(vec2(44.0, 70.0)),
        )
        .expect("sprite");
    mesh_items.push(
        renderer
            .create_mesh(
                MeshInit::new(meshes, MeshSource::Image(plain), triangle)
                    .z(3)
                    .position(vec2(56.0, 70.0)),
            )
            .expect("mesh"),
    );
    mesh_items.push(
        renderer
            .create_mesh(
                MeshInit::new(meshes, MeshSource::Image(plain), pentagon)
                    .z(4)
                    .position(vec2(70.0, 70.0)),
            )
            .expect("mesh"),
    );
    renderer
        .create_sprite(
            SpriteSource::Image(plain),
            SpriteInit::new(meshes).z(5).position(vec2(84.0, 70.0)),
        )
        .expect("sprite");
    for (index, wrap) in [
        MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge),
        MeshWrap::new(TextureWrap::ClampToEdge, TextureWrap::Repeat),
    ]
    .into_iter()
    .enumerate()
    {
        renderer
            .create_mesh(
                MeshInit::new(meshes, MeshSource::Image(plain), quad(2.0))
                    .z(6 + index as i32)
                    .position(vec2(100.0 + index as f32 * 20.0, 70.0))
                    .wrap(wrap),
            )
            .expect("mesh");
    }
    Box::new(move |renderer, frame| {
        renderer
            .set_layer_transform(
                tiled,
                Transform2D::translation(vec2(-(frame as f32) * 3.0, 0.0)),
            )
            .expect("move");
        if frame == 2 {
            renderer
                .update_sprite(sprites[1], SpriteMutation::new().position(vec2(32.0, 4.0)))
                .expect("update");
        }
        if frame == 3 {
            renderer
                .update_mesh(
                    mesh_items[3],
                    MeshMutation::new().position(vec2(71.0, 72.0)),
                )
                .expect("update");
        }
    })
}

/// Two runs rebuilt every frame, the second one's vertices after the
/// first's, with text and sprites split by a host's batch limit; a run whose
/// every item is culled until its layer scrolls in; a layer whose items are
/// clipped in screen space only, moved every frame.
pub(super) fn batch_limit_scene(renderer: &mut Renderer) -> Update {
    let changing = layer(renderer, 0);
    let hud = layer(renderer, 1);
    let culled = layer(renderer, 2);
    let screen_clipped = layer(renderer, 3);
    let image = renderer.create_image(rgba_image(6, 6, 100)).expect("image");
    let other = renderer.create_image(rgba_image(5, 7, 101)).expect("image");
    let moving: Vec<ItemId> = (0..4)
        .map(|index| {
            renderer
                .create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(changing)
                        .z(index)
                        .position(vec2(index as f32 * 9.0, 4.0)),
                )
                .expect("sprite")
        })
        .collect();
    let bitmap = renderer.create_bitmap_font(bitmap_font()).expect("font");
    let label = renderer
        .create_text(
            TextInit::new(bitmap, hud)
                .text("ABCDE abc")
                .font_size_px(8)
                .position(vec2(4.0, 20.0)),
        )
        .expect("text");
    for index in 0..4 {
        renderer
            .create_sprite(
                SpriteSource::Image(other),
                SpriteInit::new(hud)
                    .z(index + 1)
                    .position(vec2(index as f32 * 8.0, 32.0)),
            )
            .expect("sprite");
    }
    for index in 0..3 {
        renderer
            .create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(culled)
                    .z(index)
                    .position(vec2(400.0 + index as f32 * 30.0, 300.0)),
            )
            .expect("sprite");
    }
    for index in 0..2 {
        renderer
            .create_sprite(
                SpriteSource::Image(other),
                SpriteInit::new(screen_clipped)
                    .z(index)
                    .position(vec2(20.0 + index as f32 * 10.0, 60.0))
                    .clip(
                        ItemClip::screen_xywh(22.0 + index as f32 * 10.0, 61.0, 4.5, 5.0)
                            .expect("clip"),
                    ),
            )
            .expect("sprite");
    }
    Box::new(move |renderer, frame| {
        renderer
            .update_sprite(
                moving[frame as usize % moving.len()],
                SpriteMutation::new().position(vec2(frame as f32 * 3.0, 5.0)),
            )
            .expect("update");
        renderer
            .set_text(label, &format!("AB{frame}cde a{frame}"))
            .expect("text");
        if frame == 2 {
            renderer
                .set_layer_transform(culled, Transform2D::translation(vec2(-330.0, -250.0)))
                .expect("move");
        }
        renderer
            .set_layer_transform(
                screen_clipped,
                Transform2D::translation(vec2(frame as f32 * 1.5, 0.0)),
            )
            .expect("move");
    })
}

/// A host whose batches end after three quads.
pub(super) const THREE_QUADS: HostSetup = HostSetup {
    limits: GlLimits::baseline_2d().with_max_quads_per_batch(3),
    ..HostSetup::DEFAULT
};

/// A host whose batches end before their geometry passes 850 bytes: two
/// quads of 284 bytes, or a quad and a triangle mesh.
pub(super) const SMALL_BATCH_BYTES: HostSetup = HostSetup {
    limits: GlLimits::baseline_2d().with_max_geometry_bytes_per_batch(850),
    ..HostSetup::DEFAULT
};

/// Like `batch_limit_scene`, with a mesh of three vertices next to quads
/// of its texture, for a host that splits batches by bytes.
pub(super) fn batch_bytes_scene(renderer: &mut Renderer) -> Update {
    let update = batch_limit_scene(renderer);
    let meshes = layer(renderer, 4);
    let image = renderer.create_image(rgba_image(6, 6, 102)).expect("image");
    let vertex = |x: f32, y: f32, u: f32, v: f32| {
        MeshVertex::new(vec2(x, y), vec2(u, v), Color::rgba(1.0, 1.0, 1.0, 1.0))
    };
    for index in 0..3 {
        renderer
            .create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(meshes)
                    .z(index * 2)
                    .position(vec2(60.0 + index as f32 * 12.0, 90.0)),
            )
            .expect("sprite");
        renderer
            .create_mesh(
                MeshInit::new(
                    meshes,
                    MeshSource::Image(image),
                    MeshGeometry::indexed_triangles(
                        vec![
                            vertex(0.0, 0.0, 0.0, 0.0),
                            vertex(6.0, 0.0, 1.0, 0.0),
                            vertex(0.0, 6.0, 0.0, 1.0),
                        ],
                        vec![0, 1, 2],
                    )
                    .expect("geometry"),
                )
                .z(index * 2 + 1)
                .position(vec2(66.0 + index as f32 * 12.0, 100.0)),
            )
            .expect("mesh");
    }
    update
}

/// Vertices of each large mesh, nearly the most a mesh may have (16,384).
const LARGE_MESH_VERTICES: u32 = 16_383;
/// Large meshes in one batch: with the two quads after them, four vertices
/// more than a batch's 16-bit indices reach, so the second quad starts a new
/// batch.
const LARGE_MESHES: u32 = 4;

/// A host whose batch byte limit is above what 65,536 vertices take, so that
/// the 16-bit index limit is the one that splits.
pub(super) const LARGE_BATCH_BYTES: HostSetup = HostSetup {
    limits: GlLimits::baseline_2d().with_max_geometry_bytes_per_batch(8 << 20),
    ..HostSetup::DEFAULT
};

/// A run whose mesh and quads, on one texture, need more vertices than one
/// batch's 16-bit indices reach, rebuilt after another rebuilt run.
pub(super) fn index_limit_scene(renderer: &mut Renderer) -> Update {
    let changing = layer(renderer, 0);
    let large = layer(renderer, 1);
    let image = renderer.create_image(rgba_image(8, 8, 110)).expect("image");
    let moving = renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(changing).position(vec2(2.0, 2.0)),
        )
        .expect("sprite");
    for mesh in 0..LARGE_MESHES {
        let vertices = (0..LARGE_MESH_VERTICES)
            .map(|index| {
                let x = (index % 128) as f32 * 0.5;
                let y = (index / 128) as f32 * 0.5;
                MeshVertex::new(
                    vec2(x, y),
                    vec2((index % 3) as f32 * 0.5, (index % 5) as f32 * 0.25),
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                )
            })
            .collect();
        let indices = (0..LARGE_MESH_VERTICES).collect();
        renderer
            .create_mesh(
                MeshInit::new(
                    large,
                    MeshSource::Image(image),
                    MeshGeometry::indexed_triangles(vertices, indices).expect("geometry"),
                )
                .z(mesh as i32)
                .position(vec2(mesh as f32 * 2.0, 0.0)),
            )
            .expect("mesh");
    }
    let quads: Vec<ItemId> = (0..2)
        .map(|index| {
            renderer
                .create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(large)
                        .z(LARGE_MESHES as i32 + index)
                        .position(vec2(100.0 + index as f32 * 10.0, 80.0)),
                )
                .expect("sprite")
        })
        .collect();
    Box::new(move |renderer, frame| {
        renderer
            .update_sprite(
                moving,
                SpriteMutation::new().position(vec2(2.0 + frame as f32, 2.0)),
            )
            .expect("update");
        if frame == 3 {
            renderer
                .update_sprite(quads[1], SpriteMutation::new().position(vec2(112.0, 82.0)))
                .expect("update");
        }
    })
}

/// A font of both page kinds (ADR 0063): `A`, `B` and `é` on a
/// palette-lookup page, `c`, `d` and `★` on an RGBA page.
fn mixed_bitmap_font() -> BitmapFontData {
    const SIDE: u32 = 4;
    let lookup = BitmapFontPageData::indexed(
        BitmapFontPageId::new(0),
        uvec2(16, 8),
        (0..16 * 8).map(|texel| (texel % 7) as u8).collect(),
        palette(10),
        BitmapFontColorMode::palette_lookup(MaskPolicy::Index0Transparent),
    )
    .expect("page");
    let rgba = BitmapFontPageData::rgba(BitmapFontPageId::new(1), uvec2(16, 8), pixels(16, 8, 111))
        .expect("page");
    let glyph = |character, page: u32, index: u32| {
        BitmapGlyph::new(character)
            .page(BitmapFontPageId::new(page))
            .source_rect(
                BitmapGlyphRect::xywh((index % 4) * SIDE, (index / 4) * SIDE, SIDE, SIDE)
                    .expect("glyph rect"),
            )
            .advance_px(SIDE as f32 - 0.5)
    };
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(SIDE))
        .default_advance_px(3.0)
        .space_advance_px(2.0)
        .page(lookup)
        .page(rgba)
        .glyph(glyph('A', 0, 0))
        .glyph(glyph('B', 0, 1))
        .glyph(glyph('é', 0, 5))
        .glyph(glyph('c', 1, 0))
        .glyph(glyph('d', 1, 2))
        .glyph(glyph('★', 1, 6))
        .build()
        .expect("font")
}

/// Text switching between palette-lookup and RGBA pages, with non-ASCII
/// and missing letters; a wrapped text that shrinks to nothing and grows
/// again; TrueType letters large enough to fill more than one glyph page.
pub(super) fn extended_text_scene(renderer: &mut Renderer) -> Update {
    let mixed_layer = layer(renderer, 0);
    let wrapped_layer = layer(renderer, 1);
    let large_layer = layer(renderer, 2);
    let mixed = renderer
        .create_bitmap_font(mixed_bitmap_font())
        .expect("font");
    renderer
        .create_text(
            TextInit::new(mixed, mixed_layer)
                .text("Acé?B★d éAc\ndB★")
                .font_size_px(8)
                .palette(palette(11))
                .position(vec2(3.0, 4.0))
                .options(TextOptions::default().palette_lookup_offset(vec2(1.5, -0.5))),
        )
        .expect("text");
    let plain_mixed = renderer
        .create_text(
            TextInit::new(mixed, mixed_layer)
                .text("cAdB")
                .font_size_px(4)
                .z(1)
                .position(vec2(3.0, 30.0)),
        )
        .expect("text");
    let bitmap = renderer.create_bitmap_font(bitmap_font()).expect("font");
    let wrapped = renderer
        .create_text(
            TextInit::new(bitmap, wrapped_layer)
                .text("ab cd ea bc de")
                .font_size_px(8)
                .position(vec2(60.0, 4.0))
                .options(TextOptions::default().max_width(30.0)),
        )
        .expect("text");
    let ttf = renderer
        .create_ttf_font(
            TtfFontData::from_bytes(include_bytes!(
                "../../../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf"
            ))
            .expect("ttf"),
        )
        .expect("font");
    // Laid out first and drawn off the view: its letters fill the first
    // glyph page.
    renderer
        .create_text(
            TextInit::new(ttf, large_layer)
                .text("ABCDEFGHIJKLMNOP")
                .font_size_px(200)
                .position(vec2(-2000.0, 0.0)),
        )
        .expect("text");
    // Letters from the first page and the next one, in turn.
    renderer
        .create_text(
            TextInit::new(ttf, large_layer)
                .text("QARBS")
                .font_size_px(200)
                .z(1)
                .position(vec2(-40.0, 0.0)),
        )
        .expect("text");
    Box::new(move |renderer, frame| {
        let text = match frame {
            0 => "ab cd ea bc de",
            1 => "ab",
            2 => "",
            3 => "abc de\nab",
            _ => "abc de ab cd ea",
        };
        renderer.set_text(wrapped, text).expect("text");
        if frame == 3 {
            renderer.set_text(plain_mixed, "d★cé").expect("text");
        }
    })
}
