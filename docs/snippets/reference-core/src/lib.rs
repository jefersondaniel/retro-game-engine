//! Checked reference examples: parameters identify resources supplied by a game.
//!
//! These functions teach the public facade without creating a host or device.
//! Resource examples are called from an initialized Game callback; pure helpers
//! may be used during loading. The documentation embeds complete anchored items.

use engine::prelude::*;

mod storage;
mod workers;
pub use storage::*;
pub use workers::*;

// ANCHOR: scrolling-frame-cost
pub fn show_frame_cost(
    ctx: &mut FrameContext<'_>,
    text: ItemId,
    elapsed: &mut f32,
) -> anyhow::Result<()> {
    *elapsed += ctx.dt.as_secs_f32();
    if *elapsed < 0.5 {
        return Ok(());
    }
    *elapsed %= 0.5;

    let stats = ctx.render_stats;
    let line = format!(
        "Draw {}   Kept {}   Built {}   Culled {}",
        stats.draw_calls, stats.layers_reused, stats.layers_rebuilt, stats.culled_items,
    );

    ctx.renderer
        .update_text(text, TextMutation::new().text(line))
}
// ANCHOR_END: scrolling-frame-cost

// ANCHOR: reference-lifecycle
pub struct ReferenceGame;
impl Game for ReferenceGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Reference",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.1, 0.15, 0.2));
        Ok(Self)
    }
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // ANCHOR: quit-on-back
        if ctx.input.system().back().pressed() {
            ctx.host_effects.push(engine::HostEffect::RequestQuit);
        }
        // ANCHOR_END: quit-on-back
        Ok(())
    }
}
// ANCHOR_END: reference-lifecycle

// ANCHOR: reference-sprite
pub struct FlagResources {
    pub image: Image,
    pub layer: LayerId,
    pub item: ItemId,
}
pub fn create_flag(ctx: &mut FrameContext<'_>) -> anyhow::Result<FlagResources> {
    let image = ctx.assets.load_image("game/flag.png");
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let item = ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(32.0, 48.0))
            .origin(vec2(8.0, 8.0)),
    )?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().flip_h(true).z(2))?;
    Ok(FlagResources { image, layer, item })
}
// ANCHOR_END: reference-sprite

