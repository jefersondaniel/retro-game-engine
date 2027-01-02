//! Quick start additions. Tests check retained items and font coverage
//! without opening a window or comparing rendered pixels.

use engine::prelude::*;

// ANCHOR: pixel-sign
pub fn add_sign(renderer: &mut engine::Renderer, layer: LayerId) -> engine::Result<ItemId> {
    let id = BitmapFontPageId::new(0);
    let rows = ["#.#.###", "#.#..#.", "###..#.", "#.#..#.", "#.#.###"];
    let pixels = rows
        .iter()
        .flat_map(|row| row.bytes())
        .flat_map(|dot| [255, 255, 255, if dot == b'#' { 255 } else { 0 }])
        .collect();
    let page = BitmapFontPageData::rgba(id, uvec2(7, 5), pixels)?;
    let mut data = BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(5))
        .page(page)
        .default_advance_px(4.0)
        .space_advance_px(2.0);
    for (letter, x) in [('H', 0), ('I', 4)] {
        data = data.glyph(
            BitmapGlyph::new(letter)
                .page(id)
                .source_rect(BitmapGlyphRect::xywh(x, 0, 3, 5)?)
                .advance_px(4.0),
        );
    }
    let font = renderer.create_bitmap_font(data.build()?)?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("HI HI")
            .font_size_px(40)
            .options(TextOptions::default().filter(TextureFilter::Nearest))
            .position(vec2(200.0, 32.0)),
    )
}
// ANCHOR_END: pixel-sign

// ANCHOR: covered-title
pub fn title_font(bytes: &[u8], extra: &[u8], title: &str) -> engine::Result<TtfFontData> {
    let main = TtfFontData::from_bytes(bytes)?;
    if title.chars().all(|ch| main.has_glyph(ch)) {
        return Ok(main);
    }
    let combined = main.with_fallback(&TtfFontData::from_bytes(extra)?);
    if let Some(ch) = title.chars().find(|&ch| !combined.has_glyph(ch)) {
        anyhow::bail!("Neither font covers {ch:?}");
    }
    Ok(combined)
}

pub fn compare_titles(
    renderer: &mut engine::Renderer,
    layer: LayerId,
    bytes: &[u8],
    extra: &[u8],
) -> engine::Result<()> {
    let title = "ff \u{FB00}"; // Two separate letters, then one double-f glyph.
    let data = title_font(bytes, extra, title)?;
    for (x, smoothing) in [
        (200.0, FontSmoothing::AntiAliased),
        (400.0, FontSmoothing::None),
    ] {
        let font = renderer.create_ttf_font(data.clone().smoothing(smoothing))?;
        renderer.create_text(
            TextInit::new(font, layer)
                .text(title)
                .font_size_px(40)
                .position(vec2(x, 76.0)),
        )?;
    }
    Ok(())
}
// ANCHOR_END: covered-title

// ANCHOR: tiled-floor
pub fn add_floor(renderer: &mut engine::Renderer, layer: LayerId) -> engine::Result<ItemId> {
    let mut pixels = Vec::new();
    for y in 0..8 {
        for x in 0..8 {
            let color = if x == 0 || y == 0 {
                [255, 210, 90, 255]
            } else {
                [25, 45, 80, 255]
            };
            pixels.extend(color);
        }
    }
    let tile = ImageData::rgba8(8, 8, pixels)?.with_filter(TextureFilter::Nearest);
    let image = renderer.create_image(tile)?;
    let corner = |x, y, u, v, depth| MeshVertex::new(vec2(x, y), vec2(u, v), Color::WHITE).w(depth);
    let shape = MeshGeometry::indexed_triangles(
        vec![
            corner(150.0, 0.0, 0.0, 0.0, 4.0),
            corner(250.0, 0.0, 4.0, 0.0, 4.0),
            corner(0.0, 200.0, 0.0, 4.0, 1.0),
            corner(400.0, 200.0, 4.0, 4.0, 1.0),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )?;
    renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), shape)
            .position(vec2(200.0, 120.0))
            .wrap(TextureWrap::Repeat),
    )
}
// ANCHOR_END: tiled-floor

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{host::RuntimeBuilder, RendererConfig};

    #[test]
    fn sign_spacing_and_floor_edit() -> engine::Result<()> {
        let mut runtime = RuntimeBuilder::new()?;
        let mut renderer = runtime.take_renderer(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        let sign = add_sign(&mut renderer, layer)?;
        assert_eq!(renderer.text_size(sign)?.unwrap().x, 144.0);
        renderer.update_text(sign, TextMutation::new().text("H?I"))?;
        assert_eq!(renderer.text_size(sign)?.unwrap().x, 96.0);
        let floor = add_floor(&mut renderer, layer)?;
        assert!(renderer
            .update_mesh_vertices(floor, |points| points[0].w = 0.0)
            .is_err());
        renderer.update_mesh_vertices(floor, |points| {
            assert_eq!(points[0].w, 4.0);
            assert_eq!(points[3].uv, vec2(4.0, 4.0));
            points[0].w = 1.0;
            points[1].w = 1.0;
        })
    }

    #[test]
    fn only_parse_the_second_font_for_missing_letters() -> engine::Result<()> {
        let bytes = include_bytes!("../../../tutorial-assets/assets/fonts/kenney_pixel.ttf");
        let extra =
            include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf");
        let mut runtime = RuntimeBuilder::new()?;
        let mut renderer = runtime.take_renderer(RendererConfig::default())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        compare_titles(&mut renderer, layer, bytes, extra)?;
        assert!(!title_font(bytes, &[], "ff")?.has_glyph('ﬀ'));
        assert!(title_font(bytes, bytes, "ﬀ").is_err());
        assert!(title_font(bytes, extra, "ﬀ")?.has_glyph('ﬀ'));
        assert!(title_font(bytes, extra, "あ").is_err());

        // Check the actual ink at both smoothing settings. The fallback
        // drawing joins the two stems with one continuous crossbar.
        let quads = renderer.render_quads();
        assert_eq!(quads.len(), 6);
        for group in quads.chunks_exact(3) {
            let engine::RenderTexture::GlyphAtlas { page, .. } = &group[2].texture else {
                panic!("expected a TrueType glyph");
            };
            let r = group[2].source_rect;
            let ink = |x, y| {
                let pixel = (r.y + y) * page.width + r.x + x;
                page.pixels[pixel as usize * 4 + 3] >= 128
            };
            let stems = r.height * 4 / 5;
            assert!(ink(r.width / 10, stems));
            assert!(!ink(r.width / 2, stems));
            assert!(ink(r.width * 7 / 10, stems));
            assert!((r.width / 10..r.width * 9 / 10).all(|x| ink(x, r.height / 2)));
        }
        Ok(())
    }
}
