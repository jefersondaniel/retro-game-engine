+++
title = "Bitmap Font MUGEN"
description = "Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "bitmap-font-mugen"
wasm = true
native = true
mobile = false
libretro = false
+++

Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader.

## What To Expect

A HUD renders from a M.U.G.E.N FNT v1/PCX fixture translated into the framework's generic bitmap-font data.

## What This Teaches

- Keeping legacy format parsing example-owned
- Indexed bitmap font pages and glyph metrics
- Using generic retained text after custom asset translation

## Host Support

| Host | Status |
|---|---|
| Web / wasm | Declared build support; see release verification for runtime evidence |
| Native desktop | Declared build support; see release verification for runtime evidence |
| Mobile | Not a visible runtime yet: The mobile host runner is compile-only for this font-format slice. |
| Libretro | Not a visible runtime yet: The libretro host runner is compile-only for this font-format slice. |

## Run In Browser

<div class="example-runner" data-example="bitmap-font-mugen">
  <canvas id="engine-canvas" tabindex="0" aria-label="Bitmap Font MUGEN canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh bitmap-font-mugen</code> or use the shared shell commands below.</p>
</div>

Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p bitmap-font-mugen --features native
cargo build --target wasm32-unknown-unknown -p bitmap-font-mugen --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bitmap_font_mugen.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
- Mobile and libretro entries are compile seams until those runtimes have visible verification.

## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/bitmap-font-mugen/src/lib.rs`

```rust
//! Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

mod bitmap_font_data;
mod fnt_v1;
mod pcx;

use bitmap_font_data::build_mugen_bitmap_font_data;
use fnt_v1::{MugenFntV1Data, MugenFntV1Loader};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FONT_PATH: &str = "examples/assets/mugen-fonts/f-6x9f/f-6x9f.fnt";

pub struct BitmapFontMugen {
    fnt_data: Handle<MugenFntV1Data>,
    hud_layer: LayerId,
    hud_resources: Option<HudResources>,
}

struct HudResources {
    _font: Font,
    score_text: ItemId,
    elapsed: Duration,
    score: u32,
}

impl Game for BitmapFontMugen {
    fn config() -> GameConfig {
        GameConfig {
            title: "Bitmap Font MUGEN",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(MugenFntV1Loader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.02, 0.02, 0.04));
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        Ok(Self {
            fnt_data: ctx.assets.load::<MugenFntV1Data>(FONT_PATH),
            hud_layer,
            hud_resources: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.hud_resources.is_none() {
            self.try_create_hud(ctx)?;
        }

        if let Some(hud) = &mut self.hud_resources {
            hud.elapsed += ctx.dt.min(Duration::from_millis(100));
            if hud.elapsed >= Duration::from_millis(250) {
                hud.elapsed = Duration::ZERO;
                hud.score = hud.score.wrapping_add(125);
                ctx.renderer.update_text(
                    hud.score_text,
                    TextMutation::new().text(format!("P1  {:06}", hud.score % 1_000_000)),
                )?;
            }
        }

        Ok(())
    }
}

impl BitmapFontMugen {
    fn try_create_hud(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some(font_data) = ({
            match ctx.assets.readiness(self.fnt_data)? {
                AssetReadiness::Loading => None,
                AssetReadiness::Failed(error) => {
                    anyhow::bail!("failed to load M.U.G.E.N FNT v1 fixture: {error}");
                }
                AssetReadiness::Ready(data) => Some(build_mugen_bitmap_font_data(&data)?),
            }
        }) else {
            return Ok(());
        };
        self.hud_resources = Some(create_hud_resources(ctx, self.hud_layer, font_data)?);
        Ok(())
    }
}

fn create_hud_resources(
    ctx: &mut FrameContext<'_>,
    hud_layer: LayerId,
    font_data: bitmap_font_data::MugenBitmapFontData,
) -> anyhow::Result<HudResources> {
    let native_height_px = font_data.native_height_px;
    let font = ctx.renderer.create_bitmap_font(font_data.font_data)?;

    let pixel_size = native_height_px;
    let title_size = native_height_px * 4;
    let score_size = native_height_px * 2;
    let ko_size = native_height_px * 5;
    let options = TextOptions::default().filter(TextureFilter::Nearest);

    ctx.renderer.create_text(
        TextInit::new(font, hud_layer)
            .text("ROUND 1")
            .font_size_px(title_size)
            .position(vec2(44.0, 42.0))
            .color(Color::WHITE)
            .options(options),
    )?;
    let score_text = ctx.renderer.create_text(
        TextInit::new(font, hud_layer)
            .text("P1  000000")
            .font_size_px(score_size)
            .position(vec2(48.0, 104.0))
            .color(Color::WHITE)
            .options(options),
    )?;
    ctx.renderer.create_text(
        TextInit::new(font, hud_layer)
            .text("K.O.")
            .font_size_px(ko_size)
            .position(vec2(WIDTH as f32 * 0.5, 152.0))
            .color(Color::rgb(1.0, 0.72, 0.72))
            .options(options.align(TextAlign::Center)),
    )?;
    ctx.renderer.create_text(
        TextInit::new(font, hud_layer)
            .text("f-6x9f.fnt  FNT v1 + PCX  palette preserved")
            .font_size_px(pixel_size)
            .position(vec2(48.0, 294.0))
            .color(Color::WHITE)
            .options(options),
    )?;

    Ok(HudResources {
        _font: font,
        score_text,
        elapsed: Duration::ZERO,
        score: 0,
    })
}

engine::run!(BitmapFontMugen);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_path_is_the_only_fnt_loaded_by_game_state() {
        assert_eq!(FONT_PATH, "examples/assets/mugen-fonts/f-6x9f/f-6x9f.fnt");
    }
}

```