// ANCHOR: reference-release
pub fn release_scene(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> anyhow::Result<()> {
    ctx.renderer.destroy_layer(layer)?;
    ctx.renderer.unload_image(image)?;
    // Other copies of these handles do not keep their resources alive.
    Ok(())
}
// ANCHOR_END: reference-release

// ANCHOR: reference-sprite-sheet
pub struct SheetFrame {
    pub sheet: SpriteSheet,
    pub region: SpriteRegion,
}
pub fn sheet_frame(ctx: &mut FrameContext<'_>, image: Image) -> anyhow::Result<SheetFrame> {
    let sheet = ctx.renderer.create_sprite_sheet(image)?;
    let region = ctx
        .renderer
        .sprite_region(&sheet, SpriteRegionRect::new(0, 0, 16, 16)?)?;
    match ctx.renderer.sprite_region_status(region)? {
        ResourceStatus::Failed => eprintln!("{:?}", ctx.renderer.sprite_region_error(region)?),
        _ => {} // Pending regions can already be assigned to retained sprites.
    }
    Ok(SheetFrame { sheet, region })
}
// ANCHOR_END: reference-sprite-sheet

// ANCHOR: reference-atlas
/// One level's pictures, packed together and freed together.
pub struct LevelPictures {
    pub atlas: Atlas,
    pub coin: Image,
    pub key: Image,
    pub enemy: IndexedImage,
}
pub fn load_level_pictures(
    ctx: &mut FrameContext<'_>,
    enemy: IndexedImageData,
) -> anyhow::Result<LevelPictures> {
    let atlas = ctx.renderer.create_atlas()?;
    // Files are packed when they finish loading; use the handles at once.
    let coin = ctx.assets.load_image_in(atlas, "items/coin.png");
    let key = ctx.assets.load_image_in(atlas, "items/key.png");
    // Indexed pictures get pages of their own inside the same atlas.
    let enemy = ctx.renderer.create_indexed_image_in(atlas, enemy)?;
    Ok(LevelPictures {
        atlas,
        coin,
        key,
        enemy,
    })
}
pub fn leave_level(ctx: &mut FrameContext<'_>, pictures: LevelPictures) -> anyhow::Result<()> {
    // Every image in the atlas, and every sprite showing one, goes at once.
    ctx.renderer.destroy_atlas(pictures.atlas)
}
// ANCHOR_END: reference-atlas

// ANCHOR: reference-palette
pub struct PaletteResources {
    pub source: IndexedImage,
    pub variant: PaletteVariant,
}
pub fn palette_image(ctx: &mut FrameContext<'_>) -> anyhow::Result<PaletteResources> {
    let source = ctx
        .renderer
        .create_indexed_image(IndexedImageData::new(2, 1, vec![0, 1])?)?;
    let palette = Palette::from_colors(vec![Color::BLACK, Color::WHITE])?;
    let variant = ctx
        .renderer
        .palette_variant(source, palette, MaskPolicy::Index0Transparent)?;
    Ok(PaletteResources { source, variant })
}
// ANCHOR_END: reference-palette

// ANCHOR: reference-image-data
pub fn solid_pixel(ctx: &mut FrameContext<'_>) -> anyhow::Result<Image> {
    let data = ImageData::rgba8(1, 1, vec![255, 128, 0, 255])?;
    assert_eq!(data.dimensions(), (1, 1));
    ctx.renderer.create_image(data)
}
// ANCHOR_END: reference-image-data

// ANCHOR: reference-texture-budget-config
/// A desktop game with large backgrounds: upload more per frame and keep
/// more on the GPU than the defaults.
pub fn large_content_config() -> GameConfig {
    GameConfig {
        texture_budget: TextureBudget {
            upload_bytes_per_frame: 16 * 1024 * 1024,
            resident_bytes: 256 * 1024 * 1024,
        },
        ..GameConfig::default()
    }
}
// ANCHOR_END: reference-texture-budget-config

// ANCHOR: reference-texture-budget-loading
/// One frame of a loading screen. Nothing moves behind it, so slow frames
/// go unnoticed: upload up to 64 MiB per frame until the next scene's
/// pictures are on the GPU, then go back to the game's usual budget.
/// Returns true when the scene can start.
pub fn loading_screen_frame(
    ctx: &mut FrameContext<'_>,
    next_scene: &[SpriteSource],
    usual: TextureBudget,
) -> bool {
    for source in next_scene {
        ctx.renderer.prewarm(source);
    }
    let ready = !ctx.renderer.has_pending_work();
    let budget = if ready {
        usual
    } else {
        TextureBudget {
            upload_bytes_per_frame: 64 * 1024 * 1024,
            ..usual
        }
    };
    ctx.renderer.set_texture_budget(budget);
    ready
}
// ANCHOR_END: reference-texture-budget-loading

// ANCHOR: reference-shrink-filter
/// Turn loaded pixels into an image a mesh can draw on this device.
/// Returns `None` while the file is still loading.
pub fn mesh_image(
    ctx: &mut FrameContext<'_>,
    pixels: Handle<ImageData>,
) -> anyhow::Result<Option<Image>> {
    let data = match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => return Ok(None),
        AssetReadiness::Failed(error) => anyhow::bail!("background failed to load: {error}"),
        AssetReadiness::Ready(data) => data,
    };
    let max_side = ctx.renderer.max_texture_size();
    let fitted = data.shrunk_to_fit(max_side, ShrinkFilter::Average)?;
    Ok(Some(ctx.renderer.create_image(fitted)?))
}
// ANCHOR_END: reference-shrink-filter

// ANCHOR: reference-alpha-mode
/// A smoothly scaled sprite from straight RGBA pixels: their colors are
/// multiplied by alpha once, here, so linear sampling never mixes in the
/// color a transparent pixel holds.
pub fn smooth_sprite_image(
    ctx: &mut FrameContext<'_>,
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> anyhow::Result<Image> {
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            // Rounded down; round as the pictures' source expects.
            *channel = (u16::from(*channel) * alpha / 255) as u8;
        }
    }
    let data =
        ImageData::premultiplied_rgba8(width, height, rgba)?.with_filter(TextureFilter::Linear);
    assert_eq!(data.alpha_mode(), AlphaMode::Premultiplied);
    ctx.renderer.create_image(data)
}
// ANCHOR_END: reference-alpha-mode

