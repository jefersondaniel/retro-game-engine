+++
title = "Custom Asset Pipelines"
weight = 20
+++

## The Boundary

A custom loader converts a seekable byte stream into pure Rust data. Loader
outputs implement `Asset + Send + Sync + 'static`; renderer/audio/backend-native
handles never cross from a worker as output state.

The complete pattern has four phases:

1. define pure parsed data and implement `Asset`;
2. implement `Loader` and request dependent assets through `LoadDeps`;
3. register the loader in `Game::loaders()` and submit a typed load;
4. when pure data is ready, construct game/renderer resources on the game thread.

## Define And Register A Loader

This shortened atlas loader stores parsed rectangles plus an image handle:

```rust
#[derive(Debug)]
struct AtlasData {
    image: Image,
    frames: Vec<AtlasRegionRect>,
}

impl Asset for AtlasData {}

#[derive(Clone, Copy)]
struct AtlasLoader;

impl Loader for AtlasLoader {
    type Output = AtlasData;

    fn extensions(&self) -> &'static [&'static str] {
        &["xml"]
    }

    fn load(
        &self,
        mut stream: StreamPayload,
        deps: &LoadDeps,
    ) -> anyhow::Result<AtlasData> {
        let metadata = parse_xml(&mut stream)?;
        let image = deps.load_image(AssetPath::relative(metadata.image_path))?;
        Ok(AtlasData { image, frames: metadata.frames })
    }
}
```

```rust
fn loaders() -> Vec<BoxedLoader> {
    vec![BoxedLoader::new(AtlasLoader)]
}

fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
    Ok(Self {
        atlas_data: ctx.assets.load::<AtlasData>("game/fighter.xml"),
        scene: None,
    })
}
```

Dispatch uses both extension and output type. Two loaders can understand the
same extension for different `Asset` outputs; duplicate registration of the
same route is rejected at startup.

## Dependency Paths And Completion

`AssetPath::relative` resolves beside the parent metadata. `AssetPath::root`
resolves from the content root. This virtual path model works with filesystem,
browser fetch, future VFS, and libretro content transports without exposing
platform APIs.

Dependent requests complete out of order. The atlas XML can become ready before
its image, or vice versa. Store dependency handles in the custom asset rather
than blocking the loader.

## Construct Resources On The Game Thread

Keep the readiness borrow narrow, copy handles/rectangles out, then call the
renderer. Guard the transition and retain every created handle so this block
runs only once:

```rust
if self.scene.is_some() {
    return Ok(());
}

let Some((image, rects)) = ({
    match ctx.assets.readiness(self.atlas_data)? {
        AssetReadiness::Loading => None,
        AssetReadiness::Failed(error) => {
            anyhow::bail!("atlas metadata failed: {error}");
        }
        AssetReadiness::Ready(data) => Some((data.image, data.frames.clone())),
    }
}) else {
    return Ok(());
};

let atlas = ctx.renderer.create_atlas(image)?;
let regions = ctx.renderer.atlas_regions(&atlas, rects)?;
self.scene = Some(SceneResources { atlas, regions });
```

Do not wait for the image if the renderer accepts a pending handle. Regions
validate once installation finishes. Poll their errors only when the game needs
to turn a late bounds/decode failure into its own UI or fatal error.

## Failure And Lifetime

`AssetReadiness::Failed` preserves the original shared loader error for
inspection/downcasting. `Assets::unload` releases the generic parsed value;
renderer resources built from copied data/handles have their own explicit
lifetime and must be destroyed separately.

On wasm, fetch is asynchronous and parsing stays out of `Game::frame`, but
custom decode work can still execute on the browser task rather than a worker.
Keep browser assets reasonably sized until worker/budget support is added.

Read [Custom Loader Atlas](/examples/custom-loader-atlas/) for the full parser
and pending-image flow. [Content-Driven Games](/advanced/content-driven-games/)
extends the same pattern to archives, indexed art, bitmap fonts, animation
metadata, and audio banks without making any source format part of the framework.
