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
