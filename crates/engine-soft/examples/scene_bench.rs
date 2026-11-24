//! Times the CPU renderer on scenes built in memory, with no host: run it on
//! the machine you want numbers for.
//!
//!     cargo run --release -p engine-soft --example scene_bench [frames] [band rows] [threads] [keep]
//!
//! `keep` 1 tells the renderer the frame is the one it drew last time, so it
//! skips the bands that did not change; 0, the default, draws every band.
//!
//! Each line is one scene drawn `frames` times into a 640x360 frame: the mean
//! and the worst milliseconds a frame, then where the renderer says the time
//! went (milliseconds a frame, from a second run that measures its phases),
//! and how many pixels the quads blended.
//! The scenes isolate one path each, then "platform" imitates the load of
//! `examples/platform-scene`: a clear, 14 tiles, a character, a rotating
//! scaled gem and a line of 39 glyphs.

use std::time::Instant;

use engine_core::host::RuntimeBuilder;
use engine_core::{
    uvec2, vec2, BlendMode, Color, ColorTransform, ImageData, ItemId, LayerColor, LayerConfig,
    LayerId, Renderer, RendererConfig, SpriteInit, SpriteMutation, SpriteRegionRect, SpriteSource,
    Transform2D, ViewportConfig,
};
use engine_soft::{FrameBuffer, LastFrame, SoftRenderer};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

/// An image whose texels are opaque inside a centred ellipse, with a soft
/// edge, and transparent outside: the coverage of a typical sprite.
fn sprite(width: u32, height: u32) -> ImageData {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let dx = (x as f32 + 0.5) / width as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / height as f32 * 2.0 - 1.0;
            let edge = ((1.0 - (dx * dx + dy * dy).sqrt()) * 12.0).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[
                (x * 255 / width) as u8,
                (y * 255 / height) as u8,
                160,
                (edge * 255.0) as u8,
            ]);
        }
    }
    ImageData::rgba8(width, height, pixels).unwrap()
}

struct Bench {
    renderer: Renderer,
    soft: SoftRenderer,
    pixels: Vec<u8>,
    layer: LayerId,
    frames: u32,
    /// Tell the renderer the frame holds what it drew last time.
    keep: bool,
}

