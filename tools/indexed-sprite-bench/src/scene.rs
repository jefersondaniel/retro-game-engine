//! Scene mode: one game frame composed from three dumps (a stage with big
//! background sprites, a HUD set of small pieces with their own palettes, and
//! a character set), drawn with four storage layouts.
//!
//!   indexed-sprite-bench scene STAGE_DUMP HUD_DUMP CHARACTER_DUMP
//!
//! The frame is: every stage sprite (centered, bottom aligned), two fighters
//! (the first frame of action 0; player 2 uses palette 1), then up to 40 HUD
//! pieces no larger than `SMALL_MAX` on a side. Content is authored for 720p
//! and drawn into the 960x540 target at 0.75 scale.
//!
//! Layouts: a texture per sprite (RGBA8, as today, or index8 with a palette
//! bound per draw), and hybrids where sprites larger than `BIG` on a side keep
//! their own texture and the rest share 2048x2048 atlas pages (RGBA8 entries
//! per sprite and palette, or index8 entries per sprite with either a palette
//! bound per draw or a palette atlas so different palettes still batch). The big-sprite section measures the
//! upload hitch of each big sprite whole and as tiles no larger than 2048, the
//! GLES2/WebGL1 baseline texture size.

use std::collections::HashMap;
use std::time::Instant;

use crate::atlas;
use crate::gl::{self, Draw, PixelFormat, Programs, Shading, Target, INDEX8, RGBA8};
use crate::sprites::{self, Color, Sprite, SpriteSet};

const MIB: f64 = 1024.0 * 1024.0;
/// Default draw scale (720p content into the 960x540 target); `SCENE_SCALE=1`
/// draws 1:1 on whole pixels, where nearest sampling has no ties, to check
/// precision.
const SCALE: f32 = 0.75;
/// Sprites wider or taller than this keep their own texture in the hybrids.
const BIG: u32 = 1024;
/// HUD pieces drawn each frame are at most this large on a side.
const SMALL_MAX: u32 = 512;
const PAGE: u32 = 2048;
const BASELINE_MAX_TEXTURE: u32 = 2048;

/// One sprite drawn in the frame with one palette.
struct Piece<'a> {
    sprite: &'a Sprite,
    /// Row in the combined palette list of all three sets.
    palette: usize,
    dest: [f32; 4],
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn is_big(sprite: &Sprite) -> bool {
    sprite.width.max(sprite.height) > BIG
}

fn convert(sprite: &Sprite, format: PixelFormat, palette: &[Color]) -> Vec<u8> {
    match format.bytes_per_pixel {
        4 => {
            // A fresh buffer per variant, like the engine's conversion.
            let lut = sprites::rgba_lut(palette);
            let mut out = Vec::with_capacity(sprite.pixels() * 4);
            for &index in &sprite.indices {
                out.extend_from_slice(&lut[usize::from(index)].to_le_bytes());
            }
            out
        }
        _ => sprite.indices.clone(),
    }
}

/// Rectangles no larger than `max` covering `width` x `height`.
fn tiles(width: u32, height: u32, max: u32) -> Vec<(u32, u32, u32, u32)> {
    let mut out = Vec::new();
    for y in (0..height).step_by(max as usize) {
        for x in (0..width).step_by(max as usize) {
            out.push((x, y, max.min(width - x), max.min(height - y)));
        }
    }
    out
}

fn sub_rect(pixels: &[u8], width: u32, bpp: u32, (x, y, w, h): (u32, u32, u32, u32)) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * bpp) as usize);
    for row in y..y + h {
        let start = ((row * width + x) * bpp) as usize;
        out.extend_from_slice(&pixels[start..start + (w * bpp) as usize]);
    }
    out
}

/// Merges consecutive quads that bind the same textures into one draw.
fn batch(bindings: &[(glow::NativeTexture, Option<glow::NativeTexture>)]) -> Vec<Draw> {
    let mut draws: Vec<Draw> = Vec::new();
    for (slot, &(texture, palette)) in bindings.iter().enumerate() {
        match draws.last_mut() {
            Some(last) if last.texture == texture && last.palette == palette => last.quads += 1,
            _ => draws.push(Draw {
                texture,
                palette,
                first_quad: slot,
                quads: 1,
            }),
        }
    }
    draws
}

const WHOLE: [f32; 4] = [0.0, 1.0, 1.0, 0.0];

