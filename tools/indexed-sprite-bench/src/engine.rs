//! Engine mode: the engine's own renderer (`engine_core::Renderer` with
//! `engine_glow::GlowRenderer`) drawing a scene built from dumps into the
//! pbuffer, timed frame by frame.
//!
//!   indexed-sprite-bench engine CHARACTER_DUMP [STAGE_DUMP HUD_DUMP]
//!
//! This exercises the shipped engine code from a single `adb` binary, with
//! no app packaging, and measures what the engine does,
//! not a model of it: indexed images and palette variants are created through
//! the public renderer API, and every frame goes through extraction, batching,
//! residency, and submission. The scene: every stage sprite (centered, bottom
//! aligned), two characters playing the character set's actions (player 2
//! uses palette 1), and up to 40 small HUD pieces, on a 1280x720 logical
//! viewport letterboxed into the 960x540 pbuffer.

use std::time::Instant;

use engine_core::host::RuntimeBuilder;
use engine_core::{
    vec2, Color, IndexedImageData, ItemId, LayerConfig, MaskPolicy, Palette, PaletteVariant,
    Projection, RendererConfig, SpriteInit, SpriteMutation, SpriteSource, UVec2, ViewportConfig,
};
use engine_gl::LibretroGlContext;
use engine_glow::{ContextOwnership, GlowRenderer};
use glow::HasContext;

use crate::sprites::{self, Frame, SpriteSet};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
const LOGICAL: UVec2 = UVec2::new(1280, 720);
const FRAMES: usize = 600;

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// The dump's palette padded to 256 colors: some sets index past their
/// stored colors, which the engine (rightly) rejects.
fn palette(colors: &[sprites::Color]) -> anyhow::Result<Palette> {
    let mut colors: Vec<Color> = colors
        .iter()
        .map(|c| Color::rgba(c.r, c.g, c.b, c.a))
        .collect();
    colors.resize(256, Color::BLACK);
    Palette::from_colors(colors)
}

struct Fighter {
    item: ItemId,
    palette: usize,
    action: usize,
    frame: usize,
    tick: u32,
}

pub fn run(character_path: &str, stage_path: Option<&str>, hud_path: Option<&str>) {
    if let Err(error) = run_inner(character_path, stage_path, hud_path) {
        eprintln!("engine mode failed: {error:#}");
        std::process::exit(1);
    }
}

/// The driver's caps, with `BENCH_MAX_TEXTURE` lowering the maximum texture
/// size so images larger than it draw as tiles, as on 2048-limit GPUs.
fn capped(mut caps: engine_core::RendererBackendCaps) -> engine_core::RendererBackendCaps {
    if let Some(max) = std::env::var("BENCH_MAX_TEXTURE")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
    {
        caps.max_texture_size = caps.max_texture_size.min(UVec2::splat(max));
        println!("max texture size capped at {max}");
    }
    caps
}

