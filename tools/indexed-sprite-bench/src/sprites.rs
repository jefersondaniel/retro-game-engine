//! Indexed sprite data and the CPU conversions being compared.
//!
//! Sprites come from a generic dump (`IDXS`, written by a converter kept
//! outside the repository; see the README) or, without one, from a
//! deterministic synthetic set shaped like a 720p fighter: 281 sprites of
//! 200..360 px a side, a transparent margin around an elliptical silhouette,
//! and runs of palette indices inside it.

use std::io::{self, Read};

pub struct Sprite {
    pub width: u32,
    pub height: u32,
    /// Index into the set's palettes that the sprite is drawn with.
    pub palette: usize,
    pub indices: Vec<u8>,
}

impl Sprite {
    pub fn pixels(&self) -> usize {
        self.indices.len()
    }

    /// The sprite cropped to its non-transparent pixels (index != 0), as the
    /// engine could store it with a draw offset. Fully transparent sprites
    /// become 1x1.
    pub fn trimmed(&self) -> Sprite {
        let (w, h) = (self.width as usize, self.height as usize);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            let row = &self.indices[y * w..(y + 1) * w];
            if let (Some(first), Some(last)) = (
                row.iter().position(|&v| v != 0),
                row.iter().rposition(|&v| v != 0),
            ) {
                x0 = x0.min(first);
                x1 = x1.max(last + 1);
                y0 = y0.min(y);
                y1 = y + 1;
            }
        }
        if x0 >= x1 || y0 >= y1 {
            return Sprite {
                width: 1,
                height: 1,
                palette: self.palette,
                indices: vec![0],
            };
        }
        let mut indices = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            indices.extend_from_slice(&self.indices[y * w + x0..y * w + x1]);
        }
        Sprite {
            width: (x1 - x0) as u32,
            height: (y1 - y0) as u32,
            palette: self.palette,
            indices,
        }
    }
}

/// Engine palette colors are f32 RGBA (`engine_core::Color`).
#[derive(Clone, Copy)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub sprite: Option<usize>,
    pub ticks: u32,
}

pub struct SpriteSet {
    pub source: String,
    pub sprites: Vec<Sprite>,
    pub palettes: Vec<Vec<Color>>,
    pub actions: Vec<Vec<Frame>>,
}

pub fn load(path: Option<&str>) -> io::Result<SpriteSet> {
    match path {
        Some(path) => load_dump(path),
        None => Ok(synthetic()),
    }
}

fn read_u16(r: &mut impl Read) -> io::Result<u16> {
    let mut b = [0; 2];
    r.read_exact(&mut b)?;
    Ok(u16::from_le_bytes(b))
}

fn read_u32(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn load_dump(path: &str) -> io::Result<SpriteSet> {
    let bytes = std::fs::read(path)?;
    let mut r = bytes.as_slice();
    let mut magic = [0; 4];
    r.read_exact(&mut magic)?;
    if &magic != b"IDXS" || read_u32(&mut r)? != 1 {
        return Err(io::Error::other("not an IDXS v1 dump"));
    }
    let mut palettes = Vec::new();
    for _ in 0..read_u32(&mut r)? {
        let mut colors = Vec::new();
        for _ in 0..read_u32(&mut r)? {
            let mut c = [0u8; 4];
            r.read_exact(&mut c)?;
            colors.push(Color {
                r: f32::from(c[0]) / 255.0,
                g: f32::from(c[1]) / 255.0,
                b: f32::from(c[2]) / 255.0,
                a: f32::from(c[3]) / 255.0,
            });
        }
        palettes.push(colors);
    }
    let mut sprites = Vec::new();
    for _ in 0..read_u32(&mut r)? {
        let width = u32::from(read_u16(&mut r)?);
        let height = u32::from(read_u16(&mut r)?);
        let palette = usize::from(read_u16(&mut r)?);
        let mut indices = vec![0; (width * height) as usize];
        r.read_exact(&mut indices)?;
        sprites.push(Sprite {
            width,
            height,
            palette,
            indices,
        });
    }
    let mut actions = Vec::new();
    for _ in 0..read_u32(&mut r)? {
        let mut frames = Vec::new();
        for _ in 0..read_u32(&mut r)? {
            let sprite = read_u32(&mut r)? as i32;
            let ticks = u32::from(read_u16(&mut r)?);
            frames.push(Frame {
                sprite: usize::try_from(sprite).ok().filter(|&s| s < sprites.len()),
                ticks,
            });
        }
        actions.push(frames);
    }
    Ok(SpriteSet {
        source: path.to_string(),
        sprites,
        palettes,
        actions,
    })
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn range(&mut self, low: u32, high: u32) -> u32 {
        low + (self.next() % u64::from(high - low)) as u32
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Deterministic pseudo-random source shared with the simulations.
pub struct Random(Rng);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(Rng(seed))
    }

    pub fn below(&mut self, high: usize) -> usize {
        self.0.range(0, high as u32) as usize
    }
}

fn synthetic() -> SpriteSet {
    let mut rng = Rng(0x5eed_1234_abcd_0001);
    let sprites: Vec<Sprite> = (0..281)
        .map(|_| {
            let width = rng.range(200, 361);
            let height = rng.range(200, 361);
            let mut indices = vec![0u8; (width * height) as usize];
            let (cx, cy) = (width as f32 / 2.0, height as f32 / 2.0);
            let (rx, ry) = (cx * 0.8, cy * 0.9);
            for y in 0..height {
                let mut current = rng.range(1, 32) as u8;
                for x in 0..width {
                    let dx = (x as f32 - cx) / rx;
                    let dy = (y as f32 - cy) / ry;
                    if dx * dx + dy * dy > 1.0 {
                        continue;
                    }
                    if rng.next() % 100 < 15 {
                        current = rng.range(1, 32) as u8;
                    }
                    indices[(y * width + x) as usize] = current;
                }
            }
            Sprite {
                width,
                height,
                palette: 0,
                indices,
            }
        })
        .collect();
    let palettes = (0..2)
        .map(|_| {
            (0..256)
                .map(|index| Color {
                    r: rng.unit(),
                    g: rng.unit(),
                    b: rng.unit(),
                    a: if index == 0 { 0.0 } else { 1.0 },
                })
                .collect()
        })
        .collect();
    // Ten looping "actions" of 4..12 frames over consecutive sprites.
    let mut actions = Vec::new();
    let mut next = 0;
    for _ in 0..30 {
        let len = rng.range(4, 13) as usize;
        actions.push(
            (0..len)
                .map(|k| Frame {
                    sprite: Some((next + k) % 281),
                    ticks: rng.range(2, 8),
                })
                .collect(),
        );
        next = (next + len) % 281;
    }
    SpriteSet {
        source: "synthetic".to_string(),
        sprites,
        palettes,
        actions,
    }
}

fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn color_at(palette: &[Color], index: usize) -> Color {
    palette.get(index).copied().unwrap_or(Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    })
}

