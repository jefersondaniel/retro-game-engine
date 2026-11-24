//! Times the CPU renderer on scenes built in memory, with no host: run it on
//! the machine you want numbers for.
//!
//!     cargo run --release -p engine-soft --example scene_bench [frames]
//!
//! Each line is one scene drawn `frames` times into a 640x360 frame: the mean
//! and the worst milliseconds a frame, and how many pixels the quads blended.
//! The scenes isolate one path each, then "platform" imitates the load of
//! `examples/platform-scene`: a clear, 14 tiles, a character, a rotating
//! scaled gem and a line of 39 glyphs.

use std::time::Instant;

use engine_core::host::RuntimeBuilder;
use engine_core::{
    uvec2, vec2, Color, ImageData, ItemId, LayerColor, LayerConfig, LayerId, Renderer,
    RendererConfig, SpriteInit, SpriteMutation, SpriteSource, ViewportConfig,
};
use engine_soft::{FrameBuffer, SoftRenderer};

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
}

impl Bench {
    fn new(frames: u32) -> Self {
        let soft = SoftRenderer::new();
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
            pixels: vec![0; (WIDTH * HEIGHT * 4) as usize],
            layer,
            frames,
        }
    }

    fn image(&mut self, width: u32, height: u32) -> SpriteSource {
        SpriteSource::Image(self.renderer.create_image(sprite(width, height)).unwrap())
    }

    fn add(&mut self, source: &SpriteSource, init: SpriteInit) -> ItemId {
        self.renderer.create_sprite(source.clone(), init).unwrap()
    }

    /// Draw the scene `frames` times, calling `animate` before each.
    fn run(&mut self, name: &str, mut animate: impl FnMut(&mut Renderer, u32)) {
        let (mut total, mut worst, mut blended) = (0.0f64, 0.0f64, 0u64);
        for frame in 0..self.frames {
            animate(&mut self.renderer, frame);
            self.renderer.prepare().unwrap();
            let mut target =
                FrameBuffer::new(&mut self.pixels, WIDTH, HEIGHT, WIDTH as usize * 4).unwrap();
            let start = Instant::now();
            let report = self
                .soft
                .render(&mut self.renderer, &mut target, false)
                .unwrap();
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            total += elapsed;
            worst = worst.max(elapsed);
            blended = report.pixels;
        }
        let checksum: u32 = self
            .pixels
            .iter()
            .step_by(97)
            .map(|&byte| byte as u32)
            .sum();
        println!(
            "{name:<34} {:>7.3} ms mean {:>7.3} ms worst {:>8} px blended  (check {checksum})",
            total / self.frames as f64,
            worst,
            blended
        );
    }
}

fn main() {
    let frames: u32 = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(300);
    println!(
        "{WIDTH}x{HEIGHT}, {frames} frames a scene, {}",
        std::env::consts::ARCH
    );

    Bench::new(frames).run("clear only", |_, _| {});

    let mut bench = Bench::new(frames);
    let full = bench.image(WIDTH, HEIGHT);
    bench.add(&full, SpriteInit::new(bench.layer));
    bench.run("full-screen sprite, unscaled", |_, _| {});

    let mut bench = Bench::new(frames);
    let half = bench.image(WIDTH / 2, HEIGHT / 2);
    bench.add(&half, SpriteInit::new(bench.layer).scale(vec2(2.0, 2.0)));
    bench.run("full-screen sprite, scaled x2", |_, _| {});

    let mut bench = Bench::new(frames);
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

    let mut bench = Bench::new(frames);
    let small = bench.image(32, 32);
    for index in 0..200u32 {
        let position = vec2((index % 20 * 32) as f32, (index / 20 * 34) as f32);
        bench.add(&small, SpriteInit::new(bench.layer).position(position));
    }
    bench.run("200 sprites of 32x32, unscaled", |_, _| {});

    let mut bench = Bench::new(frames);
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
