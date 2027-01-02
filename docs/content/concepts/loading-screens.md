+++
title = "Wait for a level"
weight = 111
+++

Start each round on a dark blue screen. Switch to light blue and
create the character only when you know where to put it and the picture
is ready to draw. After three seconds of play, clear the level and
load it again.

Use a copy of the [Quick Start](@/quick-start/_index.md) project.
Keep its manifest, launcher and `assets/characters/beige_idle.png`.
You can leave `assets/side.txt` out for the first run.

## Two questions before play

1. **Can the game use the data?** Check the required picture for errors
   every loading frame. Read the [optional starting position](@/concepts/assets-loading.md#when-a-file-is-missing)
   once the picture is prepared. Both requests start together.
2. **Has the renderer caught up?** A ready image can still cost time on
   its first draw. Call `prewarm` for each sprite source to request
   texture uploads without drawing. Then ask `has_pending_work`.
   A failed picture counts as finished, so this check alone could
   start a game with an invisible player.

Return from `frame` while waiting. That lets the host render and
report what it managed to upload. A loop inside `frame` would keep
the very render you need from happening.

## The complete game

Replace `src/lib.rs` with this file. The `playing` field holds the
layer, sprite and elapsed seconds. While it is empty, only the
background colour signals loading, so even the loading screen needs
no files of its own.

<!-- BEGIN COMPILED: loading-game -->

```rust
use engine::prelude::*;

const PICTURE: &str = "assets/characters/beige_idle.png";
const SIDE: &str = "assets/side.txt";

pub struct Course {
    image: Image,
    side: BinaryAsset,
    playing: Option<(LayerId, ItemId, f32)>,
}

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
```
<!-- END COMPILED: loading-game -->

## Try a round

Run `cargo run --features native`. Check for one character on the left
during play. On a fast load the dark interval may be hard to see.
Create `assets/side.txt` containing just `right` before the next load.
Look for the change on the next round. Try `up` instead to exercise
the error path. Remove the file and restart to restore the default.

For a slow-load test, [export for the web](@/advanced/web.md) with
`side.txt` present. Disable the browser cache and delay the picture
response by two seconds. Check that the screen stays dark during the
delay and that the three seconds of play begin only after the switch.
A failed request should take the error path instead. A request that
never finishes can keep this example waiting indefinitely.

## If the screen stays dark

Check the file requests first. A missing optional file needs a real
missing-file response (HTTP 404 or 410). A server returning a success page for an unknown
path can send HTML to the position parser.

Then check the renderer. Prewarm requests last one render. Repeat the
whole set every loading frame, including pictures for hidden sprites.
Pictures on the same atlas page share an upload. For meshes use
`prewarm_mesh` with the wrap mode you will draw with.

Real draws get priority. Prewarming uses the remaining
[upload budget](@/advanced/batching-performance.md#texture-budgets).
The renderer also remembers loads it encountered last render,
uploads it deferred and renders the host hasn't reported yet.
Other items can therefore keep the answer true. A zero in
`ctx.render_stats.deferred_texture_uploads` describes the previous
frame and can be zero even before the first request.

On the web, image decoding can run in workers, but a fallback decode
on the main thread can still delay a frame. A loading screen can't
make a long operation interruptible.

See [Unload a level safely](@/concepts/resource-lifetime.md) for the
checks in `leave` and what to keep between rounds.
