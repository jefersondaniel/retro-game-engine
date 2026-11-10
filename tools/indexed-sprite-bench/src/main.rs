//! On-device measurements for indexed sprites (palette variant spike).
//!
//! Usage on an Android device (see README.md):
//!   indexed-sprite-bench [DUMP]
//!   indexed-sprite-bench scene STAGE_DUMP HUD_DUMP CHARACTER_DUMP
//!   indexed-sprite-bench engine CHARACTER_DUMP [STAGE_DUMP HUD_DUMP]
//!   indexed-sprite-bench seam [FRAMES] [LAYERS]
//! With no dump it uses a synthetic set shaped like a 720p fighter. The scene
//! mode (`scene.rs`) mixes big and small sprites in one frame.
//!
//! Sections: A CPU conversion, B upload and memory per texture format,
//! C draw cost of RGBA versus a palette-lookup shader, D draw-call batching
//! with atlases, E residency policies replayed over the set's animations.

mod atlas;
mod engine;
mod gl;
mod scene;
mod seam;
mod sim;
mod sprites;

use std::time::Instant;

use gl::{Draw, PixelFormat, Programs, Shading, Target, INDEX8, RGBA5551, RGBA8};
use sim::{Policy, Storage, Units};
use sprites::Sprite;

const MIB: f64 = 1024.0 * 1024.0;

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn mpx(pixels: u64) -> f64 {
    pixels as f64 / 1e6
}

/// Resident set size and the part mapped from the Mali GPU driver, in KiB.
fn memory_kib() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let rss = status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0);
    let smaps = std::fs::read_to_string("/proc/self/smaps").unwrap_or_default();
    let mut in_mali = false;
    let mut mali = 0;
    for line in smaps.lines() {
        // A mapping header starts with its address range, "start-end".
        let first = line.split_whitespace().next().unwrap_or("");
        if first.contains('-') && first.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            in_mali = line.contains("mali");
        } else if let Some(v) = line.strip_prefix("Rss:") {
            if in_mali {
                mali += v
                    .trim()
                    .trim_end_matches("kB")
                    .trim()
                    .parse::<u64>()
                    .unwrap_or(0);
            }
        }
    }
    (rss, mali)
}

