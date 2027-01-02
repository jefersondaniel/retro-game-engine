//! A repeating level for the loading guides. Run on desktop or replace
//! the Quick Start library. The host reads files and reports each render.

// ANCHOR: loading-game
use engine::prelude::*;

const PICTURE: &str = "assets/characters/beige_idle.png";
const SIDE: &str = "assets/side.txt";

pub struct Course {
    image: Image,
    side: BinaryAsset,
    playing: Option<(LayerId, ItemId, f32)>,
}

// ANCHOR: loading-side
fn read_side(ctx: &mut FrameContext<'_>, file: BinaryAsset) -> engine::Result<Option<f32>> {
    let x = match ctx.assets.binary_status(file)? {
        ResourceStatus::Ready => {
            let bytes = ctx.assets.take_binary(file)?;
            match std::str::from_utf8(&bytes)?.trim() {
                "left" => 96.0,
                "right" => 416.0,
                _ => anyhow::bail!("Expected left or right in {SIDE}"),
            }
        }
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(file)?.expect("failed load");
            if !error.is::<AssetNotFound>() {
                anyhow::bail!("{SIDE}: {error:#}");
            }
            96.0
        }
        _ => return Ok(None),
    };
    ctx.assets.unload_binary(file)?;
    Ok(Some(x))
}
// ANCHOR_END: loading-side

// ANCHOR: loading-leave
fn leave(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    sprite: ItemId,
    image: Image,
) -> engine::Result<()> {
    ctx.renderer.destroy_layer(layer)?;
    let error = ctx
        .renderer
        .update_sprite(sprite, SpriteMutation::new())
        .unwrap_err();
    assert!(error.is::<engine::StaleHandle>());

    assert_eq!(ctx.renderer.image_status(image)?, ResourceStatus::Ready);
    ctx.renderer.unload_image(image)?;
    let error = ctx.renderer.image_status(image).unwrap_err();
    assert!(error.is::<engine::StaleHandle>());
    Ok(())
}
// ANCHOR_END: loading-leave

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            internal_resolution: uvec2(640, 360),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.1, 0.1, 0.3));
        Ok(Self {
            image: ctx.assets.load_image(PICTURE),
            side: ctx.assets.load_optional_binary(SIDE),
            playing: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        if let Some((layer, sprite, seconds)) = &mut self.playing {
            *seconds += ctx.dt.as_secs_f32();
            if *seconds >= 3.0 {
                leave(ctx, *layer, *sprite, self.image)?;
                *self = Self::new(ctx)?;
            }
            return Ok(());
        }

        if let Some(error) = ctx.renderer.image_error(self.image)? {
            anyhow::bail!("{PICTURE}: {error}");
        }
        let source = SpriteSource::Image(self.image);
        ctx.renderer.prewarm(&source);
        if ctx.renderer.has_pending_work()
            || ctx.renderer.image_status(self.image)? != ResourceStatus::Ready
        {
            return Ok(());
        }
        let Some(x) = read_side(ctx, self.side)? else {
            return Ok(());
        };

        let layer = ctx.renderer.create_layer(LayerConfig::default())?;
        let sprite = ctx
            .renderer
            .create_sprite(source, SpriteInit::new(layer).position(vec2(x, 116.0)))?;
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        self.playing = Some((layer, sprite, 0.0));
        Ok(())
    }
}

engine::run!(Course);
// ANCHOR_END: loading-game