fn atlas_uv(placement: atlas::Placement, sprite: &Sprite) -> [f32; 4] {
    let page = PAGE as f32;
    [
        placement.x as f32 / page,
        (placement.y + sprite.height) as f32 / page,
        (placement.x + sprite.width) as f32 / page,
        placement.y as f32 / page,
    ]
}

pub fn run(stage_path: &str, hud_path: &str, character_path: &str) {
    let load = |path: &str| sprites::load(Some(path)).expect("load dump");
    let sets: [SpriteSet; 3] = [load(stage_path), load(hud_path), load(character_path)];
    let [stage, hud, character] = &sets;

    // Combined palette rows: each set's palettes in order.
    let mut palettes: Vec<&[Color]> = Vec::new();
    let mut first_row = [0usize; 3];
    for (k, set) in sets.iter().enumerate() {
        first_row[k] = palettes.len();
        palettes.extend(set.palettes.iter().map(Vec::as_slice));
    }
    let row =
        |set: usize, palette: usize| first_row[set] + palette.min(sets[set].palettes.len() - 1);

    // The frame. Destinations start on whole pixels.
    let scale: f32 = std::env::var("SCENE_SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SCALE);
    let at = |x: f32, y: f32, w: f32, h: f32| [x.floor(), y.floor(), w, h];
    let mut pieces: Vec<Piece> = Vec::new();
    for sprite in &stage.sprites {
        let (w, h) = (sprite.width as f32 * scale, sprite.height as f32 * scale);
        pieces.push(Piece {
            sprite,
            palette: row(0, sprite.palette),
            dest: at((960.0 - w) / 2.0, 0.0, w, h),
        });
    }
    let standing = character
        .actions
        .iter()
        .flatten()
        .find_map(|frame| frame.sprite)
        .unwrap_or(0);
    for (player, x) in [(0usize, 330.0f32), (1, 630.0)] {
        let sprite = &character.sprites[standing];
        let palette = if player == 0 { sprite.palette } else { 1 };
        let (w, h) = (sprite.width as f32 * scale, sprite.height as f32 * scale);
        pieces.push(Piece {
            sprite,
            palette: row(2, palette),
            dest: at(x - w / 2.0, 40.0, w, h),
        });
    }
    let (mut x, mut y, mut shelf) = (8.0f32, 532.0f32, 0.0f32);
    for sprite in hud
        .sprites
        .iter()
        .filter(|s| s.width.max(s.height) <= SMALL_MAX && s.pixels() > 1)
        .take(40)
    {
        let (w, h) = (sprite.width as f32 * scale, sprite.height as f32 * scale);
        if x + w > 952.0 {
            x = 8.0;
            y -= shelf + 4.0;
            shelf = 0.0;
        }
        pieces.push(Piece {
            sprite,
            palette: row(1, sprite.palette),
            dest: at(x, y - h, w, h),
        });
        x += w + 4.0;
        shelf = shelf.max(h);
    }

    println!("# indexed sprite bench: scene");
    for (name, set) in ["stage", "hud", "character"].iter().zip(&sets) {
        let mut sizes: Vec<_> = set
            .sprites
            .iter()
            .map(|s| (s.pixels(), s.width, s.height))
            .collect();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        let largest: Vec<String> = sizes
            .iter()
            .take(3)
            .map(|(_, w, h)| format!("{w}x{h}"))
            .collect();
        println!(
            "{name:<9} {} | {} sprites, {:.2} Mpx, {} larger than {BIG} | {} palettes | largest {}",
            set.source,
            set.sprites.len(),
            sizes.iter().map(|s| s.0).sum::<usize>() as f64 / 1e6,
            set.sprites.iter().filter(|s| is_big(s)).count(),
            set.palettes.len(),
            largest.join(", ")
        );
    }
    let big_pieces = pieces.iter().filter(|p| is_big(p.sprite)).count();
    println!(
        "frame: {} pieces ({} big, {} stage, 2 fighters, {} HUD) using {} distinct palettes",
        pieces.len(),
        big_pieces,
        stage.sprites.len(),
        pieces.len() - stage.sprites.len() - 2,
        pieces
            .iter()
            .map(|p| p.palette)
            .collect::<std::collections::HashSet<_>>()
            .len()
    );

    let context = gl::create().expect("GL context");
    let g = &context.gl;
    for (key, value) in gl::info(g) {
        println!("{key}: {value}");
    }
    println!("shader family: {} | scale {scale}", gl::shader_family());
    let target = Target::new(g, 960, 540);
    let programs = Programs::new(g);

    // Big sprites: CPU conversion and upload hitch -------------------------------
    println!("\n## Big sprites: one-time cost when first shown (convert + upload + first draw)");
    println!(
        "{:<12} {:>10} {:>10} {:>12} {:>12} {:>14} {:>14}",
        "sprite", "RGBA MiB", "LUT ms", "RGBA8 ms", "index8 ms", "RGBA8 tiled", "index8 tiled"
    );
    let bigs: Vec<(&str, &Sprite, usize)> = sets
        .iter()
        .enumerate()
        .flat_map(|(k, set)| {
            let name = ["stage", "hud", "character"][k];
            set.sprites
                .iter()
                .filter(|s| is_big(s))
                .map(move |s| (name, s, k))
        })
        .collect();
    target.set_quads(g, &[target.quad([0.0, 0.0, 960.0, 540.0], WHOLE)]);
    let palette_0 = gl::texture(
        g,
        RGBA8,
        256,
        1,
        Some(&sprites::palette_texture(palettes[0])),
    );
    for (name, sprite, set) in &bigs {
        let palette = palettes[row(*set, sprite.palette)];
        let start = Instant::now();
        let rgba = convert(sprite, RGBA8, palette);
        let lut_ms = ms(start);
        let mut cells = Vec::new();
        for (format, shading, pixels) in [
            (RGBA8, Shading::Rgba, &rgba),
            (INDEX8, Shading::Palette, &sprite.indices),
        ] {
            for max in [u32::MAX, BASELINE_MAX_TEXTURE] {
                programs.use_for(g, shading);
                let start = Instant::now();
                let parts: Vec<_> = tiles(sprite.width, sprite.height, max.min(1 << 15))
                    .into_iter()
                    .map(|rect| {
                        let bytes = sub_rect(pixels, sprite.width, format.bytes_per_pixel, rect);
                        gl::texture(g, format, rect.2, rect.3, Some(&bytes))
                    })
                    .collect();
                target.begin(g);
                let draws: Vec<Draw> = parts
                    .iter()
                    .map(|&texture| Draw {
                        texture,
                        palette: (shading == Shading::Palette).then_some(palette_0),
                        first_quad: 0,
                        quads: 1,
                    })
                    .collect();
                gl::draw(g, &draws);
                unsafe { glow::HasContext::finish(g) };
                cells.push((ms(start), parts.len()));
                gl::delete_textures(g, parts);
            }
        }
        println!(
            "{:<12} {:>10.1} {:>10.1} {:>12.1} {:>12.1} {:>9.1} ({}) {:>9.1} ({})",
            format!("{name} {}x{}", sprite.width, sprite.height),
            rgba.len() as f64 / MIB,
            lut_ms,
            cells[0].0,
            cells[2].0,
            cells[1].0,
            cells[1].1,
            cells[3].0,
            cells[3].1,
        );
    }

    // Frame layouts -----------------------------------------------------------------
    println!("\n## Frame cost by layout (120 frames each, 960x540, blending on)");
    let mut palette_rows = Vec::new();
    for palette in &palettes {
        palette_rows.extend(sprites::palette_texture(palette));
    }
    let palette_textures: Vec<_> = palettes
        .iter()
        .map(|p| gl::texture(g, RGBA8, 256, 1, Some(&sprites::palette_texture(p))))
        .collect();
    let palette_atlas = gl::texture(g, RGBA8, 256, palettes.len() as u32, Some(&palette_rows));
    programs.set_palette_rows(g, palettes.len());

    let key = |p: &Piece| p.sprite as *const Sprite;
    let mut outputs: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut report = |name: &'static str,
                      shading: Shading,
                      quads: Vec<[f32; 24]>,
                      bindings: Vec<(glow::NativeTexture, Option<glow::NativeTexture>)>,
                      textures: Vec<glow::NativeTexture>,
                      bytes: u64,
                      upload_ms: f64| {
        target.set_quads(g, &quads);
        let draws = batch(&bindings);
        programs.use_for(g, shading);
        let frame_ms = gl::time_frames(g, &target, 120, || gl::draw(g, &draws));
        target.begin(g);
        gl::draw(g, &draws);
        outputs.push((name, target.read(g)));
        println!(
            "{name:<44} {:>3} draws {frame_ms:>7.2} ms/frame | textures {:>6.1} MiB, {:>3} | upload {upload_ms:>6.1} ms",
            draws.len(),
            bytes as f64 / MIB,
            textures.len(),
        );
        gl::delete_textures(g, textures);
    };

    // 1. RGBA8, a texture per sprite and palette (today).
    {
        let start = Instant::now();
        let mut made: HashMap<(*const Sprite, usize), glow::NativeTexture> = HashMap::new();
        let mut bytes = 0;
        let bindings: Vec<_> = pieces
            .iter()
            .map(|p| {
                let texture = *made.entry((key(p), p.palette)).or_insert_with(|| {
                    let pixels = convert(p.sprite, RGBA8, palettes[p.palette]);
                    bytes += pixels.len() as u64;
                    gl::texture(g, RGBA8, p.sprite.width, p.sprite.height, Some(&pixels))
                });
                (texture, None)
            })
            .collect();
        let upload = ms(start);
        let quads = pieces.iter().map(|p| target.quad(p.dest, WHOLE)).collect();
        let textures = made.into_values().collect();
        report(
            "RGBA8, texture per sprite+palette (today)",
            Shading::Rgba,
            quads,
            bindings,
            textures,
            bytes,
            upload,
        );
    }

    // 2. index8, a texture per sprite, a palette texture bound per draw.
    {
        let start = Instant::now();
        let mut made: HashMap<*const Sprite, glow::NativeTexture> = HashMap::new();
        let mut bytes = 0;
        let bindings: Vec<_> = pieces
            .iter()
            .map(|p| {
                let texture = *made.entry(key(p)).or_insert_with(|| {
                    bytes += p.sprite.indices.len() as u64;
                    gl::texture(
                        g,
                        INDEX8,
                        p.sprite.width,
                        p.sprite.height,
                        Some(&p.sprite.indices),
                    )
                });
                (texture, Some(palette_textures[p.palette]))
            })
            .collect();
        let upload = ms(start);
        let quads = pieces.iter().map(|p| target.quad(p.dest, WHOLE)).collect();
        let textures = made.into_values().collect();
        report(
            "index8, texture per sprite, palette per draw",
            Shading::Palette,
            quads,
            bindings,
            textures,
            bytes,
            upload,
        );
    }

    // 3 to 5. Hybrids: big sprites standalone, the rest in atlas pages; index8
    // either binds a palette per draw or reads rows of one palette atlas.
    for (format, palette_atlas_rows) in [(RGBA8, false), (INDEX8, false), (INDEX8, true)] {
        let start = Instant::now();
        let indexed = format.bytes_per_pixel == 1;
        // Atlas entries: per sprite for index8, per sprite and palette for RGBA8.
        let entry_of = |p: &Piece| (key(p), if indexed { 0 } else { p.palette });
        let mut entries: Vec<(&Piece, (*const Sprite, usize))> = Vec::new();
        for p in pieces.iter().filter(|p| !is_big(p.sprite)) {
            if !entries.iter().any(|(_, e)| *e == entry_of(p)) {
                entries.push((p, entry_of(p)));
            }
        }
        let sizes: Vec<(u32, u32)> = entries
            .iter()
            .map(|(p, _)| (p.sprite.width, p.sprite.height))
            .collect();
        let packing = atlas::pack(&sizes, PAGE, 1);
        let pages: Vec<_> = (0..packing.pages)
            .map(|_| gl::texture(g, format, PAGE, PAGE, None))
            .collect();
        let mut bytes = u64::from(PAGE * PAGE * format.bytes_per_pixel) * pages.len() as u64;
        for (k, (p, _)) in entries.iter().enumerate() {
            let place = packing.placements[k];
            let pixels = convert(p.sprite, format, palettes[p.palette]);
            gl::sub_image(
                g,
                pages[place.page],
                format,
                (place.x, place.y, p.sprite.width, p.sprite.height),
                &pixels,
            );
        }
        let mut standalone: HashMap<(*const Sprite, usize), glow::NativeTexture> = HashMap::new();
        let mut quads = Vec::new();
        let mut bindings = Vec::new();
        for p in &pieces {
            let (texture, uv) = if is_big(p.sprite) {
                let texture = *standalone.entry(entry_of(p)).or_insert_with(|| {
                    let pixels = convert(p.sprite, format, palettes[p.palette]);
                    bytes += pixels.len() as u64;
                    gl::texture(g, format, p.sprite.width, p.sprite.height, Some(&pixels))
                });
                (texture, WHOLE)
            } else {
                let k = entries.iter().position(|(_, e)| *e == entry_of(p)).unwrap();
                let place = packing.placements[k];
                (pages[place.page], atlas_uv(place, p.sprite))
            };
            let (uv, palette) = match (indexed, palette_atlas_rows) {
                (false, _) => (uv, None),
                (true, false) => (uv, Some(palette_textures[p.palette])),
                (true, true) => (gl::palette_row_uv(uv, p.palette), Some(palette_atlas)),
            };
            quads.push(target.quad(p.dest, uv));
            bindings.push((texture, palette));
        }
        unsafe { glow::HasContext::finish(g) };
        let upload = ms(start);
        let textures = pages.into_iter().chain(standalone.into_values()).collect();
        match (indexed, palette_atlas_rows) {
            (false, _) => report(
                "RGBA8 hybrid: big standalone + atlas",
                Shading::Rgba,
                quads,
                bindings,
                textures,
                bytes,
                upload,
            ),
            (true, false) => report(
                "index8 hybrid, palette per draw",
                Shading::Palette,
                quads,
                bindings,
                textures,
                bytes,
                upload,
            ),
            (true, true) => report(
                "index8 hybrid, palette atlas",
                Shading::PaletteAtlas,
                quads,
                bindings,
                textures,
                bytes,
                upload,
            ),
        }
    }

    // 6. One shared palette texture rewritten before every draw that changes
    // palette: a common first design. A tiled GPU defers drawing to the end of
    // the frame, so the driver must keep a copy of the texture for every
    // pending draw that read the old contents, or flush.
    {
        let mut made: HashMap<*const Sprite, glow::NativeTexture> = HashMap::new();
        for p in &pieces {
            made.entry(key(p)).or_insert_with(|| {
                gl::texture(
                    g,
                    INDEX8,
                    p.sprite.width,
                    p.sprite.height,
                    Some(&p.sprite.indices),
                )
            });
        }
        let shared = gl::texture(g, RGBA8, 256, 1, None);
        let rows: Vec<Vec<u8>> = palettes
            .iter()
            .map(|p| sprites::palette_texture(p))
            .collect();
        target.set_quads(
            g,
            &pieces
                .iter()
                .map(|p| target.quad(p.dest, WHOLE))
                .collect::<Vec<_>>(),
        );
        programs.use_for(g, Shading::Palette);
        let mut frame = || {
            let mut current = usize::MAX;
            for (k, p) in pieces.iter().enumerate() {
                if p.palette != current {
                    gl::sub_image(g, shared, RGBA8, (0, 0, 256, 1), &rows[p.palette]);
                    current = p.palette;
                }
                let draw = Draw {
                    texture: made[&key(p)],
                    palette: Some(shared),
                    first_quad: k,
                    quads: 1,
                };
                gl::draw(g, &[draw]);
            }
        };
        let frame_ms = gl::time_frames(g, &target, 120, &mut frame);
        target.begin(g);
        frame();
        let name = "index8 per sprite, one palette texture rewritten per draw";
        outputs.push((name, target.read(g)));
        println!(
            "{name:<44} {:>3} draws {frame_ms:>7.2} ms/frame | palette rewritten {} times per frame",
            pieces.len(),
            pieces.windows(2).filter(|w| w[0].palette != w[1].palette).count() + 1
        );
        gl::delete_textures(g, made.into_values().chain([shared]));
    }

    // Each index8 layout must match its RGBA8 counterpart exactly. Atlas and
    // per-sprite layouts differ slightly from each other at 0.75 scale: some
    // pixel centers land exactly on texel edges, and nearest sampling breaks
    // those ties differently for different UV ranges.
    // A hash per layout compares runs with different shader families: equal
    // hashes at SCENE_SCALE=1 mean the same pixels.
    for (name, pixels) in &outputs {
        let hash = pixels.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
        println!("output hash {hash:016x} \"{name}\"");
    }
    for (rgba, indexed) in [(0, 1), (2, 3), (2, 4), (0, 5)] {
        let differing = outputs[rgba]
            .1
            .chunks(4)
            .zip(outputs[indexed].1.chunks(4))
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "pixels differing: {differing:>6} in \"{}\" vs \"{}\"",
            outputs[indexed].0, outputs[rgba].0
        );
    }
    gl::delete_textures(
        g,
        palette_textures
            .into_iter()
            .chain([palette_atlas, palette_0]),
    );
}