impl Bench {
    fn new(frames: u32, band_rows: u32, threads: u32, keep: bool) -> Self {
        let mut soft = SoftRenderer::with_band_rows(band_rows);
        soft.set_threads(threads);
        let mut renderer = RuntimeBuilder::new()
            .unwrap()
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: uvec2(WIDTH, HEIGHT),
                    ..ViewportConfig::default()
                },
                clear_color: Color::rgb(0.10, 0.16, 0.24),
                backend_caps: soft.backend_caps(),
            })
            .unwrap();
        let layer = renderer.create_layer(LayerConfig::default()).unwrap();
        Self {
            renderer,
            soft,
            pixels: vec![0; (WIDTH * HEIGHT * 4) as usize + 64],
            layer,
            frames,
            keep,
        }
    }

    fn image(&mut self, width: u32, height: u32) -> SpriteSource {
        SpriteSource::Image(self.renderer.create_image(sprite(width, height)).unwrap())
    }

    fn add(&mut self, source: &SpriteSource, init: SpriteInit) -> ItemId {
        self.renderer.create_sprite(source.clone(), init).unwrap()
    }

    /// Draw the scene `frames` times, calling `animate` before each: once
    /// timing whole frames, once more asking the renderer where the time went.
    fn run(&mut self, name: &str, mut animate: impl FnMut(&mut Renderer, u32)) {
        let (mut total, mut worst, mut blended) = (0.0f64, 0.0f64, 0u64);
        let (mut kept, mut bands) = (0u64, 0u64);
        let mut phases = [0u64; 5];
        for pass in 0..2 {
            self.soft.measure_phases(pass == 1);
            for frame in 0..self.frames {
                animate(&mut self.renderer, frame);
                self.renderer.prepare().unwrap();
                // A display buffer starts on a page; start on a cache line.
                let skip = self.pixels.as_ptr().align_offset(64);
                let frame_pixels = &mut self.pixels[skip..];
                let mut target =
                    FrameBuffer::new(frame_pixels, WIDTH, HEIGHT, WIDTH as usize * 4).unwrap();
                if self.keep {
                    target = target.kept_as(1);
                }
                let start = Instant::now();
                let report = self
                    .soft
                    .render(&mut self.renderer, &mut target, LastFrame::Gone)
                    .unwrap();
                let elapsed = start.elapsed().as_secs_f64() * 1000.0;
                if pass == 0 {
                    total += elapsed;
                    worst = worst.max(elapsed);
                    blended = report.pixels;
                    kept += report.kept_bands as u64;
                    bands += report.bands as u64;
                } else {
                    let p = report.phases;
                    for (sum, part) in phases
                        .iter_mut()
                        .zip([p.extract, p.setup, p.erase, p.draw, p.write])
                    {
                        *sum += part as u64;
                    }
                }
            }
        }
        let skip = self.pixels.as_ptr().align_offset(64);
        let checksum: u32 = self.pixels[skip..]
            .iter()
            .step_by(97)
            .map(|&byte| byte as u32)
            .sum();
        let [extract, setup, erase, draw, write] =
            phases.map(|sum| sum as f64 / self.frames as f64 / 1000.0);
        println!(
            "{name:<30} {:>6.3} ms mean {worst:>6.3} worst | extract {extract:.2} setup {setup:.2} \
             erase {erase:.2} draw {draw:.2} write {write:.2} | {blended} px, {:.0}% of bands kept, \
             check {checksum}",
            total / self.frames as f64,
            kept as f64 * 100.0 / bands.max(1) as f64,
        );
    }
}