// ANCHOR: reference-assets
pub fn inspect_pixels(ctx: &mut FrameContext<'_>, pixels: Handle<ImageData>) -> anyhow::Result<()> {
    match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => {}
        AssetReadiness::Ready(data) => {
            println!("{:?}", data.dimensions());
        }
        AssetReadiness::Failed(error) => {
            eprintln!("{error}");
        }
    }
    Ok(())
}
pub fn request_pixels(ctx: &mut FrameContext<'_>) -> Handle<ImageData> {
    // Pure decoded data; load_image returns a different, renderer-installed handle.
    ctx.assets.load::<ImageData>("game/flag.png")
}
// ANCHOR_END: reference-assets

// ANCHOR: reference-binary
pub fn read_binary(ctx: &mut FrameContext<'_>, binary: BinaryAsset) -> anyhow::Result<Vec<u8>> {
    // The loaded bytes themselves, not a copy.
    let bytes = ctx.assets.take_binary(binary)?;
    ctx.assets.unload_binary(binary)?;
    Ok(bytes)
}
pub fn was_already_taken(error: &anyhow::Error) -> bool {
    error.is::<engine::BinaryAssetTaken>()
}
// ANCHOR_END: reference-binary

// ANCHOR: reference-binary-taken
/// Shows the difference between consumed bytes and an unloaded asset entry.
pub fn demonstrate_taken(
    ctx: &mut FrameContext<'_>,
    binary: BinaryAsset,
) -> anyhow::Result<Vec<u8>> {
    let bytes = ctx.assets.take_binary(binary)?;
    // The entry still exists, but its bytes have moved into `bytes`.
    match ctx.assets.take_binary(binary) {
        Err(error) if error.is::<engine::BinaryAssetTaken>() => {}
        Err(error) => return Err(error),
        Ok(_) => anyhow::bail!("the binary payload was unexpectedly available twice"),
    }
    ctx.assets.unload_binary(binary)?;
    // After unload, another take would instead report StaleHandle.
    Ok(bytes)
}
// ANCHOR_END: reference-binary-taken

// ANCHOR: reference-file-bytes
/// Keeps a level's archive for as long as the level runs, mapped where the
/// platform can map it. Call `poll` each frame until it returns the bytes.
pub struct LevelArchive {
    loading: BinaryAsset,
    bytes: Option<FileBytes>,
}

impl LevelArchive {
    pub fn load(ctx: &mut FrameContext<'_>, path: &str) -> Self {
        Self {
            loading: ctx.assets.load_binary_mapped(path),
            bytes: None,
        }
    }

    pub fn poll(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<Option<&[u8]>> {
        if self.bytes.is_none() {
            match ctx.assets.binary_status(self.loading)? {
                ResourceStatus::Failed => {
                    let error = ctx.assets.binary_error(self.loading)?;
                    anyhow::bail!("loading archive: {error:?}");
                }
                ResourceStatus::Ready => {}
                _ => return Ok(None),
            }
            let bytes = ctx.assets.take_binary_mapped(self.loading)?;
            if !bytes.is_mapped() {
                // A browser or a compressed APK asset: these bytes are in the
                // game's memory, where ranged reads would have kept them out.
                engine::log::info!("{} bytes of the archive are in memory", bytes.len());
            }
            ctx.assets.unload_binary(self.loading)?;
            self.bytes = Some(bytes);
        }
        Ok(self.bytes.as_deref())
    }
}
// ANCHOR_END: reference-file-bytes

// ANCHOR: reference-binary-mapped
/// A mapped load refuses `take_binary` rather than copy the file, and is
/// still there to take mapped.
pub fn take_a_mapped_load(
    ctx: &mut FrameContext<'_>,
    binary: BinaryAsset,
) -> anyhow::Result<FileBytes> {
    match ctx.assets.take_binary(binary) {
        Err(error) if error.is::<engine::BinaryAssetMapped>() => {}
        Err(error) => return Err(error),
        Ok(_) => anyhow::bail!("this asset was not loaded with load_binary_mapped"),
    }
    ctx.assets.take_binary_mapped(binary)
}
// ANCHOR_END: reference-binary-mapped

// ANCHOR: reference-binary-range
/// Reads parts of one big file, fetching only when the last read did not
/// reach the part it needs. Call `read` each frame until it returns the
/// bytes.
pub struct PartReader {
    path: String,
    loading: Option<BinaryAsset>,
    fetched: Option<BinaryRange>,
}

impl PartReader {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            loading: None,
            fetched: None,
        }
    }

    pub fn read(
        &mut self,
        ctx: &mut FrameContext<'_>,
        part: std::ops::Range<u64>,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        // A server that ignored `Range` left the whole file here.
        let held = self
            .fetched
            .as_ref()
            .and_then(|read| read.get(part.clone()));
        if let Some(bytes) = held {
            return Ok(Some(bytes.to_vec()));
        }
        let loading = *self
            .loading
            .get_or_insert_with(|| ctx.assets.load_binary_range(&self.path, part.clone()));
        match ctx.assets.binary_status(loading)? {
            ResourceStatus::Ready => {
                let read = ctx.assets.take_binary_range(loading)?;
                ctx.assets.unload_binary(loading)?;
                self.loading = None;
                // A short read tells the engine where the file ends.
                // `get` shortens the requested part to that length.
                let bytes = read.get(part).map(|bytes| bytes.to_vec());
                self.fetched = Some(read);
                Ok(bytes)
            }
            ResourceStatus::Failed => {
                let error = ctx.assets.binary_error(loading)?;
                anyhow::bail!("reading {}: {error:?}", self.path)
            }
            _ => Ok(None),
        }
    }
}
// ANCHOR_END: reference-binary-range

