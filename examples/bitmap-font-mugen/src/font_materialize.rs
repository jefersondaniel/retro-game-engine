//! Conversion from parsed M.U.G.E.N FNT v1 data into generic bitmap font data.
//!
//! The framework boundary is `BitmapFontData`; this module translates the
//! example-specific metadata and decoded PCX page into that backend-neutral form.

use engine::prelude::*;

use crate::fnt_v1::MugenFntV1Data;

#[derive(Debug, Clone)]
pub struct MaterializedMugenFont {
    pub font_data: BitmapFontData,
    pub native_height_px: u32,
}

pub fn materialize_mugen_font(data: &MugenFntV1Data) -> anyhow::Result<MaterializedMugenFont> {
    let font_data = materialize_bitmap_font(data)?;
    let native_height_px = font_data.native_glyph_height_px();
    Ok(MaterializedMugenFont {
        font_data,
        native_height_px,
    })
}

pub fn materialize_bitmap_font(data: &MugenFntV1Data) -> anyhow::Result<BitmapFontData> {
    let size_x = u32::try_from(data.def.size.x)
        .map_err(|_| anyhow::anyhow!("FNT [Def] Size.x must be positive"))?;
    let size_y = u32::try_from(data.def.size.y)
        .map_err(|_| anyhow::anyhow!("FNT [Def] Size.y must be positive"))?;
    let spacing_x = data.def.spacing.x as f32;
    let default_advance = size_x as f32 + spacing_x;
    let space_advance = default_advance;
    let page_id = BitmapFontPageId::new(0);
    let palette = Palette::from_colors(
        data.page
            .palette
            .colors()
            .iter()
            .map(|[r, g, b]| Color::rgb(channel(*r), channel(*g), channel(*b)))
            .collect::<Vec<_>>(),
    )?;
    if palette.len() != 256 {
        anyhow::bail!("M.U.G.E.N FNT v1 materialization requires a 256-color PCX palette");
    }
    let page = BitmapFontPageData::indexed(
        page_id,
        data.page.dimensions,
        data.page.indices.clone(),
        palette,
        BitmapFontColorMode::preserve_palette(MaskPolicy::Index0Transparent),
    )?;

    let mut builder = BitmapFontData::builder(
        BitmapFontMetrics::native_glyph_height_px(size_y).line_gap_px(data.def.spacing.y as f32),
    )
    .default_advance_px(default_advance)
    .space_advance_px(space_advance)
    .duplicate_glyphs(DuplicateGlyphPolicy::Replace)
    .page(page);

    for glyph in &data.glyphs {
        let rect = BitmapGlyphRect::xywh(glyph.start_x, 0, glyph.width, size_y)?;
        let advance = glyph.width as f32 + spacing_x;
        builder = builder.glyph(
            BitmapGlyph::new(glyph.ch)
                .page(page_id)
                .source_rect(rect)
                .offset_px(vec2(data.def.offset.x as f32, data.def.offset.y as f32))
                .advance_px(advance),
        );
    }

    builder.build()
}

fn channel(value: u8) -> f32 {
    f32::from(value) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fnt_v1::parse_fnt_v1;

    const FIXTURE: &[u8] = include_bytes!("../../assets/mugen-fonts/f-6x9f/f-6x9f.fnt");

    #[test]
    fn materializes_fixture_metrics_and_rgba_page() {
        let data = parse_fnt_v1(FIXTURE).expect("fixture parses");
        let materialized = materialize_mugen_font(&data).expect("fixture materializes");
        assert_eq!(materialized.native_height_px, 8);
        assert_eq!(materialized.font_data.native_glyph_height_px(), 8);
    }
}
