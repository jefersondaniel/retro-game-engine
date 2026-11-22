//! The first scenes: the drawables and frames most games have.

use super::*;

pub(super) fn sprites_scene(renderer: &mut Renderer) -> Update {
    let back = layer(renderer, 1);
    let front = layer(renderer, 2);
    let atlas: Atlas = renderer.create_atlas().expect("atlas");
    let own = renderer.create_image(rgba_image(20, 12, 1)).expect("image");
    let packed: Vec<_> = (0..4)
        .map(|seed| {
            renderer
                .create_image_in(atlas, rgba_image(6 + seed, 5, 10 + seed))
                .expect("packed")
        })
        .collect();
    let sheet_image = renderer.create_image(rgba_image(32, 16, 3)).expect("image");
    let sheet = renderer.create_sprite_sheet(sheet_image).expect("sheet");
    let region = renderer
        .sprite_region(&sheet, SpriteRegionRect::new(8, 4, 12, 9).expect("rect"))
        .expect("region");
    let linear = renderer
        .create_image(rgba_image(9, 7, 4).with_filter(TextureFilter::Linear))
        .expect("image");
    let premultiplied = renderer
        .create_image(ImageData::premultiplied_rgba8(5, 5, pixels(5, 5, 5)).expect("image"))
        .expect("image");
    let mut items: Vec<ItemId> = Vec::new();
    let mut add = |renderer: &mut Renderer, source: SpriteSource, init: SpriteInit| {
        items.push(renderer.create_sprite(source, init).expect("sprite"));
    };
    add(
        renderer,
        SpriteSource::Image(own),
        SpriteInit::new(back).position(vec2(3.25, 4.5)),
    );
    for (index, &image) in packed.iter().enumerate() {
        add(
            renderer,
            SpriteSource::Image(image),
            SpriteInit::new(back)
                .z(index as i32 + 1)
                .position(vec2(10.0 + index as f32 * 7.5, 30.0))
                .flip_h(index % 2 == 0)
                .flip_v(index % 3 == 0)
                .color_mod(Color::rgba(1.0, 0.5, 0.25, 0.75)),
        );
    }
    add(
        renderer,
        SpriteSource::SpriteRegion(region),
        SpriteInit::new(back)
            .z(10)
            .position(vec2(60.0, 10.0))
            .scale(vec2(2.0, -1.5))
            .origin(vec2(6.0, 4.5)),
    );
    add(
        renderer,
        SpriteSource::Image(linear),
        SpriteInit::new(front)
            .position(vec2(80.0, 60.0))
            .rotation(SMALL_ROTATION)
            .scale_uniform(3.0),
    );
    add(
        renderer,
        SpriteSource::Image(premultiplied),
        SpriteInit::new(front)
            .z(1)
            .position(vec2(20.0, 70.0))
            .local_transform(Transform2D {
                m11: 1.0,
                m12: 0.25,
                m21: -0.5,
                m22: 1.25,
                tx: 3.0,
                ty: -2.0,
            }),
    );
    // Off the view: culled.
    add(
        renderer,
        SpriteSource::Image(own),
        SpriteInit::new(front).z(2).position(vec2(500.0, 500.0)),
    );
    Box::new(move |renderer, frame| {
        renderer
            .set_layer_transform(
                back,
                Transform2D::translation(vec2(-(frame as f32) * 1.5, 0.5)),
            )
            .expect("move");
        if frame == 2 {
            renderer
                .update_sprite(
                    items[1],
                    SpriteMutation::new()
                        .flip_h(true)
                        .position(vec2(12.0, 31.0)),
                )
                .expect("update");
        }
        if frame == 3 {
            renderer
                .update_sprite(items[6], SpriteMutation::new().rotation(-SMALL_ROTATION))
                .expect("update");
        }
    })
}