/// Texture bytes for a sprite in a format (palette 0 for RGBA formats).
fn texture_bytes(sprite: &Sprite, format: PixelFormat, palette: &[sprites::Color]) -> Vec<u8> {
    match format.bytes_per_pixel {
        4 => {
            let mut out = Vec::new();
            sprites::convert_lut(sprite, &sprites::rgba_lut(palette), &mut out);
            sprites::as_bytes_u32(&out).to_vec()
        }
        2 => {
            let mut out = Vec::new();
            sprites::convert_lut_5551(sprite, &sprites::rgba5551_lut(palette), &mut out);
            sprites::as_bytes_u16(&out).to_vec()
        }
        _ => sprite.indices.clone(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("seam") {
        let number = |index: usize, default: u32| {
            args.get(index)
                .and_then(|value| value.parse().ok())
                .unwrap_or(default)
        };
        seam::run(number(1, 60), number(2, 4) as usize);
        return;
    }
    if args.first().map(String::as_str) == Some("scene") {
        let [stage, hud, character] = &args[1..] else {
            panic!("usage: indexed-sprite-bench scene STAGE_DUMP HUD_DUMP CHARACTER_DUMP");
        };
        scene::run(stage, hud, character);
        return;
    }
    if args.first().map(String::as_str) == Some("engine") {
        let Some(character) = args.get(1) else {
            panic!("usage: indexed-sprite-bench engine CHARACTER_DUMP [STAGE_DUMP HUD_DUMP]");
        };
        engine::run(
            character,
            args.get(2).map(String::as_str),
            args.get(3).map(String::as_str),
        );
        return;
    }
    let dump = args.first().cloned();
    let set = sprites::load(dump.as_deref()).expect("load sprite set");
    let trimmed: Vec<Sprite> = set.sprites.iter().map(Sprite::trimmed).collect();
    let box_px: u64 = set.sprites.iter().map(|s| s.pixels() as u64).sum();
    let trim_px: u64 = trimmed.iter().map(|s| s.pixels() as u64).sum();
    let opaque_px: u64 = set
        .sprites
        .iter()
        .map(|s| s.indices.iter().filter(|&&v| v != 0).count() as u64)
        .sum();
    let palette0 = &set.palettes[0];
    println!("# indexed sprite bench");
    println!(
        "set: {} | {} sprites | box {:.2} Mpx | trimmed {:.2} Mpx ({:.0}% of box) | opaque {:.0}% of box | {} palettes | {} actions",
        set.source,
        set.sprites.len(),
        mpx(box_px),
        mpx(trim_px),
        100.0 * trim_px as f64 / box_px as f64,
        100.0 * opaque_px as f64 / box_px as f64,
        set.palettes.len(),
        set.actions.len()
    );

    // A. CPU conversion -------------------------------------------------------
    println!("\n## A. CPU conversion (whole set, one palette)");
    let start = Instant::now();
    for sprite in &set.sprites {
        std::hint::black_box(sprites::convert_current(sprite, palette0));
    }
    let current = ms(start);
    let lut = sprites::rgba_lut(palette0);
    let lut5551 = sprites::rgba5551_lut(palette0);
    let mut words = Vec::new();
    let mut halves = Vec::new();
    let start = Instant::now();
    for sprite in &set.sprites {
        sprites::convert_lut(sprite, &lut, &mut words);
        std::hint::black_box(&words);
    }
    let lut_box = ms(start);
    let start = Instant::now();
    for sprite in &trimmed {
        sprites::convert_lut(sprite, &lut, &mut words);
        std::hint::black_box(&words);
    }
    let lut_trim = ms(start);
    let start = Instant::now();
    for sprite in &trimmed {
        sprites::convert_lut_5551(sprite, &lut5551, &mut halves);
        std::hint::black_box(&halves);
    }
    let lut5551_trim = ms(start);
    for (name, total, px) in [
        ("current (float per channel, box)", current, box_px),
        ("lookup table, box", lut_box, box_px),
        ("lookup table, trimmed", lut_trim, trim_px),
        ("lookup table to RGBA5551, trimmed", lut5551_trim, trim_px),
    ] {
        println!(
            "{name:<36} {total:>8.1} ms  {:>6.1} Mpx/s  {:>6.2} ms per sprite",
            mpx(px) / (total / 1000.0),
            total / set.sprites.len() as f64
        );
    }
    let mirror = |bytes_per_px: u64, px: u64| bytes_per_px * px;
    println!(
        "CPU memory per palette: today {:.1} MiB RGBA mirror (+{:.1} MiB indices once); trimmed RGBA {:.1} MiB; indices only (GPU palette) {:.1} MiB once",
        mirror(4, box_px) as f64 / MIB,
        box_px as f64 / MIB,
        mirror(4, trim_px) as f64 / MIB,
        trim_px as f64 / MIB
    );

    // GL setup ------------------------------------------------------------------
    let context = gl::create().expect("GL context");
    let g = &context.gl;
    println!("\n## Device");
    for (key, value) in gl::info(g) {
        println!("{key}: {value}");
    }
    let target = Target::new(g, 960, 540);
    let programs = Programs::new(g);
    let palette_texture = gl::texture(g, RGBA8, 256, 1, Some(&sprites::palette_texture(palette0)));
    let palette_texture2 = gl::texture(
        g,
        RGBA8,
        256,
        1,
        Some(&sprites::palette_texture(
            set.palettes.get(1).unwrap_or(palette0),
        )),
    );

    // B. Upload and memory --------------------------------------------------------
    println!("\n## B. Upload of the whole set, then one draw of each texture");
    println!(
        "{:<26} {:>9} {:>11} {:>12} {:>10} {:>12} {:>14}",
        "format", "MiB", "upload ms", "first draw", "ms/MiB", "RSS +MiB", "mali map +MiB"
    );
    let mut cost_ms_per_mib = std::collections::HashMap::new();
    for (label, format, source) in [
        ("RGBA8 box (today)", RGBA8, &set.sprites),
        ("RGBA8 trimmed", RGBA8, &trimmed),
        ("RGBA5551 trimmed", RGBA5551, &trimmed),
        ("index8 trimmed", INDEX8, &trimmed),
    ] {
        let (rss0, mali0) = memory_kib();
        let mut textures = Vec::new();
        let mut upload = 0.0;
        let mut bytes = 0u64;
        for sprite in source.iter() {
            let pixels = texture_bytes(sprite, format, palette0);
            bytes += pixels.len() as u64;
            let start = Instant::now();
            textures.push(gl::texture(
                g,
                format,
                sprite.width,
                sprite.height,
                Some(&pixels),
            ));
            upload += ms(start);
        }
        target.set_quads(
            g,
            &[target.quad([0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 1.0, 1.0])],
        );
        let shading = if format.bytes_per_pixel == 1 {
            Shading::Palette
        } else {
            Shading::Rgba
        };
        programs.use_for(g, shading);
        let start = Instant::now();
        target.begin(g);
        let draws: Vec<Draw> = textures
            .iter()
            .map(|&texture| Draw {
                texture,
                palette: (shading == Shading::Palette).then_some(palette_texture),
                first_quad: 0,
                quads: 1,
            })
            .collect();
        gl::draw(g, &draws);
        unsafe { glow::HasContext::finish(g) };
        let first_draw = ms(start);
        let (rss1, mali1) = memory_kib();
        let mib = bytes as f64 / MIB;
        cost_ms_per_mib.insert(format.bytes_per_pixel, (upload + first_draw) / mib);
        println!(
            "{label:<26} {mib:>9.1} {upload:>11.1} {first_draw:>12.1} {:>10.2} {:>12.1} {:>14.1}",
            (upload + first_draw) / mib,
            (rss1 as f64 - rss0 as f64) / 1024.0,
            (mali1 as f64 - mali0 as f64) / 1024.0
        );
        gl::delete_textures(g, textures);
    }
    let (rss_end, _) = memory_kib();
    println!("RSS after freeing: {:.1} MiB", rss_end as f64 / 1024.0);

    // C. Draw cost ------------------------------------------------------------------
    println!("\n## C. Draw cost at 960x540: RGBA texture vs index texture + palette lookup");
    let mut order: Vec<usize> = (0..trimmed.len()).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(trimmed[k].pixels()));
    let scene_sprites: Vec<usize> = order.iter().copied().take(24).collect();
    let rgba_tex: Vec<_> = scene_sprites
        .iter()
        .map(|&k| {
            let s = &trimmed[k];
            gl::texture(
                g,
                RGBA8,
                s.width,
                s.height,
                Some(&texture_bytes(s, RGBA8, palette0)),
            )
        })
        .collect();
    let rgba5551_tex: Vec<_> = scene_sprites
        .iter()
        .map(|&k| {
            let s = &trimmed[k];
            gl::texture(
                g,
                RGBA5551,
                s.width,
                s.height,
                Some(&texture_bytes(s, RGBA5551, palette0)),
            )
        })
        .collect();
    let index_tex: Vec<_> = scene_sprites
        .iter()
        .map(|&k| {
            let s = &trimmed[k];
            gl::texture(g, INDEX8, s.width, s.height, Some(&s.indices))
        })
        .collect();
    let scale = 0.75;
    for (scene, count) in [
        ("2 fighters", 2usize),
        ("24 large sprites (~4x overdraw)", 24),
    ] {
        let quads: Vec<[f32; 24]> = (0..count)
            .map(|i| {
                let s = &trimmed[scene_sprites[i]];
                let (w, h) = (s.width as f32 * scale, s.height as f32 * scale);
                let x = (i as f32 * 157.0) % (960.0 - w).max(1.0);
                let y = (i as f32 * 89.0) % (540.0 - h).max(1.0);
                target.quad([x, y, w, h], [0.0, 1.0, 1.0, 0.0])
            })
            .collect();
        target.set_quads(g, &quads);
        let draws_for = |textures: &[glow::NativeTexture], palette: Option<glow::NativeTexture>| {
            (0..count)
                .map(|i| Draw {
                    texture: textures[i],
                    palette,
                    first_quad: i,
                    quads: 1,
                })
                .collect::<Vec<_>>()
        };
        let rgba_draws = draws_for(&rgba_tex, None);
        let rgba5551_draws = draws_for(&rgba5551_tex, None);
        let index_draws = draws_for(&index_tex, Some(palette_texture));
        programs.use_for(g, Shading::Rgba);
        let rgba_ms = gl::time_frames(g, &target, 120, || gl::draw(g, &rgba_draws));
        let rgba5551_ms = gl::time_frames(g, &target, 120, || gl::draw(g, &rgba5551_draws));
        programs.use_for(g, Shading::Palette);
        let index_ms = gl::time_frames(g, &target, 120, || gl::draw(g, &index_draws));
        // Same pixels? Draw once each way and compare.
        programs.use_for(g, Shading::Rgba);
        target.begin(g);
        gl::draw(g, &rgba_draws);
        let a = target.read(g);
        programs.use_for(g, Shading::Palette);
        target.begin(g);
        gl::draw(g, &index_draws);
        let b = target.read(g);
        let differing = a.chunks(4).zip(b.chunks(4)).filter(|(x, y)| x != y).count();
        println!(
            "{scene:<34} RGBA8 {rgba_ms:>6.2} ms | RGBA5551 {rgba5551_ms:>6.2} ms | palette lookup {index_ms:>6.2} ms | pixels differing RGBA8 vs palette: {differing}"
        );
    }
    gl::delete_textures(g, rgba_tex.into_iter().chain(rgba5551_tex).chain(index_tex));

    // D. Batching with atlases --------------------------------------------------------
    println!("\n## D. Atlases: packing and draw-call batching");
    let sizes: Vec<(u32, u32)> = trimmed.iter().map(|s| (s.width, s.height)).collect();
    for page in [1024u32, 2048, 4096] {
        if sizes.iter().any(|&(w, h)| w + 1 > page || h + 1 > page) {
            println!("page {page}: a sprite does not fit");
            continue;
        }
        let packing = atlas::pack(&sizes, page, 1);
        println!(
            "page {page}x{page}: {} pages, {:.0}% filled, RGBA8 {:.0} MiB / index8 {:.0} MiB per page set",
            packing.pages,
            100.0 * packing.fill_ratio(),
            packing.pages as f64 * f64::from(page).powi(2) * 4.0 / MIB,
            packing.pages as f64 * f64::from(page).powi(2) / MIB
        );
    }
    let packing = atlas::pack(&sizes, 2048, 1);
    let small = 300usize;
    let pick: Vec<usize> = (0..small).map(|i| (i * 7) % trimmed.len()).collect();
    let small_quad = |i: usize, uv: [f32; 4]| {
        let s = &trimmed[pick[i]];
        let (w, h) = (s.width as f32 * 0.15, s.height as f32 * 0.15);
        let x = (i % 20) as f32 * 47.0;
        let y = (i / 20) as f32 * 35.0;
        target.quad([x, y, w, h], uv)
    };
    // Separate textures: one per sprite, one draw per quad.
    let separate: Vec<_> = trimmed
        .iter()
        .map(|s| {
            gl::texture(
                g,
                RGBA8,
                s.width,
                s.height,
                Some(&texture_bytes(s, RGBA8, palette0)),
            )
        })
        .collect();
    let quads: Vec<[f32; 24]> = (0..small)
        .map(|i| small_quad(i, [0.0, 1.0, 1.0, 0.0]))
        .collect();
    target.set_quads(g, &quads);
    let separate_draws: Vec<Draw> = (0..small)
        .map(|i| Draw {
            texture: separate[pick[i]],
            palette: None,
            first_quad: i,
            quads: 1,
        })
        .collect();
    programs.use_for(g, Shading::Rgba);
    let separate_ms = gl::time_frames(g, &target, 120, || gl::draw(g, &separate_draws));
    gl::delete_textures(g, separate);
    // Atlas pages: quads sorted by page, one draw per page run.
    for (format, shading) in [(RGBA8, Shading::Rgba), (INDEX8, Shading::Palette)] {
        let pages: Vec<_> = (0..packing.pages)
            .map(|_| gl::texture(g, format, 2048, 2048, None))
            .collect();
        let start = Instant::now();
        for (k, s) in trimmed.iter().enumerate() {
            let p = packing.placements[k];
            gl::sub_image(
                g,
                pages[p.page],
                format,
                (p.x, p.y, s.width, s.height),
                &texture_bytes(s, format, palette0),
            );
        }
        unsafe { glow::HasContext::finish(g) };
        let fill_ms = ms(start);
        let mut by_page: Vec<usize> = (0..small).collect();
        by_page.sort_by_key(|&i| packing.placements[pick[i]].page);
        let quads: Vec<[f32; 24]> = by_page
            .iter()
            .map(|&i| {
                let s = &trimmed[pick[i]];
                let p = packing.placements[pick[i]];
                let u0 = p.x as f32 / 2048.0;
                let v0 = p.y as f32 / 2048.0;
                let u1 = (p.x + s.width) as f32 / 2048.0;
                let v1 = (p.y + s.height) as f32 / 2048.0;
                small_quad(i, [u0, v1, u1, v0])
            })
            .collect();
        target.set_quads(g, &quads);
        let mut draws: Vec<Draw> = Vec::new();
        for (slot, &i) in by_page.iter().enumerate() {
            let page = packing.placements[pick[i]].page;
            match draws.last_mut() {
                Some(last) if last.texture == pages[page] => last.quads += 1,
                _ => draws.push(Draw {
                    texture: pages[page],
                    palette: (shading == Shading::Palette).then_some(palette_texture),
                    first_quad: slot,
                    quads: 1,
                }),
            }
        }
        programs.use_for(g, shading);
        let atlas_ms = gl::time_frames(g, &target, 120, || gl::draw(g, &draws));
        println!(
            "300 small sprites, {} atlas ({} pages, filled in {fill_ms:.0} ms): {} draws {atlas_ms:.2} ms/frame vs separate textures: 300 draws {separate_ms:.2} ms/frame",
            format.name,
            packing.pages,
            draws.len()
        );
        gl::delete_textures(g, pages);
    }
    let _ = palette_texture2;

    // E. Residency simulation -------------------------------------------------------
    let frames = 3600;
    let timeline = sim::timeline(&set, frames, 7);
    println!(
        "\n## E. Residency over {}s of two players replaying {} actions (P2 uses palette 1)",
        frames / 60,
        set.actions.len()
    );
    println!(
        "{:<20} {:<16} {:>10} {:>10} {:>13} {:>13} {:>12}",
        "storage", "policy", "uploads/s", "MiB/s", "worst frame", "peak MiB", "upload ms/s"
    );
    let box_area: Vec<u64> = set.sprites.iter().map(|s| s.pixels() as u64).collect();
    let trim_area: Vec<u64> = trimmed.iter().map(|s| s.pixels() as u64).collect();
    let seconds = frames as f64 / 60.0;
    for storage in Storage::ALL {
        let units = Units {
            storage,
            box_area: box_area.clone(),
            trim_area: trim_area.clone(),
            packing: &packing,
        };
        let per_mib = cost_ms_per_mib
            .get(&if storage.uses_palette_lookup() { 1 } else { 4 })
            .copied()
            .unwrap_or(0.0);
        for policy in [
            Policy::FrameGrace(2),
            Policy::FrameGrace(60),
            Policy::ByteBudget(8 << 20),
            Policy::ByteBudget(16 << 20),
            Policy::ByteBudget(32 << 20),
            Policy::ByteBudget(64 << 20),
        ] {
            let o = sim::simulate(&units, policy, &timeline);
            let mib_s = o.uploaded_bytes as f64 / MIB / seconds;
            println!(
                "{:<20} {:<16} {:>10.1} {:>10.2} {:>10.2} MiB {:>13.1} {:>12.1}",
                storage.name(),
                policy.name(),
                o.uploads as f64 / seconds,
                mib_s,
                o.worst_frame_bytes as f64 / MIB,
                o.peak_resident as f64 / MIB,
                mib_s * per_mib
            );
        }
    }
}
