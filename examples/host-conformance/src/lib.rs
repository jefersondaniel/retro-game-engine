//! Provides deterministic rendering, input, reset, and audio signals for host validation.
//!
//! Fixed geometry and an in-memory tone let frontend harnesses compare frames
//! without file assets or wall-clock animation. Only portable game APIs belong
//! here; context manipulation and framebuffer capture belong in host harnesses.

use engine::prelude::*;

const MOVE_RIGHT: &str = "move_right";
const CHANGE_COLOR: &str = "change_color";
const TOGGLE_CLEAR: &str = "toggle_clear";
const TOGGLE_PRESENT_COLOR: &str = "toggle_present_color";
/// The present color the fixture toggles to: every shown channel halved.
const HALF_BRIGHTNESS: f32 = 0.5;
/// Red at a quarter of full opacity (64 of 255), as straight and as
/// premultiplied texels: the same color, so they must draw alike.
const QUARTER_RED: [u8; 4] = [255, 0, 0, 64];
const QUARTER_RED_PREMULTIPLIED: [u8; 4] = [64, 0, 0, 64];
/// Tint alphas below, at and above 1, the last past what saturates.
const TINT_ALPHAS: [f32; 4] = [0.5, 1.0, 2.0, 8.0];
/// Where the alpha samples start: straight above, premultiplied below.
const ALPHA_SAMPLES_LEFT: f32 = 150.0;
const ALPHA_SAMPLES_STEP: f32 = 12.0;
const STRAIGHT_ROW: f32 = 146.0;
const PREMULTIPLIED_ROW: f32 = 158.0;
/// Where the repeating meshes lie, and how many times each repeats.
const REPEAT_ROW: f32 = 170.0;
const REPEAT_HEIGHT: f32 = 8.0;
const REPEATS: f32 = 2.0;
/// Where the strip as wide as the largest texture lies, and how many of its
/// texels it shows either side of its repeat's edge.
const SEAM_LEFT: f32 = 150.0;
const SEAM_ROW: f32 = 100.0;
const SEAM_WIDTH: f32 = 32.0;
const SEAM_HEIGHT: f32 = 8.0;
const SEAM_TEXELS: f32 = 2.0;
/// How far above one another its copies lie: straight and premultiplied, plain
/// and with blend weights.
const SEAM_STEP: f32 = 10.0;
/// Where the untinted samples start, over a backdrop their blends read.
const UNTINTED_LEFT: f32 = 150.0;
const UNTINTED_ROW: f32 = 8.0;
const UNTINTED_SIZE: f32 = 8.0;
const UNTINTED_COLUMNS: f32 = 8.0;
/// A backdrop the blends can both darken and brighten.
const UNTINTED_BACKDROP: [u8; 4] = [64, 64, 64, 255];
/// The bars along the frame's top and right edges: how thick, and how much of
/// the edge each covers, up to the corner they share.
const EDGE_BAR_THICKNESS: f32 = 4.0;
const TOP_BAR_LENGTH: f32 = 80.0;
const RIGHT_BAR_LENGTH: f32 = 90.0;
const FRAME_WIDTH: f32 = 320.0;
const ACTIONS: &[ActionBinding] = &[
    ActionBinding::player("graphics_reset", PlayerId::P1, PlayerButton::Start),
    ActionBinding::player("resize", PlayerId::P1, PlayerButton::Select),
    ActionBinding::player(MOVE_RIGHT, PlayerId::P1, PlayerButton::Right),
    ActionBinding::player(CHANGE_COLOR, PlayerId::P1, PlayerButton::A),
    ActionBinding::player(TOGGLE_CLEAR, PlayerId::P1, PlayerButton::Y),
    ActionBinding::player(TOGGLE_PRESENT_COLOR, PlayerId::P1, PlayerButton::X),
];
const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
];

pub struct HostConformance {
    layer: LayerId,
    sprite: ItemId,
    reset_indicator: ItemId,
    x: f32,
    green: bool,
    resets: u32,
    seam_sample: bool,
}