pub(super) fn blend_scene(renderer: &mut Renderer) -> Update {
    let layer = layer(renderer, 0);
    let atlas = renderer.create_atlas().expect("atlas");
    let image = renderer
        .create_image_in(atlas, rgba_image(8, 8, 20))
        .expect("image");
    let blends = [
        BlendMode::None,
        BlendMode::Alpha,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Multiply,
        BlendMode::alpha_src_dst_u8(128, 128),
        BlendMode::alpha_src_dst_u8(255, 255),
        BlendMode::alpha_src_dst_u8(64, 192),
        BlendMode::Alpha,
    ];
    let mut items = Vec::new();
    for (index, blend) in blends.into_iter().enumerate() {
        // Two of each, so neighbours with one blend batch together.
        for copy in 0..2 {
            items.push(
                renderer
                    .create_sprite(
                        SpriteSource::Image(image),
                        SpriteInit::new(layer)
                            .z((index * 2 + copy) as i32)
                            .blend(blend)
                            .position(vec2(index as f32 * 9.0, copy as f32 * 9.0)),
                    )
                    .expect("sprite"),
            );
        }
    }
    Box::new(move |renderer, frame| {
        if frame % 2 == 1 {
            renderer
                .update_sprite(
                    items[frame as usize],
                    SpriteMutation::new().position(vec2(frame as f32, 50.0)),
                )
                .expect("update");
        }
    })
}

pub(super) fn clip_scene(renderer: &mut Renderer) -> Update {
    let layer_clipped = layer(renderer, 0);
    let screen_clipped = layer(renderer, 1);
    let items_clipped = layer(renderer, 2);
    let image = renderer
        .create_image(rgba_image(16, 16, 30))
        .expect("image");
    renderer
        .set_layer_clip(
            layer_clipped,
            LayerClip::layer(ClipRect::xywh(4.0, 4.0, 40.0, 30.0).expect("clip")),
        )
        .expect("clip");
    renderer
        .set_layer_clip(
            screen_clipped,
            LayerClip::screen(ClipRect::xywh(50.0, 10.0, 60.0, 50.0).expect("clip")),
        )
        .expect("clip");
    for (index, layer) in [layer_clipped, screen_clipped].into_iter().enumerate() {
        for column in 0..4 {
            renderer
                .create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(layer)
                        .z(column)
                        .position(vec2(column as f32 * 14.0 + index as f32 * 45.0, 8.0)),
                )
                .expect("sprite");
        }
    }
    let local = renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(items_clipped)
                .position(vec2(10.0, 70.0))
                .clip(ItemClip::local_xywh(2.0, 2.0, 9.0, 11.0).expect("clip")),
        )
        .expect("sprite");
    renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(items_clipped)
                .z(1)
                .position(vec2(40.0, 70.0))
                .clip(ItemClip::screen_xywh(42.5, 71.0, 6.0, 30.0).expect("clip")),
        )
        .expect("sprite");
    // Clipped away entirely.
    renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(items_clipped)
                .z(2)
                .position(vec2(70.0, 70.0))
                .clip(ItemClip::screen_xywh(400.0, 400.0, 6.0, 6.0).expect("clip")),
        )
        .expect("sprite");
    Box::new(move |renderer, frame| {
        renderer
            .set_layer_transform(
                layer_clipped,
                Transform2D::translation(vec2(frame as f32 * 2.0, 0.0)),
            )
            .expect("move");
        renderer
            .set_layer_transform(
                screen_clipped,
                Transform2D::translation(vec2(0.0, frame as f32 * 3.0)),
            )
            .expect("move");
        if frame == 3 {
            renderer
                .update_sprite(local, SpriteMutation::new().position(vec2(12.0, 71.0)))
                .expect("update");
        }
    })
}

