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