fn main() {
    let argument = |index: usize, default: u32| {
        std::env::args()
            .nth(index)
            .and_then(|arg| arg.parse().ok())
            .unwrap_or(default)
    };
    let (frames, band_rows, threads) = (argument(1, 300), argument(2, 4), argument(3, 1));
    let keep = argument(4, 0) != 0;
    println!(
        "{WIDTH}x{HEIGHT}, {frames} frames a scene, bands of {band_rows} rows, {threads} thread(s), {}",
        std::env::consts::ARCH
    );
    let new_bench = || Bench::new(frames, band_rows, threads, keep);

    new_bench().run("clear only", |_, _| {});

    let mut bench = new_bench();
    let full = bench.image(WIDTH, HEIGHT);
    bench.add(&full, SpriteInit::new(bench.layer));
    bench.run("full-screen sprite, unscaled", |_, _| {});

    let mut bench = new_bench();
    let half = bench.image(WIDTH / 2, HEIGHT / 2);
    bench.add(&half, SpriteInit::new(bench.layer).scale(vec2(2.0, 2.0)));
    bench.run("full-screen sprite, scaled x2", |_, _| {});

    let mut bench = new_bench();
    let full = bench.image(WIDTH, HEIGHT);
    bench.add(&full, SpriteInit::new(bench.layer));
    bench
        .renderer
        .set_layer_color(
            bench.layer,
            LayerColor::tint(Color::rgba(1.0, 0.8, 0.6, 0.9)),
        )
        .unwrap();
    bench.run("full-screen sprite, tinted", |_, _| {});

    // The colour stage and the other blends, a full screen of each.
    type Effect = fn(SpriteInit) -> SpriteInit;
    let effects: [(&str, Effect); 5] = [
        ("full-screen sprite, added", |init| {
            init.blend(BlendMode::Add)
        }),
        ("full-screen sprite, multiplied", |init| {
            init.blend(BlendMode::Multiply)
        }),
        ("full-screen sprite, weights", |init| {
            init.blend(BlendMode::alpha_src_dst(0.75, 0.5).unwrap())
        }),
        ("full-screen sprite, inverted", |init| {
            init.color_transform(ColorTransform::inverted())
        }),
        ("full-screen sprite, grey", |init| {
            init.color_transform(ColorTransform::grayscale(0.8))
        }),
    ];
    for (name, effect) in effects {
        let mut bench = new_bench();
        let full = bench.image(WIDTH, HEIGHT);
        bench.add(&full, effect(SpriteInit::new(bench.layer)));
        bench.run(name, |_, _| {});
    }

    let mut bench = new_bench();
    let small = bench.image(32, 32);
    for index in 0..200u32 {
        let position = vec2((index % 20 * 32) as f32, (index / 20 * 34) as f32);
        bench.add(&small, SpriteInit::new(bench.layer).position(position));
    }
    bench.run("200 sprites of 32x32, unscaled", |_, _| {});

    // Two layers of 16x16 tiles cut from one sheet, 41 by 24 of them each so
    // that a scroll never shows a gap: 1,968 quads, the whole screen twice.
    for scrolls in [false, true] {
        let mut bench = new_bench();
        let sheet_image = bench.renderer.create_image(sprite(256, 256)).unwrap();
        let sheet = bench.renderer.create_sprite_sheet(sheet_image).unwrap();
        let layers = [
            bench.layer,
            bench.renderer.create_layer(LayerConfig::default()).unwrap(),
        ];
        for (depth, layer) in layers.into_iter().enumerate() {
            for index in 0..41 * 24u32 {
                let (column, row) = (index % 41, index / 41);
                let cell = (index * 7 + depth as u32 * 3) % 256;
                let rect = SpriteRegionRect::new(cell % 16 * 16, cell / 16 * 16, 16, 16).unwrap();
                let region = bench.renderer.sprite_region(&sheet, rect).unwrap();
                let position = vec2(column as f32 * 16.0, row as f32 * 16.0);
                bench.add(
                    &SpriteSource::SpriteRegion(region),
                    SpriteInit::new(layer).position(position),
                );
            }
        }
        let name = if scrolls {
            "two tile layers, scrolling"
        } else {
            "two tile layers, still"
        };
        bench.run(name, |renderer, frame| {
            if scrolls {
                for (speed, layer) in layers.into_iter().enumerate() {
                    let across = -(((frame * (speed as u32 + 1)) % 16) as f32);
                    renderer
                        .set_layer_transform(layer, Transform2D::translation(vec2(across, 0.0)))
                        .unwrap();
                }
            }
        });
    }

    let mut bench = new_bench();
    let tile = bench.image(64, 64);
    let character = bench.image(128, 128);
    // Glyph-sized straight-alpha quads stand in for a line of text.
    let glyph = bench.image(14, 18);
    for index in 0..14 {
        let position = vec2(-120.0 + index as f32 * 64.0, 234.0);
        bench.add(&tile, SpriteInit::new(bench.layer).position(position));
    }
    let player = bench.add(
        &character,
        SpriteInit::new(bench.layer)
            .position(vec2(320.0, 234.0))
            .origin(vec2(64.0, 128.0)),
    );
    let gem = bench.add(
        &tile,
        SpriteInit::new(bench.layer)
            .position(vec2(455.0, 202.0))
            .origin(vec2(32.0, 32.0))
            .scale(vec2(1.5, 0.75)),
    );
    for index in 0..39 {
        let position = vec2(16.0 + index as f32 * 14.0, 335.0);
        bench.add(&glyph, SpriteInit::new(bench.layer).position(position));
    }
    bench.run("platform (55 quads)", |renderer, frame| {
        renderer
            .update_sprite(gem, SpriteMutation::new().rotation(frame as f32 * 0.025))
            .unwrap();
        renderer
            .update_sprite(player, SpriteMutation::new().flip_h(frame / 30 % 2 == 1))
            .unwrap();
    });
}