// ANCHOR: reference-asset-range-past-end
/// What became of a record that a file's table of contents points at.
pub enum Record {
    Loading,
    Ready(Vec<u8>),
    /// The table of contents points past the end of the file.
    Damaged,
}

pub fn read_record(ctx: &mut FrameContext<'_>, record: BinaryAsset) -> anyhow::Result<Record> {
    match ctx.assets.binary_status(record)? {
        ResourceStatus::Ready => Ok(Record::Ready(ctx.assets.take_binary(record)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(record)?
                .expect("failed loads keep their error");
            if error.is::<AssetRangePastEnd>() {
                Ok(Record::Damaged)
            } else {
                anyhow::bail!("{error:#}")
            }
        }
        _ => Ok(Record::Loading),
    }
}
// ANCHOR_END: reference-asset-range-past-end

// ANCHOR: reference-asset-source-unavailable
/// Where a large font's bytes come from.
pub enum FontBytes {
    Loading,
    /// Fetched from the program's files.
    Fetched(Vec<u8>),
    /// This host has no program files: use the copy compiled into the game.
    CompiledIn,
}

pub fn font_bytes(ctx: &mut FrameContext<'_>, font: BinaryAsset) -> anyhow::Result<FontBytes> {
    match ctx.assets.binary_status(font)? {
        ResourceStatus::Ready => Ok(FontBytes::Fetched(ctx.assets.take_binary(font)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(font)?
                .expect("failed loads keep their error");
            if error.is::<AssetSourceUnavailable>() {
                Ok(FontBytes::CompiledIn)
            } else {
                anyhow::bail!("{error:#}")
            }
        }
        _ => Ok(FontBytes::Loading),
    }
}
// ANCHOR_END: reference-asset-source-unavailable

// ANCHOR: reference-asset-not-found
/// Looks for a file in several folders, in order: the player's mods first,
/// then the game's own files. Start with `load_optional_binary` of the first
/// folder's file, then call it each frame with the handle of the current
/// attempt; a missing file moves on to the next folder, and any other
/// failure stops the search. Optional loads log no warning for a missing
/// file, so the search reports its own outcome, once.
pub fn find_in_folders(
    ctx: &mut FrameContext<'_>,
    folders: &[&str],
    name: &str,
    attempt: &mut (usize, BinaryAsset),
) -> anyhow::Result<Option<Vec<u8>>> {
    let (folder, file) = *attempt;
    match ctx.assets.binary_status(file)? {
        ResourceStatus::Ready => Ok(Some(ctx.assets.take_binary(file)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(file)?
                .expect("failed loads keep their error");
            if !error.is::<AssetNotFound>() {
                anyhow::bail!("{error:#}");
            }
            let Some(next) = folders.get(folder + 1) else {
                anyhow::bail!("{name} is in none of {folders:?}");
            };
            *attempt = (
                folder + 1,
                ctx.assets.load_optional_binary(&format!("{next}/{name}")),
            );
            Ok(None)
        }
        _ => Ok(None),
    }
}
// ANCHOR_END: reference-asset-not-found

// ANCHOR: reference-loader
pub struct Caption(pub String);
impl Asset for Caption {}
pub struct CaptionLoader;
impl Loader for CaptionLoader {
    type Output = Caption;
    fn extensions(&self) -> &'static [&'static str] {
        &["caption"]
    }
    fn load(&self, mut stream: StreamPayload, _deps: &LoadDeps) -> anyhow::Result<Caption> {
        use std::io::Read;
        let mut text = String::new();
        stream.read_to_string(&mut text)?;
        Ok(Caption(text))
    }
}
pub fn game_loaders() -> Vec<BoxedLoader> {
    // Return this from Game::loaders, before Game::new submits loads.
    vec![BoxedLoader::new(CaptionLoader)]
}
// ANCHOR_END: reference-loader

// ANCHOR: reference-dependency
pub fn child_image(deps: &LoadDeps) -> anyhow::Result<Image> {
    // Relative to the parent metadata file; this reserves, rather than waits.
    deps.load_image(AssetPath::relative("sheet.png"))
}
// ANCHOR_END: reference-dependency

// ANCHOR: reference-mesh
pub fn triangle(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> anyhow::Result<ItemId> {
    let geometry = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(vec2(0.0, 0.0), vec2(0.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(32.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(0.0, 32.0), vec2(0.0, 1.0), Color::WHITE),
        ],
        vec![0, 1, 2],
    )?;
    let item = ctx.renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), geometry).wrap(TextureWrap::ClampToEdge),
    )?;
    ctx.renderer
        .update_mesh(item, MeshMutation::new().position(vec2(16.0, 16.0)))?;
    Ok(item)
}
// ANCHOR_END: reference-mesh