pub(super) fn mesh_scene(renderer: &mut Renderer) -> Update {
    let layer = layer(renderer, 0);
    let atlas = renderer.create_atlas().expect("atlas");
    let own = renderer.create_image(rgba_image(16, 8, 40)).expect("image");
    let packed = renderer
        .create_image_in(atlas, rgba_image(8, 8, 41))
        .expect("image");
    let linear = renderer
        .create_image(rgba_image(8, 4, 42).with_filter(TextureFilter::Linear))
        .expect("image");
    let indexed_image = renderer
        .create_indexed_image(indexed(8, 8, 43))
        .expect("indexed");
    let variant = renderer
        .palette_variant(indexed_image, palette(0), MaskPolicy::Index0Transparent)
        .expect("variant");
    let vertex = |x: f32, y: f32, u: f32, v: f32| {
        MeshVertex::new(vec2(x, y), vec2(u, v), Color::rgba(1.0, u, v, 1.0))
    };
    let quad = |uv: f32| {
        MeshGeometry::indexed_triangles(
            vec![
                vertex(0.0, 0.0, 0.0, 0.0),
                vertex(20.0, 0.0, uv, 0.0),
                vertex(0.0, 12.0, 0.0, uv),
                vertex(20.0, 12.0, uv, uv),
            ],
            vec![0, 1, 2, 2, 1, 3],
        )
        .expect("geometry")
    };
    let fan = MeshGeometry::indexed_triangles(
        vec![
            vertex(0.0, 0.0, 0.5, 0.5).w(0.5),
            vertex(10.0, -5.0, 1.0, 0.0).w(1.0),
            vertex(12.0, 6.0, 1.0, 1.0).w(2.0),
            vertex(-4.0, 8.0, 0.0, 1.0),
        ],
        vec![0, 1, 2, 0, 2, 3],
    )
    .expect("geometry");
    let mut meshes = Vec::new();
    let mut add = |renderer: &mut Renderer, init: MeshInit| {
        meshes.push(renderer.create_mesh(init).expect("mesh"));
    };
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(own), quad(1.0)).position(vec2(2.0, 2.0)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(packed), quad(1.0))
            .z(1)
            .position(vec2(30.0, 2.0))
            .rotation(SMALL_ROTATION)
            .color_transform(ColorTransform::grayscale(0.5)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(packed), quad(2.5))
            .z(2)
            .position(vec2(60.0, 2.0))
            .wrap(MeshWrap::both(TextureWrap::Repeat)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(linear), quad(3.0))
            .z(3)
            .position(vec2(90.0, 2.0))
            .wrap(MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::PaletteVariant(variant), fan)
            .z(4)
            .position(vec2(20.0, 50.0))
            .scale(vec2(2.0, 1.5)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::PaletteVariant(variant), quad(1.5))
            .z(5)
            .position(vec2(60.0, 50.0))
            .wrap(MeshWrap::both(TextureWrap::Repeat))
            .blend(BlendMode::Add),
    );
    Box::new(move |renderer, frame| {
        if frame == 2 {
            renderer
                .update_mesh(meshes[0], MeshMutation::new().position(vec2(4.0, 3.0)))
                .expect("update");
        }
        renderer
            .set_layer_transform(
                layer,
                Transform2D::translation(vec2(0.0, frame as f32 * 0.5)),
            )
            .expect("move");
    })
}

pub(super) fn text_scene(renderer: &mut Renderer) -> Update {
    let hud = layer(renderer, 0);
    let free = layer(renderer, 1);
    let bitmap = renderer.create_bitmap_font(bitmap_font()).expect("font");
    let ttf = renderer
        .create_ttf_font(
            TtfFontData::from_bytes(include_bytes!(
                "../../../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf"
            ))
            .expect("ttf"),
        )
        .expect("font");
    let counter = renderer
        .create_text(
            TextInit::new(bitmap, hud)
                .text("0123")
                .font_size_px(8)
                .position(vec2(4.0, 4.0)),
        )
        .expect("text");
    renderer
        .create_text(
            TextInit::new(bitmap, hud)
                .text("AB cd 12\nEab")
                .font_size_px(16)
                .z(1)
                .position(vec2(4.5, 20.25))
                .color(Color::rgba(1.0, 1.0, 0.5, 0.5))
                .blend(BlendMode::alpha_src_dst_u8(200, 100)),
        )
        .expect("text");
    renderer
        .create_text(
            TextInit::new(ttf, free)
                .text("Hello, run")
                .font_size_px(12)
                .position(vec2(10.3, 60.6))
                .options(TextOptions::default().snap(TextSnap::Never)),
        )
        .expect("text");
    renderer
        .create_text(
            TextInit::new(ttf, hud)
                .text("snapped text that wraps")
                .font_size_px(10)
                .z(2)
                .position(vec2(30.3, 80.6))
                .options(TextOptions::default().max_width(60.0)),
        )
        .expect("text");
    Box::new(move |renderer, frame| {
        renderer
            .set_text(counter, &format!("{}", 1000 + frame * 7))
            .expect("text");
        renderer
            .set_layer_transform(free, Transform2D::translation(vec2(frame as f32, 0.0)))
            .expect("move");
    })
}