/// The engine's current conversion (`convert_palette_variant`): a fresh zeroed
/// RGBA buffer, then per pixel a bounds-checked palette lookup and four
/// float-to-byte conversions, skipping index 0 (`Index0Transparent`).
pub fn convert_current(sprite: &Sprite, palette: &[Color]) -> Vec<u8> {
    let mut pixels = vec![0u8; sprite.pixels() * 4];
    for (offset, index) in sprite.indices.iter().copied().enumerate() {
        if index == 0 {
            continue;
        }
        let color = color_at(palette, index as usize);
        let base = offset * 4;
        pixels[base] = channel(color.r);
        pixels[base + 1] = channel(color.g);
        pixels[base + 2] = channel(color.b);
        pixels[base + 3] = channel(color.a);
    }
    pixels
}

/// Palette resolved once to 256 packed RGBA8 words (index 0 transparent).
pub fn rgba_lut(palette: &[Color]) -> [u32; 256] {
    let mut lut = [0u32; 256];
    for (index, slot) in lut.iter_mut().enumerate().skip(1) {
        let color = color_at(palette, index);
        *slot = u32::from_le_bytes([
            channel(color.r),
            channel(color.g),
            channel(color.b),
            channel(color.a),
        ]);
    }
    lut
}

/// Palette resolved once to RGBA5551 (`UNSIGNED_SHORT_5_5_5_1`).
pub fn rgba5551_lut(palette: &[Color]) -> [u16; 256] {
    let mut lut = [0u16; 256];
    for (index, slot) in lut.iter_mut().enumerate().skip(1) {
        let color = color_at(palette, index);
        let r = u16::from(channel(color.r) >> 3);
        let g = u16::from(channel(color.g) >> 3);
        let b = u16::from(channel(color.b) >> 3);
        let a = u16::from(color.a >= 0.5);
        *slot = (r << 11) | (g << 6) | (b << 1) | a;
    }
    lut
}

/// One table lookup and one 32-bit store per pixel.
pub fn convert_lut(sprite: &Sprite, lut: &[u32; 256], out: &mut Vec<u32>) {
    out.clear();
    out.extend(sprite.indices.iter().map(|&index| lut[index as usize]));
}

pub fn convert_lut_5551(sprite: &Sprite, lut: &[u16; 256], out: &mut Vec<u16>) {
    out.clear();
    out.extend(sprite.indices.iter().map(|&index| lut[index as usize]));
}

/// Packed RGBA8 bytes of a 256x1 palette texture for the GPU lookup path.
pub fn palette_texture(palette: &[Color]) -> Vec<u8> {
    rgba_lut(palette)
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

pub fn as_bytes_u32(words: &[u32]) -> &[u8] {
    // SAFETY: u32 has no padding and a stricter alignment than u8.
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), words.len() * 4) }
}

pub fn as_bytes_u16(words: &[u16]) -> &[u8] {
    // SAFETY: u16 has no padding and a stricter alignment than u8.
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), words.len() * 2) }
}
