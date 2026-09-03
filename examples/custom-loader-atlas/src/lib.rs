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

pub struct CustomLoaderAtlas {
    atlas_data: Handle<KenneyAtlasData>,
    atlas_animation: Option<AtlasAnimationResources>,
}

struct AtlasAnimationResources {
    _atlas: Atlas,
    frames: Vec<AtlasRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
    regions_ready: bool,
}

impl Game for CustomLoaderAtlas {
    fn config() -> GameConfig {
        GameConfig {
            title: "Custom Loader Atlas",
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
            atlas_data: ctx.assets.load::<KenneyAtlasData>(ATLAS_XML),
            atlas_animation: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.atlas_animation.is_none() {
            self.try_create_atlas_animation(ctx)?;
        }

        if let Some(animation) = &mut self.atlas_animation {
            animation.check_regions(ctx.renderer)?;
            animation.frame_time += ctx.dt.min(Duration::from_millis(100));
            if animation.frame_time >= Duration::from_millis(160) {
                animation.frame_time = Duration::ZERO;
                animation.frame_index = (animation.frame_index + 1) % animation.frames.len();
                ctx.renderer.update_sprite(
                    animation.sprite,
                    SpriteMutation::new().source(SpriteSource::AtlasRegion(
                        animation.frames[animation.frame_index],
                    )),
                )?;
            }
        }

        Ok(())
    }
}

impl CustomLoaderAtlas {
    fn try_create_atlas_animation(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some((image, rects)) = ({
            match ctx.assets.readiness(self.atlas_data)? {
                AssetReadiness::Loading => None,
                AssetReadiness::Failed(error) => {
                    anyhow::bail!("failed to load Kenney atlas XML: {error}");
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
            anyhow::bail!("failed to load Kenney atlas image: {error}");
        }

        // The XML/custom asset is ready. Do not wait for the sheet image to be
        // ready: renderer resources accept pending image handles and become
        // drawable after the host-owned prepare path installs the image.
        self.atlas_animation = Some(create_atlas_animation(ctx, image, rects)?);
        Ok(())
    }
}

fn create_atlas_animation(
    ctx: &mut FrameContext<'_>,
    image: Image,
    rects: Vec<AtlasRegionRect>,
) -> anyhow::Result<AtlasAnimationResources> {
    let atlas = ctx.renderer.create_atlas(image)?;
    let frames = ctx.renderer.atlas_regions(&atlas, rects)?;
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let sprite = ctx.renderer.create_sprite(
        SpriteSource::AtlasRegion(frames[0]),
        SpriteInit::new(layer).position(vec2(256.0, 116.0)),
    )?;

    Ok(AtlasAnimationResources {
        _atlas: atlas,
        frames,
        sprite,
        frame_index: 0,
        frame_time: Duration::ZERO,
        regions_ready: false,
    })
}

impl AtlasAnimationResources {
    fn check_regions(&mut self, renderer: &engine::Renderer) -> anyhow::Result<()> {
        if self.regions_ready {
            return Ok(());
        }

        let mut all_ready = true;
        for region in &self.frames {
            if let Some(error) = renderer.atlas_region_error(*region)? {
                anyhow::bail!("failed to create Kenney atlas region: {error}");
            }
            all_ready &= renderer.atlas_region_status(*region)? == ResourceStatus::Ready;
        }
        self.regions_ready = all_ready;
        Ok(())
    }
}

engine::run!(CustomLoaderAtlas);