impl Game for HostConformance {
    fn config() -> GameConfig {
        GameConfig {
            title: "Host Conformance",
            internal_resolution: uvec2(320, 180),
            audio: AudioConfig {
                sample_rate: 48_000,
                channels: 2,
            },
            input: InputConfig::default()
                .with_keyboard(KEYS)
                .with_actions(ACTIONS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.0, 0.0, 0.0));
        // Both dimensions are non-powers of two. Nearest/clamped sampling must
        // work on strict GLES2 without optional NPOT texture features.
        let image = ctx
            .renderer
            .create_image(ImageData::rgba8(3, 5, vec![255; 3 * 5 * 4])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer)
                .position(vec2(16.0, 40.0))
                .scale_uniform(8.0)
                .color_mod(Color::rgb(1.0, 0.0, 0.0)),
        )?;
        let geometry = MeshGeometry::indexed_triangles(
            vec![
                vertex(vec2(100.0, 40.0), vec2(0.0, 0.0)),
                vertex(vec2(132.0, 40.0), vec2(1.0, 0.0)),
                vertex(vec2(100.0, 72.0), vec2(0.0, 1.0)),
                vertex(vec2(132.0, 72.0), vec2(1.0, 1.0)),
            ],
            vec![0, 1, 2, 2, 1, 3],
        )?;
        ctx.renderer
            .create_mesh(MeshInit::new(layer, MeshSource::Image(image), geometry))?;
        create_alpha_samples(ctx.renderer, layer)?;
        create_repeat_samples(ctx.renderer, layer)?;
        create_untinted_samples(ctx.renderer, layer)?;
        create_edge_bars(ctx.renderer, layer, image)?;
        let reset_indicator = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer)
                .position(vec2(16.0, 120.0))
                .scale_uniform(4.0)
                .color_mod(Color::rgb(0.0, 0.0, 1.0)),
        )?;
        // A 480 Hz square wave: 100 mono samples per period at 48 kHz.
        let samples = (0..100)
            .map(|index| if index < 50 { 2_000 } else { -2_000 })
            .collect();
        let pcm = DecodedPcm::new(48_000, 1, samples)?;
        let tone = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;
        ctx.audio.play(tone, PlayParams::default().looped())?;
        Ok(Self {
            layer,
            sprite,
            reset_indicator,
            x: 16.0,
            green: false,
            resets: 0,
            seam_sample: false,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // The host's largest texture is known once it draws.
        if !self.seam_sample {
            create_seam_sample(ctx.renderer, self.layer)?;
            self.seam_sample = true;
        }
        if ctx.input.action("graphics_reset").pressed() {
            ctx.host_effects
                .push(engine::HostEffect::RequestGraphicsReset);
        }
        if ctx.input.action("resize").pressed() {
            ctx.renderer.set_logical_viewport(ViewportConfig {
                size: uvec2(400, 200),
                projection: Projection::Letterbox,
            })?;
        }
        if ctx.input.action(MOVE_RIGHT).is_down() {
            self.x = (self.x + 1.0).min(280.0);
            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new().position(vec2(self.x, 40.0)),
            )?;
        }
        if ctx.input.action(TOGGLE_CLEAR).pressed() {
            let mode = match ctx.renderer.clear_mode() {
                ClearMode::Always => ClearMode::Never,
                ClearMode::Never => ClearMode::Always,
            };
            ctx.renderer.set_clear_mode(mode);
        }
        if ctx.input.action(TOGGLE_PRESENT_COLOR).pressed() {
            let color = if ctx.renderer.present_color().is_identity() {
                PresentColor::tint(Color::rgb(
                    HALF_BRIGHTNESS,
                    HALF_BRIGHTNESS,
                    HALF_BRIGHTNESS,
                ))
            } else {
                PresentColor::identity()
            };
            ctx.renderer.set_present_color(color);
        }
        if ctx.input.action(CHANGE_COLOR).pressed() {
            self.green = !self.green;
            let color = if self.green {
                Color::rgb(0.0, 1.0, 0.0)
            } else {
                Color::rgb(1.0, 0.0, 0.0)
            };
            ctx.renderer
                .update_sprite(self.sprite, SpriteMutation::new().color_mod(color))?;
        }
        Ok(())
    }

    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.resets += 1;
        ctx.renderer.update_sprite(
            self.reset_indicator,
            SpriteMutation::new().position(vec2(16.0 + 16.0 * (self.resets % 16) as f32, 120.0)),
        )
    }
}

