//! Time and memory of making palette variants (issue #53), with no GPU or
//! window, so it runs from `adb shell` on any Android device, on a desktop,
//! and under Node as WASI. See the README for how to build and read it.
//!
//! Each case prints one line, and time is per call. `kept` counts live heap
//! bytes across the whole run through a counting allocator, so it covers the
//! variants, the cache and the palette rows together, not one owner.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

use anyhow::Result;
use engine_core::host::{
    extract_render_primitives_into, RenderPrimitiveScratch, RendererOutputContext, RuntimeBuilder,
};
use engine_core::{
    vec2, Atlas, Color, IndexedImage, IndexedImageData, LayerConfig, MaskPolicy, Palette,
    PaletteVariant, Renderer, RendererConfig, SpriteInit, SpriteSource,
};

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: forwards every call to `System` unchanged; the counter only observes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(pointer, layout)
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        LIVE.fetch_add(size, Relaxed);
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.realloc(pointer, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const IMAGES: usize = 1400;
const VARIANTS: usize = IMAGES * 2;

fn palette(colors: usize, seed: u32) -> Palette {
    let colors: Vec<Color> = (0..colors)
        .map(|index| {
            let v = ((index as u32 * 7 + seed) % 256) as f32 / 255.0;
            Color::rgba(v, 1.0 - v, v * 0.5, 1.0)
        })
        .collect();
    Palette::from_colors(colors).unwrap()
}

/// A palette no other seed produces: the first color carries the seed.
fn distinct_palette(colors: usize, seed: u32) -> Palette {
    let mut list = palette(colors, 0).colors().to_vec();
    list[0] = Color::rgba(seed as f32 / 65536.0, 0.0, 0.0, 1.0);
    Palette::from_colors(list).unwrap()
}

fn renderer() -> Result<Renderer> {
    RuntimeBuilder::new()?.take_renderer(RendererConfig::default())
}

fn image(
    renderer: &mut Renderer,
    atlas: Atlas,
    index: usize,
    colors: usize,
) -> Result<IndexedImage> {
    let data = IndexedImageData::new(32, 32, vec![(index % colors) as u8; 32 * 32])?;
    renderer.create_indexed_image_in(atlas, data)
}

fn micros_per_call(seconds: f64, calls: usize) -> f64 {
    seconds / calls as f64 * 1e6
}

/// Two palettes shared by every image, built anew for each call: what a game
/// does when it treats a palette as throwaway input.
fn shared_built_per_call(colors: usize) -> Result<()> {
    let mut renderer = renderer()?;
    let atlas = renderer.create_atlas()?;
    let start = LIVE.load(Relaxed);
    let (mut made, mut built, mut varied) = (0.0, 0.0, 0.0);
    let mut held: Vec<PaletteVariant> = Vec::with_capacity(VARIANTS);
    for index in 0..IMAGES {
        let clock = Instant::now();
        let indexed = image(&mut renderer, atlas, index, colors)?;
        made += clock.elapsed().as_secs_f64();
        for side in 0..2 {
            let clock = Instant::now();
            let palette = palette(colors, side);
            built += clock.elapsed().as_secs_f64();
            let clock = Instant::now();
            held.push(renderer.palette_variant(indexed, palette, MaskPolicy::Index0Transparent)?);
            varied += clock.elapsed().as_secs_f64();
        }
    }
    let kept = LIVE.load(Relaxed) - start;
    println!(
        "built per call  {colors:3} colours: image {:.1} us, palette {:.1} us, variant {:.1} us; total {:.0} ms; kept {:.1} KB per variant ({:.1} MB)",
        micros_per_call(made, IMAGES),
        micros_per_call(built, VARIANTS),
        micros_per_call(varied, VARIANTS),
        (made + built + varied) * 1e3,
        kept as f64 / VARIANTS as f64 / 1024.0,
        kept as f64 / 1048576.0,
    );
    std::hint::black_box(&held);
    Ok(())
}

/// The same two palettes, built once and cloned for each call.
fn shared_cloned(colors: usize) -> Result<()> {
    let mut renderer = renderer()?;
    let atlas = renderer.create_atlas()?;
    let palettes = [palette(colors, 0), palette(colors, 1)];
    let start = LIVE.load(Relaxed);
    let (mut made, mut varied) = (0.0, 0.0);
    let mut held: Vec<PaletteVariant> = Vec::with_capacity(VARIANTS);
    for index in 0..IMAGES {
        let clock = Instant::now();
        let indexed = image(&mut renderer, atlas, index, colors)?;
        made += clock.elapsed().as_secs_f64();
        for palette in &palettes {
            let clock = Instant::now();
            held.push(renderer.palette_variant(
                indexed,
                palette.clone(),
                MaskPolicy::Index0Transparent,
            )?);
            varied += clock.elapsed().as_secs_f64();
        }
    }
    let kept = LIVE.load(Relaxed) - start;
    println!(
        "built once      {colors:3} colours: variant {:.1} us; total {:.0} ms; kept {:.1} KB per variant ({:.1} MB)",
        micros_per_call(varied, VARIANTS),
        (made + varied) * 1e3,
        kept as f64 / VARIANTS as f64 / 1024.0,
        kept as f64 / 1048576.0,
    );
    std::hint::black_box(&held);
    Ok(())
}

/// The worst case: every palette is new, so each call takes a row and writes
/// it. The caller gives each palette up, so `kept` includes what stays of them.
fn all_different(colors: usize) -> Result<()> {
    let mut renderer = renderer()?;
    let atlas = renderer.create_atlas()?;
    let indexed = image(&mut renderer, atlas, 0, colors)?;
    let start = LIVE.load(Relaxed);
    let palettes: Vec<Palette> = (0..VARIANTS as u32)
        .map(|seed| distinct_palette(colors, seed))
        .collect();
    let mut held: Vec<PaletteVariant> = Vec::with_capacity(VARIANTS);
    let clock = Instant::now();
    for palette in palettes {
        held.push(renderer.palette_variant(indexed, palette, MaskPolicy::Opaque)?);
    }
    let varied = clock.elapsed().as_secs_f64();
    let kept = LIVE.load(Relaxed) - start;
    println!(
        "all different   {colors:3} colours: variant {:.1} us; kept {:.1} KB per variant",
        micros_per_call(varied, VARIANTS),
        kept as f64 / VARIANTS as f64 / 1024.0,
    );
    std::hint::black_box(&held);
    Ok(())
}

/// The same image and palette asked for again: the cache hit.
fn repeated(colors: usize) -> Result<()> {
    const CALLS: usize = 20_000;
    let mut renderer = renderer()?;
    let atlas = renderer.create_atlas()?;
    let indexed = image(&mut renderer, atlas, 0, colors)?;
    let first = palette(colors, 0);
    let equal = palette(colors, 0);
    renderer.palette_variant(indexed, first.clone(), MaskPolicy::Opaque)?;
    let mut time = |palette: &Palette| -> Result<f64> {
        let clock = Instant::now();
        for _ in 0..CALLS {
            std::hint::black_box(renderer.palette_variant(
                indexed,
                palette.clone(),
                MaskPolicy::Opaque,
            )?);
        }
        Ok(clock.elapsed().as_secs_f64())
    };
    let clone = time(&first)?;
    let equal = time(&equal)?;
    println!(
        "asked again     {colors:3} colours: clone {:.2} us, equal palette built apart {:.2} us",
        micros_per_call(clone, CALLS),
        micros_per_call(equal, CALLS),
    );
    Ok(())
}

/// `update_palette_variant` moving a variant between rows other variants
/// hold, then between rows only it uses, so each call writes one.
fn updates(colors: usize) -> Result<()> {
    const CALLS: usize = 5_000;
    let mut renderer = renderer()?;
    let atlas = renderer.create_atlas()?;
    let indexed = image(&mut renderer, atlas, 0, colors)?;
    let other = image(&mut renderer, atlas, 1, colors)?;
    let palettes = [palette(colors, 0), palette(colors, 1)];
    let held: Vec<PaletteVariant> = palettes
        .iter()
        .map(|palette| renderer.palette_variant(other, palette.clone(), MaskPolicy::Opaque))
        .collect::<Result<_>>()?;
    let variant = renderer.palette_variant(indexed, palettes[0].clone(), MaskPolicy::Opaque)?;
    let clock = Instant::now();
    for call in 0..CALLS {
        renderer.update_palette_variant(variant, palettes[(call + 1) % 2].clone())?;
    }
    let shared = clock.elapsed().as_secs_f64();
    for held in held {
        renderer.destroy_palette_variant(held)?;
    }
    let clock = Instant::now();
    for call in 0..CALLS {
        renderer.update_palette_variant(variant, palettes[(call + 1) % 2].clone())?;
    }
    let alone = clock.elapsed().as_secs_f64();
    println!(
        "update          {colors:3} colours: row in use {:.1} us, row written {:.1} us",
        micros_per_call(shared, CALLS),
        micros_per_call(alone, CALLS),
    );
    Ok(())
}

/// One frame of extraction with many palette-variant sprites. No GPU runs, so
/// this covers the engine's CPU side of drawing only.
fn drawing(colors: usize) -> Result<()> {
    const SPRITES: usize = 1000;
    const FRAMES: usize = 200;
    let mut renderer = renderer()?;
    let atlas = renderer.create_atlas()?;
    let layer = renderer.create_layer(LayerConfig { priority: 0 })?;
    let palettes = [palette(colors, 0), palette(colors, 1)];
    for index in 0..SPRITES {
        let indexed = image(&mut renderer, atlas, index, colors)?;
        let variant =
            renderer.palette_variant(indexed, palettes[index % 2].clone(), MaskPolicy::Opaque)?;
        renderer.create_sprite(
            SpriteSource::PaletteVariant(variant),
            SpriteInit::new(layer)
                .z(index as i32)
                .position(vec2((index % 32) as f32, (index % 18) as f32)),
        )?;
    }
    let viewport = renderer.viewport();
    let context =
        RendererOutputContext::from_projection_fit(viewport.fit_to_physical_output(viewport.size));
    let mut scratch = RenderPrimitiveScratch::new();
    let clock = Instant::now();
    for _ in 0..FRAMES {
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
        std::hint::black_box(&scratch);
    }
    println!(
        "drawing         {colors:3} colours: {:.0} us per frame of {SPRITES} sprites",
        micros_per_call(clock.elapsed().as_secs_f64(), FRAMES),
    );
    Ok(())
}

fn main() -> Result<()> {
    // The second 256-colour pass is the one to read: the first runs a little
    // slower on every host.
    for colors in [256, 16, 256] {
        shared_built_per_call(colors)?;
    }
    for colors in [256, 16] {
        shared_cloned(colors)?;
        all_different(colors)?;
        repeated(colors)?;
        updates(colors)?;
    }
    drawing(256)?;
    Ok(())
}