// ANCHOR: reference-mesh-vertices
/// Wave a water strip built with a top and a bottom vertex per column.
/// `time` counts seconds since the scene started.
pub fn wave_water(ctx: &mut FrameContext<'_>, water: ItemId, time: f32) -> anyhow::Result<()> {
    ctx.renderer.update_mesh_vertices(water, |vertices| {
        for pair in vertices.chunks_exact_mut(2) {
            let x = pair[0].position.x;
            pair[0].position.y = (x * 0.05 + time * 3.0).sin() * 2.0;
        }
    })
}
// ANCHOR_END: reference-mesh-vertices

// ANCHOR: reference-visibility
/// Show the first `in_use` bullets of a pool created once, and hide the
/// rest; hidden bullets keep their place and cost nothing to draw.
pub fn show_bullets(
    ctx: &mut FrameContext<'_>,
    bullets: &[ItemId],
    in_use: usize,
) -> anyhow::Result<()> {
    for (index, bullet) in bullets.iter().enumerate() {
        ctx.renderer
            .update_sprite(*bullet, SpriteMutation::new().visible(index < in_use))?;
    }
    Ok(())
}

/// Hide the whole pause menu layer while playing.
pub fn show_pause_menu(
    ctx: &mut FrameContext<'_>,
    menu: LayerId,
    paused: bool,
) -> anyhow::Result<()> {
    ctx.renderer.set_layer_visible(menu, paused)
}
// ANCHOR_END: reference-visibility