fn vertex(position: Vec2, uv: Vec2) -> MeshVertex {
    MeshVertex::new(position, uv, Color::rgb(0.0, 1.0, 0.0))
}

/// Bars that touch the frame's top and right edges. A frontend that smooths a
/// frame reads the pixels past those edges, which the core has to fill with
/// what is drawn at them; over the clear color alone, a core that doesn't would
/// pass (`libretro_frontend.py` compares them).
fn create_edge_bars(
    renderer: &mut engine::Renderer,
    layer: LayerId,
    white: Image,
) -> anyhow::Result<()> {
    let top = (
        vec2(FRAME_WIDTH - TOP_BAR_LENGTH, 0.0),
        vec2(TOP_BAR_LENGTH, EDGE_BAR_THICKNESS),
        Color::rgb(1.0, 1.0, 0.0),
    );
    let right = (
        vec2(FRAME_WIDTH - EDGE_BAR_THICKNESS, 0.0),
        vec2(EDGE_BAR_THICKNESS, RIGHT_BAR_LENGTH),
        Color::rgb(0.0, 1.0, 1.0),
    );
    for (position, size, color) in [top, right] {
        renderer.create_sprite(
            SpriteSource::Image(white),
            SpriteInit::new(layer)
                .position(position)
                .scale(size / vec2(3.0, 5.0))
                .color_mod(color),
        )?;
    }
    Ok(())
}

/// Pairs of straight and premultiplied quarter-red squares that must draw
/// alike: under each tint alpha, then a tint alpha of 2 with a color effect,
/// then a layer alpha of 2 (`libretro_frontend.py` reads them back).
fn create_alpha_samples(renderer: &mut engine::Renderer, layer: LayerId) -> anyhow::Result<()> {
    let straight = renderer.create_image(ImageData::rgba8(2, 2, QUARTER_RED.repeat(4))?)?;
    let premultiplied = renderer.create_image(ImageData::premultiplied_rgba8(
        2,
        2,
        QUARTER_RED_PREMULTIPLIED.repeat(4),
    )?)?;
    let doubled = renderer.create_layer(LayerConfig { priority: 1 })?;
    renderer.set_layer_color(doubled, LayerColor::tint(Color::rgba(1.0, 1.0, 1.0, 2.0)))?;
    let green_flash = ColorTransform::flash(Color::rgb(0.0, 0.25, 0.0));
    let mut samples = TINT_ALPHAS
        .map(|alpha| (layer, alpha, ColorTransform::identity()))
        .to_vec();
    samples.push((layer, 2.0, green_flash));
    samples.push((doubled, 1.0, ColorTransform::identity()));
    for (index, (layer, alpha, transform)) in samples.into_iter().enumerate() {
        let x = ALPHA_SAMPLES_LEFT + ALPHA_SAMPLES_STEP * index as f32;
        for (image, y) in [(straight, STRAIGHT_ROW), (premultiplied, PREMULTIPLIED_ROW)] {
            renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer)
                    .position(vec2(x, y))
                    .scale_uniform(4.0)
                    .color_mod(Color::rgba(1.0, 1.0, 1.0, alpha))
                    .color_transform(transform),
            )?;
        }
    }
    Ok(())
}

/// A blend with two weights that scale a color and its alpha by different
/// amounts, so that a program mixing them up draws something else.
fn weighted_blend() -> BlendMode {
    BlendMode::alpha_src_dst_u8(96, 192)
}

/// A gray rectangle under samples whose blends keep some of what is there:
/// over black, a wrong share of it would not show.
fn create_backdrop(
    renderer: &mut engine::Renderer,
    layer: LayerId,
    position: Vec2,
    size: Vec2,
) -> anyhow::Result<()> {
    let texel = renderer.create_image(ImageData::rgba8(1, 1, UNTINTED_BACKDROP.to_vec())?)?;
    renderer.create_sprite(
        SpriteSource::Image(texel),
        SpriteInit::new(layer).position(position).scale(size),
    )?;
    Ok(())
}

/// How a square of `create_untinted_samples` shows its texture.
enum Sample {
    Once(SpriteSource),
    Repeated(MeshSource),
}

