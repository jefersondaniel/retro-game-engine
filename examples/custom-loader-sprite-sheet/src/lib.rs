//! Loads Kenney TextureAtlas XML through an example-owned custom loader.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

mod kenney;

use kenney::{KenneyAtlasData, KenneyAtlasLoader};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const ATLAS_XML: &str =
    "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.xml";
const FRAME_NAMES: &[&str] = &[
    "character_yellow_idle",
    "character_yellow_walk_a",
    "character_yellow_walk_b",
];

pub struct CustomLoaderSpriteSheet {
    sheet_data: Handle<KenneyAtlasData>,
    sheet_animation: Option<SheetAnimationResources>,
}

struct SheetAnimationResources {
    _sprite_sheet: SpriteSheet,
    frames: Vec<SpriteRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
    regions_ready: bool,
}

impl Game for CustomLoaderSpriteSheet {
    fn config() -> GameConfig {
        GameConfig {
            title: "Custom Loader Sprite Sheet",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(KenneyAtlasLoader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.05, 0.07, 0.10));
        Ok(Self {
            sheet_data: ctx.assets.load::<KenneyAtlasData>(ATLAS_XML),
            sheet_animation: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.sheet_animation.is_none() {
            self.try_create_sheet_animation(ctx)?;
        }

        if let Some(animation) = &mut self.sheet_animation {
            animation.check_regions(ctx.renderer)?;
            animation.frame_time += ctx.dt.min(Duration::from_millis(100));
            if animation.frame_time >= Duration::from_millis(160) {
                animation.frame_time = Duration::ZERO;
                animation.frame_index = (animation.frame_index + 1) % animation.frames.len();
                ctx.renderer.update_sprite(
                    animation.sprite,
                    SpriteMutation::new().source(SpriteSource::SpriteRegion(
                        animation.frames[animation.frame_index],
                    )),
                )?;
            }
        }

        Ok(())
    }
}

impl CustomLoaderSpriteSheet {
    fn try_create_sheet_animation(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some((image, rects)) = ({
            match ctx.assets.readiness(self.sheet_data)? {
                AssetReadiness::Loading => None,
                AssetReadiness::Failed(error) => {
                    anyhow::bail!("failed to load Kenney sheet XML: {error}");
                }
                AssetReadiness::Ready(data) => Some((
                    data.image,
                    FRAME_NAMES
                        .iter()
                        .map(|name| data.rect(name))
                        .collect::<anyhow::Result<Vec<_>>>()?,
                )),
            }
        }) else {
            return Ok(());
        };
        if let Some(error) = ctx.renderer.image_error(image)? {
            anyhow::bail!("failed to load Kenney sheet image: {error}");
        }

        // The XML/custom asset is ready. Do not wait for the sheet image to be
        // ready: renderer resources accept pending image handles and become
        // drawable after the host-owned prepare path installs the image.
        self.sheet_animation = Some(create_sheet_animation(ctx, image, rects)?);
        Ok(())
    }
}

fn create_sheet_animation(
    ctx: &mut FrameContext<'_>,
    image: Image,
    rects: Vec<SpriteRegionRect>,
) -> anyhow::Result<SheetAnimationResources> {
    let sprite_sheet = ctx.renderer.create_sprite_sheet(image)?;
    let frames = ctx.renderer.sprite_regions(&sprite_sheet, rects)?;
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let sprite = ctx.renderer.create_sprite(
        SpriteSource::SpriteRegion(frames[0]),
        SpriteInit::new(layer).position(vec2(256.0, 116.0)),
    )?;

    Ok(SheetAnimationResources {
        _sprite_sheet: sprite_sheet,
        frames,
        sprite,
        frame_index: 0,
        frame_time: Duration::ZERO,
        regions_ready: false,
    })
}

impl SheetAnimationResources {
    fn check_regions(&mut self, renderer: &engine::Renderer) -> anyhow::Result<()> {
        if self.regions_ready {
            return Ok(());
        }

        let mut all_ready = true;
        for region in &self.frames {
            if let Some(error) = renderer.sprite_region_error(*region)? {
                anyhow::bail!("failed to create Kenney sprite region: {error}");
            }
            all_ready &= renderer.sprite_region_status(*region)? == ResourceStatus::Ready;
        }
        self.regions_ready = all_ready;
        Ok(())
    }
}

engine::run!(CustomLoaderSpriteSheet);