// ANCHOR: reference-draw-state
pub fn highlight(ctx: &mut FrameContext<'_>, item: ItemId) -> anyhow::Result<()> {
    ctx.renderer.update_sprite(
        item,
        SpriteMutation::new()
            .color_mod(Color::rgba(1.0, 0.7, 0.7, 1.0))
            .color_transform(ColorTransform::grayscale(0.5))
            .blend(BlendMode::Alpha)
            .clip(ItemClip::screen(ClipRect::xywh(0.0, 0.0, 160.0, 90.0)?)),
    )
}
pub fn camera(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<()> {
    ctx.renderer
        .set_layer_transform(layer, Transform2D::translation(vec2(-32.0, 0.0)))?;
    ctx.renderer
        .set_layer_clip(layer, LayerClip::screen_xywh(0.0, 0.0, 320.0, 180.0)?)
}
// ANCHOR_END: reference-draw-state

// ANCHOR: reference-layer-color
/// A screen fade: every layer moves toward one color with one small update per
/// layer. `amount` runs from zero, unchanged, to one, solid `color`.
pub fn fade_screen(
    ctx: &mut FrameContext<'_>,
    layers: &[LayerId],
    color: Color,
    amount: f32,
) -> anyhow::Result<()> {
    for layer in layers {
        ctx.renderer
            .set_layer_color(*layer, LayerColor::fade_to(color, amount))?;
    }
    Ok(())
}

/// Dim the world behind a menu, a blue tint brightened by a little red.
pub fn dim_world(ctx: &mut FrameContext<'_>, world: LayerId) -> anyhow::Result<()> {
    let dim = LayerColor::tint(Color::rgb(0.4, 0.4, 0.6)).add(Color::rgb(0.05, 0.0, 0.0));
    ctx.renderer.set_layer_color(world, dim)
}
// ANCHOR_END: reference-layer-color

// ANCHOR: reference-palette-effect
/// A palette-style flash, `(color + add) * mul` over a half-gray sprite, and a
/// translucent shadow that darkens only the shadow's visible pixels.
pub fn hit_flash(ctx: &mut FrameContext<'_>, item: ItemId, shadow: ItemId) -> anyhow::Result<()> {
    let (add, mul) = (Color::rgb(0.25, 0.0, 0.0), 1.5);
    let gray = GrayscaleWeights::new(0.3125, 0.4375, 0.25)?;
    ctx.renderer.update_sprite(
        item,
        SpriteMutation::new()
            .color_mod(Color::rgb(mul, mul, mul))
            .color_transform(
                ColorTransform::identity()
                    .add(Color::rgb(add.r * mul, add.g * mul, add.b * mul))
                    .desaturate(0.5)
                    .with_grayscale_weights(gray),
            ),
    )?;
    ctx.renderer.update_sprite(
        shadow,
        SpriteMutation::new().blend(BlendMode::alpha_src_dst_u8(0, 160)),
    )
}
// ANCHOR_END: reference-palette-effect

// ANCHOR: reference-blend-weight
/// A translucent draw whose weights count out of 256, as some content formats
/// write them: `208` and `48` stay exactly 0.8125 and 0.1875.
pub fn weighted_out_of_256(
    ctx: &mut FrameContext<'_>,
    item: ItemId,
    src: u16,
    dst: u16,
) -> anyhow::Result<()> {
    let weight = |value: u16| (f32::from(value) / 256.0).min(1.0);
    let blend = BlendMode::alpha_src_dst(weight(src), weight(dst))?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().blend(blend))
}
// ANCHOR_END: reference-blend-weight

// ANCHOR: reference-viewport
pub fn resize_logical(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.renderer
        .set_logical_viewport(ViewportConfig::integer_scale(uvec2(320, 180)))?;
    // Input was sampled before this callback; the next frame uses the new fit.
    Ok(())
}
// ANCHOR_END: reference-viewport

// ANCHOR: reference-font-metrics
/// Baseline of an unscaled 16-pixel label whose top is at `top`.
pub fn label_baseline(ctx: &FrameContext<'_>, font: Font, top: f32) -> anyhow::Result<Option<f32>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    Ok(ctx
        .renderer
        .font_metrics(font, 16)?
        .map(|metrics| top + metrics.ascent))
}
// ANCHOR_END: reference-font-metrics

// ANCHOR: reference-font-smoothing
/// Create a TrueType font with hard edges from the file's bytes.
pub fn hard_edged_font(ctx: &mut FrameContext<'_>, bytes: &[u8]) -> anyhow::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?.smoothing(FontSmoothing::None);
    ctx.renderer.create_ttf_font(data)
}
// ANCHOR_END: reference-font-smoothing

// ANCHOR: reference-text
pub struct LabelResources {
    pub font: Font,
    pub item: ItemId,
}
pub fn label(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<LabelResources> {
    let font = ctx.assets.load_ttf("game/hud.ttf");
    let options = TextOptions::default()
        .align(TextAlign::Left)
        .snap(TextSnap::Always)
        .filter(TextureFilter::Nearest);
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("Score: 0")
            .font_size_px(16)
            .position(vec2(8.0, 8.0))
            .options(options),
    )?;
    ctx.renderer
        .update_text(item, TextMutation::new().text("Score: 1"))?;
    Ok(LabelResources { font, item })
}
// ANCHOR_END: reference-text

// ANCHOR: reference-ttf-data
pub fn install_ttf(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> anyhow::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?;
    ctx.renderer.create_ttf_font(data)
}