/// White squares of each kind of texture, plain above and with blend weights
/// below: straight, premultiplied, through a palette of opaque and clear
/// colors, and through one with a translucent color; then each again on
/// meshes that repeat. Each kind has a shader program of its own.
fn create_untinted_samples(renderer: &mut engine::Renderer, layer: LayerId) -> anyhow::Result<()> {
    let square = |texel: [u8; 4]| ImageData::rgba8(2, 2, texel.repeat(4));
    let straight = renderer.create_image(square(QUARTER_RED)?)?;
    let premultiplied = renderer.create_image(ImageData::premultiplied_rgba8(
        2,
        2,
        QUARTER_RED_PREMULTIPLIED.repeat(4),
    )?)?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(2, 2, vec![0, 1, 1, 2])?)?;
    let [solid, translucent] = [1.0, 0.5].map(|alpha| {
        let palette = Palette::from_colors(vec![
            Color::WHITE,
            Color::rgb(0.8, 0.4, 0.2),
            Color::rgba(0.2, 0.6, 1.0, alpha),
        ])?;
        renderer.palette_variant(indexed, palette, MaskPolicy::Index0Transparent)
    });
    let (solid, translucent) = (solid?, translucent?);
    create_backdrop(
        renderer,
        layer,
        vec2(UNTINTED_LEFT, UNTINTED_ROW),
        vec2(UNTINTED_SIZE * UNTINTED_COLUMNS, UNTINTED_SIZE * 2.0),
    )?;
    let blends = [BlendMode::Alpha, weighted_blend()];
    for (row, blend) in blends.into_iter().enumerate() {
        let top = UNTINTED_ROW + UNTINTED_SIZE * row as f32;
        // Neighbors never share a texture and wrap, so each draws in a batch
        // of its own.
        let samples = [
            Sample::Once(SpriteSource::PaletteVariant(solid)),
            Sample::Once(SpriteSource::Image(straight)),
            Sample::Once(SpriteSource::PaletteVariant(translucent)),
            Sample::Repeated(MeshSource::PaletteVariant(solid)),
            Sample::Once(SpriteSource::Image(premultiplied)),
            Sample::Repeated(MeshSource::PaletteVariant(translucent)),
            Sample::Repeated(MeshSource::Image(straight)),
            Sample::Repeated(MeshSource::Image(premultiplied)),
        ];
        for (column, sample) in samples.into_iter().enumerate() {
            let left = UNTINTED_LEFT + UNTINTED_SIZE * column as f32;
            let source = match sample {
                Sample::Repeated(source) => source,
                Sample::Once(source) => {
                    let square = SpriteInit::new(layer)
                        .position(vec2(left, top))
                        .scale_uniform(UNTINTED_SIZE / 2.0);
                    renderer.create_sprite(source, square.blend(blend))?;
                    continue;
                }
            };
            let corner = |x: f32, y: f32| {
                MeshVertex::new(
                    vec2(left + x * UNTINTED_SIZE, top + y * UNTINTED_SIZE),
                    vec2(x * REPEATS, y * REPEATS),
                    Color::WHITE,
                )
            };
            let geometry = MeshGeometry::indexed_triangles(
                vec![
                    corner(0.0, 0.0),
                    corner(1.0, 0.0),
                    corner(0.0, 1.0),
                    corner(1.0, 1.0),
                ],
                vec![0, 1, 2, 2, 1, 3],
            )?;
            renderer.create_mesh(
                MeshInit::new(layer, source, geometry)
                    .wrap(MeshWrap::REPEAT)
                    .blend(blend),
            )?;
        }
    }
    Ok(())
}