### Source File: Thin native wrapper

`examples/bitmap-font-mugen/src/main.rs`

```rust
//! Native launcher for the shared bitmap-font-mugen example.

engine::run!(bitmap_font_mugen::BitmapFontMugen);

```

### Source File: Helper module `bitmap_font_data.rs`

`examples/bitmap-font-mugen/src/bitmap_font_data.rs`

```rust
//! Conversion from parsed M.U.G.E.N FNT v1 data into generic bitmap font data.
//!
//! The framework boundary is `BitmapFontData`; this module translates the
//! example-specific metadata and decoded PCX page into that backend-neutral form.

use engine::prelude::*;

use crate::fnt_v1::MugenFntV1Data;

#[derive(Debug, Clone)]
pub struct MugenBitmapFontData {
    pub font_data: BitmapFontData,
    pub native_height_px: u32,
}

pub fn build_mugen_bitmap_font_data(data: &MugenFntV1Data) -> anyhow::Result<MugenBitmapFontData> {
    let font_data = build_bitmap_font_data(data)?;
    let native_height_px = font_data.native_glyph_height_px();
    Ok(MugenBitmapFontData {
        font_data,
        native_height_px,
    })
}

pub fn build_bitmap_font_data(data: &MugenFntV1Data) -> anyhow::Result<BitmapFontData> {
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
        anyhow::bail!("M.U.G.E.N FNT v1 bitmap font data requires a 256-color PCX palette");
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
    fn builds_fixture_metrics_and_rgba_page() {
        let data = parse_fnt_v1(FIXTURE).expect("fixture parses");
        let built = build_mugen_bitmap_font_data(&data).expect("fixture builds bitmap font data");
        assert_eq!(built.native_height_px, 8);
        assert_eq!(built.font_data.native_glyph_height_px(), 8);
    }
}

```

### Source File: Helper module `fnt_v1.rs`

`examples/bitmap-font-mugen/src/fnt_v1.rs`