pub(super) fn palette_and_color_scene(renderer: &mut Renderer) -> Update {
    let characters = layer(renderer, 0);
    let effects = layer(renderer, 1);
    let palettes = [palette(1), palette(2)];
    let mut frames = Vec::new();
    for seed in 0..4 {
        let indexed_image = renderer
            .create_indexed_image(indexed(12, 10, 50 + seed))
            .expect("indexed");
        frames.push(
            renderer
                .palette_variant(
                    indexed_image,
                    palettes[seed as usize % 2].clone(),
                    MaskPolicy::Index0Transparent,
                )
                .expect("variant"),
        );
    }
    let animated: Vec<ItemId> = (0..3)
        .map(|index| {
            renderer
                .create_sprite(
                    SpriteSource::PaletteVariant(frames[index]),
                    SpriteInit::new(characters)
                        .z(index as i32)
                        .position(vec2(10.0 + index as f32 * 20.0, 30.0))
                        .flip_h(index == 1),
                )
                .expect("sprite")
        })
        .collect();
    let image = renderer
        .create_image(rgba_image(10, 10, 60))
        .expect("image");
    let transforms = [
        ColorTransform::identity(),
        ColorTransform::flash(Color::rgb(0.25, -0.5, 0.125)),
        ColorTransform::grayscale(0.75),
        ColorTransform::inverted(),
        ColorTransform::identity()
            .desaturate(0.5)
            .add(Color::rgb(0.1, 0.2, 0.3)),
    ];
    for (index, transform) in transforms.into_iter().enumerate() {
        renderer
            .create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(effects)
                    .z(index as i32)
                    .position(vec2(index as f32 * 12.0, 70.0))
                    .color_transform(transform),
            )
            .expect("sprite");
    }
    Box::new(move |renderer, frame| {
        let sprite = animated[frame as usize % animated.len()];
        renderer
            .update_sprite(
                sprite,
                SpriteMutation::new().source(SpriteSource::PaletteVariant(
                    frames[frame as usize % frames.len()],
                )),
            )
            .expect("update");
        let color = match frame % 3 {
            0 => LayerColor::identity(),
            1 => LayerColor::tint(Color::rgba(0.5, 1.0, 0.75, 0.5)),
            _ => LayerColor::fade_to(Color::rgb(1.0, 0.0, 0.0), 0.25).with_invert(),
        };
        renderer.set_layer_color(effects, color).expect("color");
    })
}

pub(super) fn layers_scene(renderer: &mut Renderer) -> Update {
    // Two layers sharing a priority interleave by z into several runs each.
    let first = layer(renderer, 5);
    let second = layer(renderer, 5);
    let hidden = layer(renderer, 6);
    let late = layer(renderer, 7);
    let image = renderer.create_image(rgba_image(6, 6, 70)).expect("image");
    let other = renderer.create_image(rgba_image(7, 5, 71)).expect("image");
    let mut sprites = Vec::new();
    for index in 0..6 {
        let layer = if index % 2 == 0 { first } else { second };
        sprites.push(
            renderer
                .create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(layer)
                        .z(index)
                        .position(vec2(index as f32 * 8.0, 4.0)),
                )
                .expect("sprite"),
        );
    }
    renderer
        .create_sprite(SpriteSource::Image(other), SpriteInit::new(hidden))
        .expect("sprite");
    renderer.set_layer_visible(hidden, false).expect("hide");
    let late_sprite = renderer
        .create_sprite(
            SpriteSource::Image(other),
            SpriteInit::new(late).position(vec2(30.0, 30.0)),
        )
        .expect("sprite");
    let prewarmed = renderer.create_image(rgba_image(4, 4, 72)).expect("image");
    renderer.prewarm(&SpriteSource::Image(prewarmed));
    Box::new(move |renderer, frame| match frame {
        2 => {
            renderer.set_layer_visible(hidden, true).expect("show");
        }
        3 => {
            // Moves run boundaries: the interleaving changes.
            renderer
                .update_sprite(sprites[1], SpriteMutation::new().z(10))
                .expect("update");
            renderer.destroy_item(late_sprite).expect("destroy");
        }
        4 => {
            renderer.set_layer_visible(hidden, false).expect("hide");
            renderer.set_layer_visible(late, false).expect("hide");
        }
        _ => {}
    })
}