fn run_inner(
    character_path: &str,
    stage_path: Option<&str>,
    hud_path: Option<&str>,
) -> anyhow::Result<()> {
    let load = |path: &str| sprites::load(Some(path));
    let character = load(character_path)?;
    let stage = stage_path.map(load).transpose()?;
    let hud = hud_path.map(load).transpose()?;

    let context = crate::gl::create_sized(WIDTH, HEIGHT).map_err(anyhow::Error::msg)?;
    println!("# indexed sprite bench: engine renderer");
    for (key, value) in crate::gl::info(&context.gl) {
        println!("{key}: {value}");
    }
    let mut executor = unsafe {
        GlowRenderer::new(
            context.new_glow(),
            LibretroGlContext::OpenGlEs2,
            ContextOwnership::Exclusive,
            // No host limit beyond the driver's: the logical viewport is
            // larger than the pbuffer and letterboxed into it.
            UVec2::splat(u32::MAX),
        )?
    };
    let mut renderer = RuntimeBuilder::new()?.take_renderer(RendererConfig {
        viewport: ViewportConfig {
            size: LOGICAL,
            projection: Projection::Letterbox,
        },
        clear_color: Color::rgb(0.10, 0.12, 0.20),
        backend_caps: capped(executor.backend_caps()),
    })?;

    // Resources through the public API, timed like a game's loading step.
    let start = Instant::now();
    let make_variants = |renderer: &mut engine_core::Renderer,
                         set: &SpriteSet,
                         palettes: &[usize]|
     -> anyhow::Result<Vec<Vec<PaletteVariant>>> {
        let table = set
            .palettes
            .iter()
            .map(|colors| palette(colors))
            .collect::<anyhow::Result<Vec<_>>>()?;
        // One atlas per set, as a game makes one per character, stage or
        // HUD, so its sprites batch (ADR 0043).
        let atlas = renderer.create_atlas()?;
        set.sprites
            .iter()
            .map(|sprite| {
                let image = renderer.create_indexed_image_in(
                    atlas,
                    IndexedImageData::new(sprite.width, sprite.height, sprite.indices.clone())?,
                )?;
                palettes
                    .iter()
                    .map(|&slot| {
                        let index = if slot == usize::MAX {
                            sprite.palette
                        } else {
                            slot
                        };
                        let index = index.min(table.len() - 1);
                        renderer.palette_variant(
                            image,
                            table[index].clone(),
                            MaskPolicy::Index0Transparent,
                        )
                    })
                    .collect()
            })
            .collect()
    };
    // `usize::MAX` means the sprite's own palette.
    let fighters_variants = make_variants(&mut renderer, &character, &[0, 1])?;
    let stage_variants = stage
        .as_ref()
        .map(|set| make_variants(&mut renderer, set, &[usize::MAX]))
        .transpose()?;
    let hud_variants = hud
        .as_ref()
        .map(|set| make_variants(&mut renderer, set, &[usize::MAX]))
        .transpose()?;
    let create_ms = ms(start);

    let layer = renderer.create_layer(LayerConfig { priority: 0 })?;
    let mut z = 0;
    if let (Some(set), Some(variants)) = (&stage, &stage_variants) {
        for (sprite, variant) in set.sprites.iter().zip(variants) {
            let x = (LOGICAL.x as f32 - sprite.width as f32) / 2.0;
            let y = LOGICAL.y as f32 - sprite.height as f32;
            renderer.create_sprite(
                SpriteSource::PaletteVariant(variant[0]),
                SpriteInit::new(layer).z(z).position(vec2(x, y)),
            )?;
            z += 1;
        }
    }
    let actions: Vec<&Vec<Frame>> = character
        .actions
        .iter()
        .filter(|frames| frames.iter().any(|frame| frame.sprite.is_some()))
        .collect();
    anyhow::ensure!(!actions.is_empty(), "the character set has no actions");
    let first_sprite = |action: &[Frame]| action.iter().find_map(|frame| frame.sprite).unwrap_or(0);
    let mut fighters = Vec::new();
    for (player, x) in [(0usize, 360.0f32), (1, 780.0)] {
        let sprite = first_sprite(actions[player % actions.len()]);
        let item = renderer.create_sprite(
            SpriteSource::PaletteVariant(fighters_variants[sprite][player]),
            SpriteInit::new(layer)
                .z(z)
                .position(vec2(x, 120.0))
                .flip_h(player == 1),
        )?;
        z += 1;
        fighters.push(Fighter {
            item,
            palette: player,
            action: player % actions.len(),
            frame: 0,
            tick: 0,
        });
    }
    let mut hud_items = 0;
    if let (Some(set), Some(variants)) = (&hud, &hud_variants) {
        let (mut x, mut y, mut shelf) = (8.0f32, 8.0f32, 0.0f32);
        for (sprite, variant) in set.sprites.iter().zip(variants) {
            if sprite.width.max(sprite.height) > 512 || sprite.pixels() <= 1 || hud_items == 40 {
                continue;
            }
            if x + sprite.width as f32 > LOGICAL.x as f32 - 8.0 {
                x = 8.0;
                y += shelf + 4.0;
                shelf = 0.0;
            }
            renderer.create_sprite(
                SpriteSource::PaletteVariant(variant[0]),
                SpriteInit::new(layer).z(z).position(vec2(x, y)),
            )?;
            z += 1;
            hud_items += 1;
            x += sprite.width as f32 + 4.0;
            shelf = shelf.max(sprite.height as f32);
        }
    }
    println!(
        "scene: {} character sprites x 2 palettes, {} stage sprites, {} HUD pieces | resources created in {create_ms:.0} ms",
        character.sprites.len(),
        stage.as_ref().map_or(0, |set| set.sprites.len()),
        hud_items
    );

    // Frames: one animation tick each, timed with glFinish.
    let mut times = Vec::with_capacity(FRAMES);
    let (mut uploads, mut deferred, mut max_draws) = (0u32, 0u32, 0u32);
    let mut first_frame_ms = 0.0;
    for frame_index in 0..FRAMES {
        for fighter in &mut fighters {
            let action = actions[fighter.action];
            fighter.tick += 1;
            if fighter.tick >= action[fighter.frame].ticks.max(1) {
                fighter.tick = 0;
                fighter.frame += 1;
                if fighter.frame >= action.len() {
                    fighter.frame = 0;
                    fighter.action = (fighter.action + 1) % actions.len();
                }
                if let Some(sprite) = actions[fighter.action][fighter.frame].sprite {
                    renderer.update_sprite(
                        fighter.item,
                        SpriteMutation::new().source(SpriteSource::PaletteVariant(
                            fighters_variants[sprite][fighter.palette],
                        )),
                    )?;
                }
            }
        }
        let start = Instant::now();
        let stats = unsafe { executor.render(&mut renderer, UVec2::new(WIDTH, HEIGHT), None)? };
        unsafe { context.gl.finish() };
        let elapsed = ms(start);
        if frame_index == 0 {
            first_frame_ms = elapsed;
        } else {
            times.push(elapsed);
        }
        uploads += stats.texture_uploads;
        deferred += stats.deferred_texture_uploads;
        max_draws = max_draws.max(stats.draw_calls);
    }
    times.sort_by(f64::total_cmp);
    let seconds = FRAMES as f64 / 60.0;
    println!(
        "{FRAMES} frames: first {first_frame_ms:.1} ms | median {:.2} ms | p95 {:.2} ms | max {:.2} ms | uploads {:.1}/s | deferred {:.1}/s | up to {max_draws} draw calls",
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times[times.len() - 1],
        uploads as f64 / seconds,
        deferred as f64 / seconds,
    );
    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    unsafe {
        context.gl.read_pixels(
            0,
            0,
            WIDTH as i32,
            HEIGHT as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut pixels)),
        );
    }
    let hash = pixels.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    println!("last frame hash {hash:016x}");
    if let Ok(path) = std::env::var("BENCH_CAPTURE") {
        std::fs::write(&path, &pixels)?;
        println!("last frame written to {path} ({WIDTH}x{HEIGHT} RGBA, bottom row first)");
    }
    unsafe { executor.delete_with_current_context() };
    Ok(())
}