```rust
//! M.U.G.E.N FNT v1 header and text metadata parsing for the bundled example.
//!
//! The loader parses the binary container, embedded PCX page, `[Def]` metrics,
//! and `[Map]` glyph records into pure data. Rendering conversion happens later
//! through `BitmapFontData`, keeping M.U.G.E.N-specific parsing out of core.

use std::io::Read;

use engine::prelude::*;

use crate::pcx::{parse_8bit_rle_pcx, PcxIndexedImage};

const SIGNATURE: &[u8; 12] = b"ElecbyteFnt\0";
pub const MAX_FNT_BYTES: usize = 256 * 1024;
pub const MAX_GLYPHS: usize = 512;

#[derive(Debug, Clone)]
pub struct MugenFntV1Data {
    pub def: MugenFntDef,
    pub glyphs: Vec<MugenFntGlyph>,
    pub page: PcxIndexedImage,
    pub source_size_bytes: usize,
}

impl Asset for MugenFntV1Data {}

impl MugenFntV1Data {
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MugenFntDef {
    pub size: FntVec2,
    pub spacing: FntVec2,
    pub offset: FntVec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FntVec2 {
    pub x: i32,
    pub y: i32,
}

impl FntVec2 {
    const ZERO: Self = Self { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MugenFntGlyph {
    pub ch: char,
    pub start_x: u32,
    pub width: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct MugenFntV1Loader;

impl Loader for MugenFntV1Loader {
    type Output = MugenFntV1Data;

    fn extensions(&self) -> &'static [&'static str] {
        &["fnt"]
    }

    fn load(&self, mut stream: StreamPayload, _deps: &LoadDeps) -> anyhow::Result<MugenFntV1Data> {
        let mut bytes = Vec::new();
        stream
            .by_ref()
            .take((MAX_FNT_BYTES as u64) + 1)
            .read_to_end(&mut bytes)?;
        parse_fnt_v1(&bytes)
    }
}

pub fn parse_fnt_v1(bytes: &[u8]) -> anyhow::Result<MugenFntV1Data> {
    if bytes.len() > MAX_FNT_BYTES {
        anyhow::bail!(
            "FNT source has {} bytes, cap is {MAX_FNT_BYTES}",
            bytes.len()
        );
    }
    if bytes.len() < 32 {
        anyhow::bail!("FNT source is too short for the v1 header");
    }
    if &bytes[..SIGNATURE.len()] != SIGNATURE {
        anyhow::bail!("FNT source has an invalid ElecbyteFnt signature");
    }
    if bytes[12..16] != [0, 1, 0, 0] {
        anyhow::bail!("unsupported FNT version bytes {:02x?}", &bytes[12..16]);
    }

    let pcx = checked_slice(bytes, u32_le(bytes, 16), u32_le(bytes, 20), "PCX")?;
    let text = checked_slice(bytes, u32_le(bytes, 24), u32_le(bytes, 28), "text")?;
    let page = parse_8bit_rle_pcx(pcx)?;
    let text = std::str::from_utf8(text)
        .map_err(|error| anyhow::anyhow!("FNT text metadata is not UTF-8: {error}"))?;
    let (def, glyphs) = parse_text_metadata(text)?;

    Ok(MugenFntV1Data {
        def,
        glyphs,
        page,
        source_size_bytes: bytes.len(),
    })
}

fn parse_text_metadata(text: &str) -> anyhow::Result<(MugenFntDef, Vec<MugenFntGlyph>)> {
    let mut section = Section::None;
    let mut size = None;
    let mut spacing = None;
    let mut offset = None;
    let mut font_type = None;
    let mut glyphs = Vec::new();

    for (line_index, raw_line) in text.lines().enumerate() {
        let line_number = line_index + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = match &line[1..line.len() - 1].to_ascii_lowercase()[..] {
                "def" => Section::Def,
                "map" => Section::Map,
                _ => Section::Other,
            };
            continue;
        }

        match section {
            Section::Def => {
                let (key, value) = line
                    .split_once('=')
                    .ok_or_else(|| anyhow::anyhow!("line {line_number}: malformed [Def] entry"))?;
                match key.trim().to_ascii_lowercase().as_str() {
                    "size" => size = Some(parse_pair(value, line_number, "Size")?),
                    "spacing" => spacing = Some(parse_pair(value, line_number, "Spacing")?),
                    "offset" => offset = Some(parse_pair(value, line_number, "Offset")?),
                    "type" => font_type = Some(value.trim().to_ascii_lowercase()),
                    _ => {}
                }
            }
            Section::Map => {
                let parts = line.split_whitespace().collect::<Vec<_>>();
                if parts.len() != 3 {
                    anyhow::bail!("line {line_number}: malformed [Map] glyph record");
                }
                if glyphs.len() >= MAX_GLYPHS {
                    anyhow::bail!("FNT glyph count exceeds cap {MAX_GLYPHS}");
                }
                glyphs.push(MugenFntGlyph {
                    ch: parse_char_token(parts[0], line_number)?,
                    start_x: parse_u32_token(parts[1], line_number, "start_x")?,
                    width: parse_u32_token(parts[2], line_number, "width")?,
                });
            }
            Section::None | Section::Other => {}
        }
    }

    let font_type = font_type.ok_or_else(|| anyhow::anyhow!("FNT [Def] Type is missing"))?;
    if font_type != "variable" {
        anyhow::bail!("unsupported FNT [Def] Type {font_type:?}; only Variable is supported");
    }
    let def = MugenFntDef {
        size: size.ok_or_else(|| anyhow::anyhow!("FNT [Def] Size is missing"))?,
        spacing: spacing.ok_or_else(|| anyhow::anyhow!("FNT [Def] Spacing is missing"))?,
        offset: offset.unwrap_or(FntVec2::ZERO),
    };
    if def.size.x <= 0 || def.size.y <= 0 {
        anyhow::bail!("FNT [Def] Size must be positive");
    }
    if glyphs.is_empty() {
        anyhow::bail!("FNT [Map] has no glyph records");
    }
    Ok((def, glyphs))
}

fn strip_comment(line: &str) -> &str {
    line.split_once(';').map_or(line, |(before, _)| before)
}

fn parse_pair(value: &str, line_number: usize, key: &str) -> anyhow::Result<FntVec2> {
    let (x, y) = value
        .split_once(',')
        .ok_or_else(|| anyhow::anyhow!("line {line_number}: [Def] {key} must be x,y"))?;
    Ok(FntVec2::new(
        x.trim()
            .parse()
            .map_err(|error| anyhow::anyhow!("line {line_number}: invalid {key}.x: {error}"))?,
        y.trim()
            .parse()
            .map_err(|error| anyhow::anyhow!("line {line_number}: invalid {key}.y: {error}"))?,
    ))
}

fn parse_char_token(token: &str, line_number: usize) -> anyhow::Result<char> {
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        let codepoint = u32::from_str_radix(hex, 16).map_err(|error| {
            anyhow::anyhow!("line {line_number}: invalid hex glyph token: {error}")
        })?;
        return char::from_u32(codepoint)
            .ok_or_else(|| anyhow::anyhow!("line {line_number}: invalid glyph codepoint 0x{hex}"));
    }
    let mut chars = token.chars();
    let Some(ch) = chars.next() else {
        anyhow::bail!("line {line_number}: empty glyph token");
    };
    if chars.next().is_some() {
        anyhow::bail!("line {line_number}: glyph token {token:?} is not a single character");
    }
    Ok(ch)
}

fn parse_u32_token(token: &str, line_number: usize, label: &str) -> anyhow::Result<u32> {
    token
        .parse()
        .map_err(|error| anyhow::anyhow!("line {line_number}: invalid glyph {label}: {error}"))
}

fn checked_slice<'a>(
    bytes: &'a [u8],
    offset: u32,
    len: u32,
    label: &str,
) -> anyhow::Result<&'a [u8]> {
    let offset = usize::try_from(offset)?;
    let len = usize::try_from(len)?;
    let end = offset
        .checked_add(len)
        .ok_or_else(|| anyhow::anyhow!("FNT {label} slice offset + size overflows"))?;
    bytes.get(offset..end).ok_or_else(|| {
        anyhow::anyhow!(
            "FNT {label} slice {offset}..{end} exceeds source size {}",
            bytes.len()
        )
    })
}

fn u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Def,
    Map,
    Other,
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Arc;

    use super::*;
    use crate::bitmap_font_data::build_bitmap_font_data;

    const FIXTURE: &[u8] = include_bytes!("../../assets/mugen-fonts/f-6x9f/f-6x9f.fnt");

    fn text() -> &'static str {
        "[Def]\nSize = 5,8\nSpacing = 1,1\nOffset = 0,0\nType = Variable\n[Map]\nA 0 5\n0x5B 6 5\n"
    }

    fn fnt_container(text: &str) -> Vec<u8> {
        let pcx = crate::pcx::tests_support::single_pixel_pcx();
        let pcx_offset = 64u32;
        let text_offset = pcx_offset + pcx.len() as u32;
        let mut bytes = vec![0; 64];
        bytes[..12].copy_from_slice(SIGNATURE);
        bytes[12..16].copy_from_slice(&[0, 1, 0, 0]);
        bytes[16..20].copy_from_slice(&pcx_offset.to_le_bytes());
        bytes[20..24].copy_from_slice(&(pcx.len() as u32).to_le_bytes());
        bytes[24..28].copy_from_slice(&text_offset.to_le_bytes());
        bytes[28..32].copy_from_slice(&(text.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&pcx);
        bytes.extend_from_slice(text.as_bytes());
        bytes
    }

    fn assert_send_sync_static<T: Send + Sync + 'static>() {}

    #[test]
    fn parses_fixture_with_expected_bounds() {
        let data = parse_fnt_v1(FIXTURE).expect("fixture parses");
        assert_eq!(data.source_size_bytes, 4307);
        assert_eq!(data.page.dimensions, uvec2(502, 8));
        assert_eq!(data.page.bytes_per_line, 502);
        assert_eq!(
            data.page.bytes_per_line * data.page.dimensions.y as usize,
            4016
        );
        assert_eq!(data.page.indices.len(), 4016);
        assert!(data.glyph_count() < 128);
        assert_eq!(data.def.size, FntVec2::new(5, 8));
        assert_eq!(data.def.spacing, FntVec2::new(1, 1));
        assert!(data.glyphs.iter().any(|glyph| glyph.ch == '['));

        let font = build_bitmap_font_data(&data).expect("fixture builds bitmap font data");
        assert_eq!(font.native_glyph_height_px(), 8);
    }

    #[test]
    fn rejects_bad_signature_truncated_header_and_bad_slices() {
        assert!(parse_fnt_v1(b"bad").is_err());

        let oversize = vec![0; MAX_FNT_BYTES + 1];
        assert!(parse_fnt_v1(&oversize).is_err());

        let mut bytes = fnt_container(text());
        bytes[0] = b'X';
        assert!(parse_fnt_v1(&bytes).is_err());

        let mut bytes = fnt_container(text());
        bytes[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_fnt_v1(&bytes).is_err());

        let mut bytes = fnt_container(text());
        bytes[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_fnt_v1(&bytes).is_err());
    }

    #[test]
    fn parses_def_map_comments_hex_and_duplicate_records() {
        let parsed = parse_text_metadata(
            "[Def]\nSize = 5,8 ; comment\nSpacing = 1,1\nOffset = 2,3\nType = Variable\n[Map]\nA 0 5\n0x5B 6 4 ; '['\nA 12 3\n",
        )
        .expect("metadata parses");
        assert_eq!(parsed.0.offset, FntVec2::new(2, 3));
        assert_eq!(parsed.1[1].ch, '[');
        assert_eq!(parsed.1[2].width, 3);
    }

    #[test]
    fn rejects_malformed_records_and_unsupported_type() {
        assert!(parse_text_metadata(
            "[Def]\nSize = 5,8\nSpacing = 1,1\nType = Fixed\n[Map]\nA 0 5\n"
        )
        .is_err());
        assert!(parse_text_metadata(
            "[Def]\nSize = 5,8\nSpacing = 1,1\nType = Variable\n[Map]\nAB 0 5\n"
        )
        .is_err());
        assert!(parse_text_metadata(
            "[Def]\nSize = 5,8\nSpacing = 1,1\nType = Variable\n[Map]\nA 0\n"
        )
        .is_err());

        let mut too_many =
            String::from("[Def]\nSize = 5,8\nSpacing = 1,1\nType = Variable\n[Map]\n");
        for index in 0..=MAX_GLYPHS {
            too_many.push_str(&format!("A {} 5\n", index * 6));
        }
        assert!(parse_text_metadata(&too_many).is_err());
    }

    #[test]
    fn loader_returns_send_sync_static_data() {
        assert_send_sync_static::<MugenFntV1Data>();
        let loader = MugenFntV1Loader;
        let bytes = fnt_container(text());
        let deps = LoadDeps::new(String::from("fixture.fnt"), Arc::new(NoDeps));
        let loaded = loader
            .load(Box::new(Cursor::new(bytes)), &deps)
            .expect("loader parses FNT");
        assert_eq!(loaded.def.size, FntVec2::new(5, 8));
    }

    struct NoDeps;

    impl engine::LoadDependencyRequester for NoDeps {
        fn load_custom_dependency(
            &self,
            _parent_path: &str,
            _path: AssetPath,
            _output_type: std::any::TypeId,
            _output_name: &'static str,
        ) -> anyhow::Result<engine::GenericHandleKey> {
            anyhow::bail!("test loader should not request dependencies")
        }

        fn load_image_dependency(
            &self,
            _parent_path: &str,
            _path: AssetPath,
        ) -> anyhow::Result<Image> {
            anyhow::bail!("test loader should not request image dependencies")
        }

        fn load_audio_dependency(
            &self,
            _parent_path: &str,
            _path: AssetPath,
        ) -> anyhow::Result<Sound> {
            anyhow::bail!("test loader should not request audio dependencies")
        }

        fn load_ttf_dependency(
            &self,
            _parent_path: &str,
            _path: AssetPath,
        ) -> anyhow::Result<Font> {
            anyhow::bail!("test loader should not request TTF dependencies")
        }

        fn load_binary_dependency(
            &self,
            _parent_path: &str,
            _path: AssetPath,
        ) -> anyhow::Result<BinaryAsset> {
            anyhow::bail!("test loader should not request binary dependencies")
        }
    }
}

```