/// Linearly filtered strips that repeat twice across a mesh: red and blue (a
/// power of two wide), red, green and blue (not), and the same packed in an
/// atlas page. Beside each repeat's edge the last texel blends with the first.
/// Then a square of red and blue over green and green that repeats across
/// and is clamped down: its top and bottom rows blend with nothing past
/// them.
fn create_repeat_samples(renderer: &mut engine::Renderer, layer: LayerId) -> anyhow::Result<()> {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let strip = |texels: &[[u8; 4]]| {
        ImageData::rgba8(texels.len() as u32, 1, texels.concat())
            .map(|image| image.with_filter(TextureFilter::Linear))
    };
    let atlas = renderer.create_atlas()?;
    renderer.create_image_in(atlas, ImageData::rgba8(4, 4, GREEN.repeat(16))?)?;
    let square = ImageData::rgba8(2, 2, [RED, BLUE, GREEN, GREEN].concat())?
        .with_filter(TextureFilter::Linear);
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
    let strips = [
        (
            150.0,
            32.0,
            renderer.create_image(strip(&[RED, BLUE])?)?,
            MeshWrap::REPEAT,
        ),
        (
            190.0,
            48.0,
            renderer.create_image(strip(&[RED, GREEN, BLUE])?)?,
            MeshWrap::REPEAT,
        ),
        (
            250.0,
            48.0,
            renderer.create_image_in(atlas, strip(&[RED, GREEN, BLUE])?)?,
            MeshWrap::REPEAT,
        ),
        (300.0, 16.0, renderer.create_image(square)?, across),
    ];
    for (left, width, image, wrap) in strips {
        let corner = |x: f32, y: f32| {
            MeshVertex::new(
                vec2(left + x * width, REPEAT_ROW + y * REPEAT_HEIGHT),
                vec2(x * REPEATS, y),
                Color::WHITE,
            )
        };
        let geometry = MeshGeometry::indexed_triangles(
            vec![
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(0.0, 1.0),
                corner(1.0, 1.0),
            ],
            vec![0, 1, 2, 2, 1, 3],
        )?;
        renderer
            .create_mesh(MeshInit::new(layer, MeshSource::Image(image), geometry).wrap(wrap))?;
    }
    Ok(())
}

/// A linearly filtered strip as wide as the host's largest texture, so a
/// repeat has no room for a border: its first texel red, its last blue and
/// the rest green. It repeats across and is clamped down, and shows the two
/// texels either side of the repeat's edge, where the last texel must blend
/// with the first. Above it the same premultiplied, then both with blend
/// weights: each has a shader program of its own.
fn create_seam_sample(renderer: &mut engine::Renderer, layer: LayerId) -> anyhow::Result<()> {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let width = renderer.max_texture_size();
    let texels = (0..width)
        .map(|index| match index {
            0 => RED,
            _ if index == width - 1 => BLUE,
            _ => GREEN,
        })
        .collect::<Vec<_>>();
    let straight = ImageData::rgba8(width, 1, texels.concat())?;
    let premultiplied = ImageData::premultiplied_rgba8(width, 1, texels.concat())?;
    let [straight, premultiplied] = [straight, premultiplied]
        .map(|strip| renderer.create_image(strip.with_filter(TextureFilter::Linear)));
    let (straight, premultiplied) = (straight?, premultiplied?);
    let reach = SEAM_TEXELS / width as f32;
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
    let weighted = weighted_blend();
    let samples = [
        (straight, BlendMode::Alpha),
        (premultiplied, BlendMode::Alpha),
        (straight, weighted),
        (premultiplied, weighted),
    ];
    create_backdrop(
        renderer,
        layer,
        vec2(
            SEAM_LEFT,
            SEAM_ROW + SEAM_HEIGHT - SEAM_STEP * samples.len() as f32,
        ),
        vec2(SEAM_WIDTH, SEAM_STEP * samples.len() as f32),
    )?;
    for (row, (image, blend)) in samples.into_iter().enumerate() {
        let top = SEAM_ROW - SEAM_STEP * row as f32;
        let corner = |x: f32, y: f32| {
            MeshVertex::new(
                vec2(SEAM_LEFT + x * SEAM_WIDTH, top + y * SEAM_HEIGHT),
                vec2(1.0 - reach + x * 2.0 * reach, y),
                Color::WHITE,
            )
        };
        let geometry = MeshGeometry::indexed_triangles(
            vec![
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(0.0, 1.0),
                corner(1.0, 1.0),
            ],
            vec![0, 1, 2, 2, 1, 3],
        )?;
        renderer.create_mesh(
            MeshInit::new(layer, MeshSource::Image(image), geometry)
                .wrap(across)
                .blend(blend),
        )?;
    }
    Ok(())
}

engine::run!(HostConformance);
