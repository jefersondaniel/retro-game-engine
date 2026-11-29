+++
title = "TextureBudget"
+++

`TextureBudget` sets how much picture data the host copies to the GPU each
frame (`upload_bytes_per_frame`, 8 MiB by default) and how much it keeps
there (`resident_bytes`, 64 MiB by default). Both count real bytes: a
1024 x 1024 RGBA picture is 4 MiB, an indexed one 1 MiB.

`GameConfig::texture_budget` sets it at startup, and
`Renderer::set_texture_budget` changes it from the next frame. What a
frame draws always uploads that frame, over the upload budget if it must,
so nothing drawn is missing; the budget paces prewarm requests, whose
uploads that don't fit wait for a later frame, and the first upload of
every frame always goes through.
Beyond the resident budget, the pictures drawn least recently are freed and
upload again when next drawn. `RenderStats` shows the effect:
`deferred_texture_uploads`, `texture_bytes_over_upload_budget`,
`texture_uploads`, and `resident_texture_bytes`.

## Use it

Raise both for a desktop game with large pictures:

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-texture-budget-config -->

```rust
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
```
<!-- END COMPILED: reference-texture-budget-config -->

Or upload faster only behind a loading screen, where a slow frame is not
noticed:

<!-- BEGIN COMPILED: reference-texture-budget-loading -->

```rust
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
```
<!-- END COMPILED: reference-texture-budget-loading -->

<!-- API: engine::TextureBudget -->

## Continue

Related types: [RenderStats](@/reference/render-stats.md), [Renderer](@/reference/renderer.md), [GameConfig](@/reference/game-config.md).

[Performance](@/advanced/batching-performance.md#texture-budgets) explains when
to change each number and how to measure the result.