/// The second face of a TrueType collection (`.ttc`).
pub fn install_second_face(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> anyhow::Result<Font> {
    let data = TtfFontData::from_collection(bytes, 1)?;
    ctx.renderer.create_ttf_font(data)
}
// ANCHOR_END: reference-ttf-data

// ANCHOR: reference-text-measure
/// Centers a title stretched to twice its width, once its font has loaded.
pub fn centered_title(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
) -> anyhow::Result<Option<ItemId>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    let Some(size) = ctx.renderer.measure_text(font, 16, "ROUND 1")? else {
        return Ok(None); // the font is still loading
    };
    let scale = vec2(2.0, 1.0);
    let x = (ctx.renderer.viewport().size.x as f32 - size.x * scale.x) / 2.0;
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("ROUND 1")
            .font_size_px(16)
            .position(vec2(x, 24.0))
            .scale(scale),
    )?;
    debug_assert_eq!(ctx.renderer.text_size(item)?, Some(size * scale));
    Ok(Some(item))
}
// ANCHOR_END: reference-text-measure

// ANCHOR: reference-render-resolution
/// A display option: chunky pixels at the game's resolution, or smooth
/// rotation and scaling at the screen's.
pub fn set_pixel_perfect(ctx: &mut FrameContext<'_>, pixel_perfect: bool) {
    ctx.renderer.set_render_resolution(if pixel_perfect {
        RenderResolution::Logical
    } else {
        RenderResolution::Output
    });
}
// ANCHOR_END: reference-render-resolution

// ANCHOR: reference-asset-source
/// Normalized, case-sensitive paths and their file contents.
/// A directory exists when it contains at least one file.
pub struct MemoryPack {
    pub files: std::collections::HashMap<String, Vec<u8>>,
}

impl AssetSource for MemoryPack {
    fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| AssetNotFound::new(path).into())
    }

    fn probe(&self, path: &str) -> anyhow::Result<Option<AssetEntry>> {
        let name = path.rsplit('/').next().unwrap_or(path);
        if let Some(bytes) = self.files.get(path) {
            return Ok(Some(AssetEntry::file(name, bytes.len() as u64)));
        }
        let prefix = format!("{path}/");
        let exists = path.is_empty() || self.files.keys().any(|key| key.starts_with(&prefix));
        Ok(exists.then(|| AssetEntry::directory(name)))
    }

    fn list(&self, directory: &str) -> anyhow::Result<Vec<AssetEntry>> {
        if !self
            .probe(directory)?
            .is_some_and(|entry| entry.is_directory())
        {
            return Err(AssetNotFound::new(directory).into());
        }
        let prefix = if directory.is_empty() {
            String::new()
        } else {
            format!("{directory}/")
        };
        let mut entries = Vec::new();
        let mut folders = std::collections::HashSet::new();
        for (path, bytes) in &self.files {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                Some((folder, _)) if folders.insert(folder) => {
                    entries.push(AssetEntry::directory(folder));
                }
                Some(_) => {}
                None => entries.push(AssetEntry::file(rest, bytes.len() as u64)),
            }
        }
        Ok(entries)
    }
}

/// Mount the pack, then load from it like any other path.
pub fn load_from_pack(ctx: &mut FrameContext<'_>, pack: MemoryPack) -> anyhow::Result<Image> {
    ctx.assets.mount("pack", pack)?;
    Ok(ctx.assets.load_image("pack://title.png"))
}
// ANCHOR_END: reference-asset-source

#[test]
fn memory_pack_lists_children_and_reports_missing_paths() -> anyhow::Result<()> {
    let pack = MemoryPack {
        files: [
            ("title.png".to_owned(), vec![1]),
            ("ui/title.png".to_owned(), vec![2, 3]),
            ("ui/icons/start.png".to_owned(), vec![4]),
            ("ui/icons/back.png".to_owned(), vec![5]),
        ]
        .into_iter()
        .collect(),
    };
    let root = pack.list("")?;
    assert_eq!(root.len(), 2);
    assert!(root.iter().any(|e| e.name == "ui" && e.is_directory()));
    let ui = pack.list("ui")?;
    assert_eq!(ui.len(), 2);
    assert!(ui.iter().any(|e| e.name == "icons" && e.is_directory()));
    assert!(ui.iter().any(|e| e.name == "title.png" && e.size == 2));
    assert_eq!(pack.read("ui/title.png")?, vec![2, 3]);
    assert!(pack.probe("absent")?.is_none());
    assert!(pack.read("absent").unwrap_err().is::<AssetNotFound>());
    assert!(pack.list("absent").unwrap_err().is::<AssetNotFound>());
    Ok(())
}

