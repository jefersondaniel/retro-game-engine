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

struct CustomLoaderAtlas {
    atlas_data: Handle<KenneyAtlasData>,
    materialized: Option<MaterializedAtlas>,
}

struct MaterializedAtlas {
    _atlas: Atlas,
    frames: Vec<AtlasRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
}

impl Game for CustomLoaderAtlas {
    fn config() -> GameConfig {
        GameConfig {
            title: "Custom Loader Atlas",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }

    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(KenneyAtlasLoader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.05, 0.07, 0.10));
        Ok(Self {
            atlas_data: ctx.assets.load::<KenneyAtlasData>(ATLAS_XML),
            materialized: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.materialized.is_none() {
            self.try_materialize(ctx)?;
        }

        if let Some(materialized) = &mut self.materialized {
            materialized.check_errors()?;
            materialized.frame_time += ctx.dt.min(Duration::from_millis(100));
            if materialized.frame_time >= Duration::from_millis(160) {
                materialized.frame_time = Duration::ZERO;
                materialized.frame_index =
                    (materialized.frame_index + 1) % materialized.frames.len();
                ctx.renderer.update_sprite(
                    materialized.sprite,
                    SpriteMutation::new().source(SpriteSource::AtlasRegion(
                        materialized.frames[materialized.frame_index],
                    )),
                )?;
            }
        }

        Ok(())
    }
}

impl CustomLoaderAtlas {
    fn try_materialize(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if let Some(error) = ctx.assets.error(self.atlas_data)? {
            anyhow::bail!("failed to load Kenney atlas XML: {error}");
        }

        let Some(data) = ctx.assets.get(self.atlas_data)? else {
            return Ok(());
        };
        if let Some(error) = ctx.renderer.image_error(data.image)? {
            anyhow::bail!("failed to load Kenney atlas image: {error}");
        }
        let image = data.image;
        let rects = FRAME_NAMES
            .iter()
            .map(|name| data.rect(name))
            .collect::<anyhow::Result<Vec<_>>>()?;
        drop(data);

        // The XML/custom asset is ready. Do not wait for the sheet image to be
        // ready: renderer resources accept pending image handles and become
        // drawable after the host-owned prepare path installs the image.
        let atlas = ctx.renderer.create_atlas(image)?;
        let frames = rects
            .into_iter()
            .map(|rect| ctx.renderer.atlas_region(&atlas, rect))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::AtlasRegion(frames[0]),
            SpriteInit::new(layer).position(vec2(256.0, 116.0)),
        )?;

        self.materialized = Some(MaterializedAtlas {
            _atlas: atlas,
            frames,
            sprite,
            frame_index: 0,
            frame_time: Duration::ZERO,
        });
        Ok(())
    }
}

impl MaterializedAtlas {
    fn check_errors(&self) -> anyhow::Result<()> {
        for region in &self.frames {
            if let Some(error) = region.error() {
                anyhow::bail!("failed to materialize Kenney atlas region: {error}");
            }
        }
        Ok(())
    }
}

engine::run!(CustomLoaderAtlas);