### Source File: Helper module `pcx.rs`

`examples/bitmap-font-mugen/src/pcx.rs`

```rust
//! 8-bit PCX RLE and palette parsing for the bundled M.U.G.E.N FNT v1 fixture.
//!
//! This is intentionally narrow example-owned code. It supports the single-plane
//! 8-bit RLE PCX shape embedded in `f-6x9f.fnt` and rejects broader PCX variants
//! rather than becoming a general-purpose image decoder.

use engine::prelude::*;

pub const MAX_DIMENSION: u32 = 1024;
pub const MAX_DECODED_PIXELS: usize = 1_048_576;
pub const MAX_DECODED_ROW_BYTES: usize = MAX_DECODED_PIXELS;

#[derive(Debug, Clone)]
pub struct PcxIndexedImage {
    pub dimensions: UVec2,
    pub bytes_per_line: usize,
    pub indices: Vec<u8>,
    pub palette: PcxPalette,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcxPalette {
    colors: [[u8; 3]; 256],
}

impl PcxPalette {
    pub fn colors(&self) -> &[[u8; 3]; 256] {
        &self.colors
    }
}

pub fn parse_8bit_rle_pcx(bytes: &[u8]) -> anyhow::Result<PcxIndexedImage> {
    if bytes.len() < 128 + 769 {
        anyhow::bail!("PCX data is too short for a header and 256-color palette");
    }

    let header = &bytes[..128];
    if header[0] != 0x0a {
        anyhow::bail!("unsupported PCX manufacturer byte 0x{:02x}", header[0]);
    }
    if header[2] != 1 {
        anyhow::bail!(
            "unsupported PCX encoding {}; only RLE is supported",
            header[2]
        );
    }
    if header[3] != 8 {
        anyhow::bail!(
            "unsupported PCX bits-per-pixel {}; only 8-bit indexed data is supported",
            header[3]
        );
    }
    let xmin = u16_le(header, 4);
    let ymin = u16_le(header, 6);
    let xmax = u16_le(header, 8);
    let ymax = u16_le(header, 10);
    if xmax < xmin || ymax < ymin {
        anyhow::bail!("PCX bounds are inverted");
    }
    let width = u32::from(xmax - xmin) + 1;
    let height = u32::from(ymax - ymin) + 1;
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        anyhow::bail!("PCX dimensions {width}x{height} exceed {MAX_DIMENSION}x{MAX_DIMENSION}");
    }
    let pixel_count = checked_pixel_count(width, height)?;
    if pixel_count > MAX_DECODED_PIXELS {
        anyhow::bail!("PCX pixel count {pixel_count} exceeds cap {MAX_DECODED_PIXELS}");
    }

    let color_planes = header[65];
    if color_planes != 1 {
        anyhow::bail!(
            "unsupported PCX color plane count {color_planes}; only one plane is supported"
        );
    }
    let bytes_per_line = usize::from(u16_le(header, 66));
    let width_usize = usize::try_from(width)?;
    let height_usize = usize::try_from(height)?;
    if bytes_per_line < width_usize {
        anyhow::bail!("PCX bytes-per-line {bytes_per_line} is smaller than image width {width}");
    }

    let palette_offset = bytes
        .len()
        .checked_sub(769)
        .ok_or_else(|| anyhow::anyhow!("PCX data is too short for a 256-color palette"))?;
    if bytes[palette_offset] != 0x0c {
        anyhow::bail!("PCX is missing the required 256-color palette marker");
    }
    let palette = parse_palette(&bytes[palette_offset + 1..])?;
    let encoded = &bytes[128..palette_offset];
    let decoded_stride_len = bytes_per_line
        .checked_mul(height_usize)
        .ok_or_else(|| anyhow::anyhow!("PCX decoded row buffer length overflows"))?;
    if decoded_stride_len > MAX_DECODED_ROW_BYTES {
        anyhow::bail!(
            "PCX padded decoded byte count {decoded_stride_len} exceeds cap {MAX_DECODED_ROW_BYTES}"
        );
    }
    let decoded = decode_rle(encoded, decoded_stride_len)?;

    let mut indices = Vec::new();
    indices.try_reserve_exact(pixel_count)?;
    for row in decoded.chunks_exact(bytes_per_line) {
        indices.extend_from_slice(&row[..width_usize]);
    }
    debug_assert_eq!(indices.len(), pixel_count);

    Ok(PcxIndexedImage {
        dimensions: uvec2(width, height),
        bytes_per_line,
        indices,
        palette,
    })
}

fn parse_palette(bytes: &[u8]) -> anyhow::Result<PcxPalette> {
    if bytes.len() != 256 * 3 {
        anyhow::bail!("PCX palette has {} bytes, expected 768", bytes.len());
    }
    let mut colors = [[0; 3]; 256];
    for (index, chunk) in bytes.chunks_exact(3).enumerate() {
        colors[index] = [chunk[0], chunk[1], chunk[2]];
    }
    Ok(PcxPalette { colors })
}

fn decode_rle(encoded: &[u8], expected_len: usize) -> anyhow::Result<Vec<u8>> {
    let mut decoded = Vec::new();
    decoded.try_reserve_exact(expected_len)?;
    let mut index = 0;
    while decoded.len() < expected_len {
        let Some(&byte) = encoded.get(index) else {
            anyhow::bail!("PCX RLE data ended before {expected_len} decoded bytes");
        };
        index += 1;
        let (count, value) = if byte & 0xc0 == 0xc0 {
            let Some(&value) = encoded.get(index) else {
                anyhow::bail!("PCX RLE repeat marker is missing its value byte");
            };
            index += 1;
            ((byte & 0x3f) as usize, value)
        } else {
            (1, byte)
        };
        let next_len = decoded
            .len()
            .checked_add(count)
            .ok_or_else(|| anyhow::anyhow!("PCX RLE decoded length overflows"))?;
        if next_len > expected_len {
            anyhow::bail!("PCX RLE run exceeds expected decoded size");
        }
        decoded.resize(next_len, value);
    }
    Ok(decoded)
}

fn checked_pixel_count(width: u32, height: u32) -> anyhow::Result<usize> {
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| anyhow::anyhow!("PCX pixel count overflows"))?;
    usize::try_from(pixels).map_err(|_| anyhow::anyhow!("PCX pixel count is too large"))
}

fn u16_le(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcx_bytes(width: u16, height: u16, bytes_per_line: u16, body: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; 128];
        bytes[0] = 0x0a;
        bytes[1] = 5;
        bytes[2] = 1;
        bytes[3] = 8;
        bytes[8..10].copy_from_slice(&(width - 1).to_le_bytes());
        bytes[10..12].copy_from_slice(&(height - 1).to_le_bytes());
        bytes[65] = 1;
        bytes[66..68].copy_from_slice(&bytes_per_line.to_le_bytes());
        bytes.extend_from_slice(body);
        bytes.push(0x0c);
        for index in 0..=255u8 {
            bytes.extend_from_slice(&[index, index, index]);
        }
        bytes
    }

    #[test]
    fn decodes_8bit_rle_and_trims_row_padding() {
        let bytes = pcx_bytes(3, 2, 4, &[0xc4, 1, 2, 3, 4, 5]);
        let image = parse_8bit_rle_pcx(&bytes).expect("pcx parses");
        assert_eq!(image.dimensions, uvec2(3, 2));
        assert_eq!(image.bytes_per_line, 4);
        assert_eq!(image.indices, vec![1, 1, 1, 2, 3, 4]);
        assert_eq!(image.palette.colors()[42], [42, 42, 42]);
    }

    #[test]
    fn rejects_unsupported_variants_and_bad_bounds() {
        let mut bytes = pcx_bytes(1, 1, 1, &[7]);
        bytes[2] = 0;
        assert!(parse_8bit_rle_pcx(&bytes).is_err());

        let mut bytes = pcx_bytes(1, 1, 1, &[7]);
        bytes[8..10].copy_from_slice(&0u16.to_le_bytes());
        bytes[4..6].copy_from_slice(&1u16.to_le_bytes());
        assert!(parse_8bit_rle_pcx(&bytes).is_err());
    }

    #[test]
    fn rejects_truncated_rle_and_missing_palette() {
        let bytes = pcx_bytes(2, 1, 2, &[0xc2]);
        assert!(parse_8bit_rle_pcx(&bytes).is_err());

        let mut bytes = pcx_bytes(1, 1, 1, &[7]);
        let marker = bytes.len() - 769;
        bytes[marker] = 0;
        assert!(parse_8bit_rle_pcx(&bytes).is_err());
    }

    #[test]
    fn rejects_dimension_and_stride_caps_before_large_decode() {
        let mut bytes = pcx_bytes(1, 1, 1, &[7]);
        bytes[8..10].copy_from_slice(&MAX_DIMENSION.saturating_add(1).to_le_bytes()[..2]);
        assert!(parse_8bit_rle_pcx(&bytes).is_err());

        let bytes = pcx_bytes(3, 1, 2, &[1, 2]);
        assert!(parse_8bit_rle_pcx(&bytes).is_err());

        let bytes = pcx_bytes(1, 1024, u16::MAX, &[1]);
        assert!(parse_8bit_rle_pcx(&bytes).is_err());
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    pub fn single_pixel_pcx() -> Vec<u8> {
        let mut bytes = vec![0; 128];
        bytes[0] = 0x0a;
        bytes[1] = 5;
        bytes[2] = 1;
        bytes[3] = 8;
        bytes[65] = 1;
        bytes[66..68].copy_from_slice(&1u16.to_le_bytes());
        bytes.push(1);
        bytes.push(0x0c);
        for index in 0..=255u8 {
            bytes.extend_from_slice(&[index, index, index]);
        }
        bytes
    }
}

```