// ANCHOR: reference-asset-queries
/// Builds a level menu from the packs players put in `user://levels/`:
/// one folder per pack, each with a `level.pak` whose first 64 bytes hold
/// its title and author. Requests those bytes. Some sources read the whole pack.
pub struct LevelMenuScan {
    listing: Option<Handle<AssetListing>>,
    headers: Vec<BinaryAsset>,
}

impl LevelMenuScan {
    pub fn start(ctx: &mut FrameContext<'_>) -> Self {
        Self {
            listing: Some(ctx.assets.list("user://levels")),
            headers: Vec::new(),
        }
    }

    pub fn poll(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some(listing) = self.listing else {
            return Ok(());
        };
        let packs: Vec<String> = match ctx.assets.readiness(listing)? {
            AssetReadiness::Loading => return Ok(()),
            AssetReadiness::Ready(entries) => {
                entries.directories().map(|dir| dir.name.clone()).collect()
            }
            AssetReadiness::Failed(error) if error.is::<AssetNotFound>() => Vec::new(),
            AssetReadiness::Failed(error) => anyhow::bail!("listing levels: {error:#}"),
        };
        for pack in packs {
            let level = format!("user://levels/{pack}/level.pak");
            self.headers
                .push(ctx.assets.load_binary_range(&level, 0..64));
        }
        // Listings are fresh queries: unload each one once it is read.
        ctx.assets.unload(listing)?;
        self.listing = None;
        Ok(())
    }
}
// ANCHOR_END: reference-asset-queries

// ANCHOR: reference-bitmap-font
pub fn tiny_bitmap_font() -> anyhow::Result<BitmapFontData> {
    let page_id = BitmapFontPageId::new(0);
    let page = BitmapFontPageData::indexed(
        page_id,
        uvec2(1, 1),
        vec![1],
        Palette::from_colors(vec![Color::BLACK, Color::WHITE])?,
        BitmapFontColorMode::PreservePalette {
            mask: MaskPolicy::Index0Transparent,
            modulation: PaletteTextModulation::MultiplyTextColor,
        },
    )?;
    let glyph = BitmapGlyph::new('!')
        .page(page_id)
        .source_rect(BitmapGlyphRect::xywh(0, 0, 1, 1)?)
        .advance_px(2.0);
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(1).line_gap_px(1.0))
        .page(page)
        .glyph(glyph)
        .duplicate_glyphs(DuplicateGlyphPolicy::Reject)
        .build()
}
// ANCHOR_END: reference-bitmap-font

// ANCHOR: reference-errors
pub fn report_resource_error(error: &anyhow::Error) {
    if let Some(stale) = error.downcast_ref::<engine::StaleHandle>() {
        engine::log::warn!(
            "resource {:?} #{} is no longer usable",
            stale.kind,
            stale.id
        );
    } else if let Some(path) = error.downcast_ref::<engine::InvalidAssetPath>() {
        engine::log::warn!("fix asset path {}: {}", path.path, path.reason);
    } else if let Some(missing) = error.downcast_ref::<AssetNotFound>() {
        engine::log::warn!("{} does not exist", missing.path);
    } else if let Some(load) = error.downcast_ref::<engine::AssetLoadFailed>() {
        engine::log::warn!("{} failed: {}", load.path, load.source);
    } else if let Some(missing) = error.downcast_ref::<engine::MissingLoader>() {
        engine::log::warn!("{} needs a loader for {}", missing.path, missing.output);
    } else if let Some(duplicate) = error.downcast_ref::<engine::DuplicateLoaderRegistration>() {
        engine::log::warn!(
            "duplicate .{} loader for {}",
            duplicate.extension,
            duplicate.output
        );
    } else if let Some(viewport) = error.downcast_ref::<InvalidLogicalViewport>() {
        engine::log::warn!("keep the previous viewport: {viewport}");
    } else {
        engine::log::warn!("{error:#}");
    }
}
// ANCHOR_END: reference-errors

// ANCHOR: reference-stats
pub fn previous_render(ctx: &FrameContext<'_>) -> engine::RenderStats {
    let stats = ctx.render_stats;
    let primitives: engine::RenderPrimitiveStats = stats.primitive_counts;
    println!(
        "{} primitives, {} draws, {} layers rebuilt, {} vertex bytes uploaded",
        primitives.total, stats.draw_calls, stats.layers_rebuilt, stats.uploaded_vertex_bytes
    );
    stats
}
// ANCHOR_END: reference-stats
