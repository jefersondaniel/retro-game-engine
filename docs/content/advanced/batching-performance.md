+++
title = "Performance"
weight = 50
+++

## When To Care

A typical 2D game, with a few hundred sprites and some text, runs well
without any of this. Read on when:

- the game slows down with many sprites, such as thousands of bullets or
  particles;
- it targets slow phones or handheld devices;
- a new level or screen stutters when it first appears.

Measure before changing anything: the [numbers below](#measure-with-render-stats)
show where the time goes.

## The Short Version

Six habits cover most of what follows. If you have built the
[scrolling level](@/tutorials/scroll-a-level.md), you can
[put the numbers on screen](#watch-a-scrolling-level) and compare
two ways of drawing the same scenery.

| Habit | Why it helps | Details |
|---|---|---|
| Group many small pictures in a sprite sheet or an atlas | Neighboring sprites that share a texture and drawing settings can be drawn together | [What splits a batch](#what-splits-a-batch-and-what-to-do) |
| Move a layer for a camera, not every item on it | A layer's offset is applied by the GPU; moving items rebuilds their layer | [Unchanged layers](#unchanged-layers-cost-nothing) |
| Fade a layer, not every item on it | A layer's color is applied by the GPU; recoloring items rebuilds their layer | [Fading a layer](@/concepts/layers-transforms.md#fading-a-layer) |
| Put what changes every frame on its own layer | Layers where nothing changed are reused as they are | [Unchanged layers](#unchanged-layers-cost-nothing) |
| Hide items you will show again, instead of destroying them | Hidden items cost nothing to draw, and showing one again is one call that keeps its place in the draw order | [Hiding an item](@/concepts/typed-mutations-diagnostics.md#hiding-an-item) |
| Prewarm what must appear without a delay | Pictures are copied to the GPU the first time they are drawn | [First appearance stutters](#first-appearance-stutters) |

Things you do **not** need to do: skip off-screen items yourself (the
engine [culls them](#off-screen-items-cost-nothing)), or avoid resending
values that did not change (resending is free).

## How Drawing Works

The graphics chip (GPU) draws from its own copies of your images, called
**textures**. Each frame, the engine turns your sprites, text, and meshes
into **draw calls**, requests to the GPU to draw a group of shapes. Draw
calls are the main cost: each takes time no matter how few sprites it
draws, so 1,000 sprites in 1 draw call are far cheaper than 1,000 sprites in
1,000.

The engine groups sprites into one draw call, a **batch**, when they are
drawn one after another and share the same texture and settings. It never
reorders your sprites to group them, because that would change what covers
what. So the way to fewer draw calls is to make neighbors in drawing order
look alike to the GPU.

## What Splits A Batch, And What To Do

| Splits a batch | What to do |
|---|---|
| Sprites from different image files, interleaved | Group pictures drawn together: a sprite sheet when they come packed, an atlas when they are separate files ([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)) |
| Sprites from different atlases, interleaved | Draw one atlas's sprites together, on their own layer or `z` range |
| Alternating blend modes (normal, add, normal, add) | Put glows and other additive sprites on their own layer or `z`, so they draw together |
| Different clips | Group clipped items, or clip a whole layer once |
| Text between sprites | Put text on its own layer (a HUD layer above the world) |
| A mesh between sprites | Meshes and sprites never share a batch; keep meshes next to each other in drawing order |
| Items on different layers | Layers never share a batch, so each can be kept and moved on its own ([below](#unchanged-layers-cost-nothing)); expect at least one batch per layer |

Different positions, sizes, rotations, flips and colors can share a batch.
So can different regions of one sprite sheet.

An atlas can occupy several textures. Two pictures in the same atlas
can share a batch when they land on the same texture and the other
drawing settings agree. The order and layer still matter.

Separate images normally have separate textures. Switching back and
forth between them can cost many draw calls even when there are only
two files. Indexed sprites can use different palettes in one batch.

## Unchanged Layers Cost Nothing

The engine keeps, for every layer, what it sent to the GPU last frame, in GPU
memory of that layer's own. A layer where nothing changed is drawn again from
that copy: its items are not read, batched, or uploaded again. A scene that
stands still costs almost nothing per frame, however many sprites it has.

A layer that did change sends only itself, whatever its size and wherever it
is in the draw order. So a pulsing menu cursor costs the same whether it sits
under a dozen layers of text or above them, and a layer that gains or loses
items does not disturb the others. The same goes for working out the drawing
order: creating or destroying an item, or changing its `z`, re-sorts only that
item's layer. What a change costs depends on how many items are on **its own
layer**, which is why it pays to keep what changes apart from what does not.

A layer is rebuilt in the next frame when:

- **an item on it changed**: created, destroyed, hidden, shown, or changed to
  a **different** value. Changing one item rebuilds its whole layer.
  Sending the same position, color or picture again changes nothing, so a
  game may resend every field each frame;
- **an item on it is still waiting for its file**: the layer is rebuilt every
  frame until the picture or font has loaded;
- **something it shows changed under it**: a palette variant it shows was
  updated, a picture it shows was unloaded (its sprites go with it), the
  atlas page it draws from had to grow taller to fit a new picture, or it
  shows text and a font was unloaded (the engine then prepares its letters
  again);
- the window size or scale changed.

Changes to pictures, palettes and fonts reach only the layers that show
them. Updating a palette every frame for a shimmer rebuilds the layers
showing that variant and nothing else. Adding a picture to an atlas,
creating a palette variant, showing a new letter, or a file finishing
loading for some other layer rebuilds no layer at all. So change a palette
as often as the effect needs; what still matters is which layer the
changing sprites are on. A shimmering enemy on the same layer as the whole
level rebuilds the level every frame, and on a layer of its own it rebuilds
only itself.

Text that does not change costs nothing extra per frame: the engine looks up a
layer's letters only when that layer changed.

**Moving a layer does not rebuild it.** `set_layer_transform` hands the new
transform to the GPU, which moves everything on the layer. So **move the
layer, not the items**: a camera, parallax backgrounds and screen shake cost
one tiny update per layer, while moving every item yourself rebuilds the
layer each frame.

**Recoloring a layer does not rebuild it either.** `set_layer_color` is the
same kind of update, so a screen fade uploads no geometry
([Fading a layer](@/concepts/layers-transforms.md#fading-a-layer)).

Three things need the final positions on the CPU, so a layer that has them
is rebuilt when it moves:

- a layer clip in layer coordinates (`LayerClip::layer`);
- an item clip in item coordinates (`ItemClip::local`);
- text that snaps to whole pixels, which is the default (`TextSnap::Auto`).
  Keep score and menu text on a layer that does not move, or use
  `TextSnap::Never` for text that scrolls with the world.
  `TextSnap::WhenMinified` snaps, and so rebuilds its layer when it moves,
  only while the game is drawn smaller than its game resolution.

How to lay out a scene so most layers stay unchanged:

| To | Do |
|---|---|
| Scroll a level | Move the world layer with `set_layer_transform` |
| Animate a few characters over a big static level | Put the characters on a layer of their own, so the level layer is kept |
| Change a few of thousands of items that must stay together | Split them across several layers, for example by area of the level, if they need no `z` order between those groups. On our low-end test devices, one change among 8,000 sprites costs 30 to 45 ms on one layer and 4 to 7 ms split across 32 |
| Run many short-lived effects (bullets, particles) | Give them their own layer; it is rebuilt each frame, the rest are kept |
| Keep layers independent | Give each layer its own `priority`. Layers that share one interleave by `z`: an item that lands between another layer's items splits that layer into more draw calls and rebuilds it |

`ctx.render_stats.layers_rebuilt` and `layers_reused` count the parts of
layers rebuilt and kept in the last frame, and `uploaded_vertex_bytes` is 0
when nothing was rebuilt.

## Off-Screen Items Cost Nothing

The engine skips items that cannot show: a sprite, text or mesh wholly
outside the screen, or outside its clip, is not drawn, and its picture is
not sent to the GPU. A long level can keep every tile, enemy and pickup as
items and let the camera scroll over them; there is no need to hide or
destroy what is off screen yourself. Rotated and skewed items are kept
while any corner reaches the screen, and a big picture drawn as tiles, or a
long text, drops just the tiles and letters outside.

A layer moved with `set_layer_transform` (a camera) keeps items up to half
a screen past each edge, so small camera moves reuse the layer as it is
([above](#unchanged-layers-cost-nothing)). Once the camera has moved about
half a screen, the engine rebuilds the layer once for the new view.

Two things follow:

- A picture uploads when the renderer first keeps a draw that needs it.
  On a camera layer this can happen before it enters the screen.
  Prewarm large pictures during loading
  ([Loading screens](@/concepts/assets-loading.md#loading-screens)).
- Hiding an item (`visible(false)`) is still how to take an item out of
  view on purpose; `culled_items` counts only what the camera cannot see.

## Measure With Render Stats

`ctx.render_stats` describes the last frame that was drawn:

| Field | Meaning |
|---|---|
| `draw_calls` | Draw calls sent to the GPU: the main number to watch |
| `batches` | Groups the engine formed; close to `draw_calls`, which can be up to three times as many [in a libretro core](@/advanced/libretro.md), where a frame drawn straight into the frontend's framebuffer draws its edges again |
| `primitive_counts.quads`, `.meshes`, `.total` | How many sprites and text letters (quads) and meshes were drawn |
| `texture_uploads` | Images copied to the GPU in that frame |
| `uploaded_texture_bytes` | Bytes those copies sent ([below](#textures-that-change-during-play)) |
| `deferred_texture_uploads` | Prewarmed images that did not fit this frame's upload allowance and wait for a later frame |
| `texture_bytes_over_upload_budget` | Bytes the images this frame drew sent beyond the upload allowance; drawn images always upload, so this is what the frame paid instead of waiting |
| `resident_texture_bytes` | GPU memory used by textures |
| `buffer_uploads`, `uploaded_vertex_bytes` | Shape data sent to the GPU, only for the layers rebuilt; 0 when no layer was |
| `layers_reused`, `layers_rebuilt` | Layers drawn from an earlier frame's copy, and layers built again this frame ([above](#unchanged-layers-cost-nothing)). Layers that share a priority with another layer count once per stretch of drawing order. |
| `culled_items` | Items not drawn because they are off screen or clipped away ([above](#off-screen-items-cost-nothing)). On a layer moved with `set_layer_transform`, items up to half a screen past the edge are drawn and not counted. |

Log them while playing to see a scene's cost:

```rust
if ctx.input.keyboard().key(KeyboardKey::F3).pressed() {
    let stats = ctx.render_stats;
    engine::log::info!(
        "{} draw calls for {} quads, {} uploads",
        stats.draw_calls, stats.primitive_counts.quads, stats.texture_uploads
    );
}
```

How to read them:

- **Many quads with few draw calls** is a well-batched scene. A draw call
  count close to the quad count means neighbors keep switching texture or
  settings; [the table above](#what-splits-a-batch-and-what-to-do) shows
  what to group.
- **`layers_rebuilt` above 0 on every frame** while the game shows nothing
  new means something is changed every frame. Find which layer: move the
  moving things to a layer of their own.
- **`texture_uploads` above 0 on every frame** means pictures keep being
  copied to the GPU: the [resident budget](#texture-budgets) is too small
  for the scene, or a palette or atlas changes every frame. A palette
  changing every frame is fine (it sends one small row, see below); pictures
  that keep coming back are the budget.

## Watch A Scrolling Level

Start with [the complete game from lesson 05](@/tutorials/scroll-a-level.md#the-complete-game).
It has a long row of grass tiles with bushes between them, a moving
character, a coin and a fixed score.

Put four numbers under the score. You will see how much work the
renderer keeps when the camera moves.

### Put the numbers on screen

Add this function above `struct Level` in `src/lib.rs`.

<!-- BEGIN COMPILED: scrolling-frame-cost -->

```rust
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
```
<!-- END COMPILED: scrolling-frame-cost -->

The function waits half a second between readings so the words stay
still long enough to read. Each reading describes the last frame
drawn. It samples one frame. It does not average the frames during
that half second.

Add two fields to `Level`.

```rust
cost: ItemId,
cost_elapsed: f32,
```

In `Level::new`, just after creating `score`, make another label.

```rust
let cost = label(ctx, font, hud, "", vec2(320.0, 52.0), 24)?;
```

Add the two fields to the `Self` that `Level::new` returns.

```rust
cost,
cost_elapsed: 0.0,
```

At the end of `Level::update`, just before `self.follow(ctx)`, add:

```rust
show_frame_cost(ctx, self.cost, &mut self.cost_elapsed)?;
```

The `&mut` lets the function change the time kept in the level.
The label belongs to the HUD. The existing `release` removes it.

This experiment needs OpenGL. Run the game with:

```sh
cargo run --features native -- --renderer opengl
```

If OpenGL cannot start, skip this experiment. The CPU renderer
counts drawing work differently.

Start a round and wait for the pictures to load.

| Word on screen | Field | What to look for |
| --- | --- | --- |
| Draw | `draw_calls` | How many drawing commands it took to draw the frame |
| Kept | `layers_reused` | How much of the previous work could be used again |
| Built | `layers_rebuilt` | How much had to be prepared again |
| Culled | `culled_items` | How many items the renderer could leave out |

Stand still for a few readings. Then hold Right and watch the
scenery move.

The walking sprite changes on the actors layer. The renderer can
often keep the grass and bushes. Once the camera moves far enough,
it needs to prepare another stretch of the level.

The camera keeps a margin around the screen, up to half a screen
past each edge. Some items outside the visible picture are already
prepared for the next part of the walk.

The counter itself changes a text item. You may see the HUD
rebuilt because of the measurement. A pickup also changes the
score and the coin.

### Take the scenery out of the atlas

Stop the game. In `Art::new`, replace:

```rust
let grass = ctx.assets.load_image_in(atlas, GRASS);
let bush = ctx.assets.load_image_in(atlas, BUSH);
```

with:

```rust
let grass = ctx.assets.load_image(GRASS);
let bush = ctx.assets.load_image(BUSH);
```

Leave the coin in the atlas.

The level now owns the two images separately. In `Level::release`,
after destroying the layers and before destroying the atlas, add:

```rust
ctx.renderer.unload_image(self.art.grass)?;
ctx.renderer.unload_image(self.art.bush)?;
```

Run again. Walk to the same part of the level. Compare Draw with
your first reading.

The order of the sprites has stayed the same. The renderer still
meets a bush between runs of ground tiles. With separate textures
it has to change what it draws from each time it meets one.

An atlas gives neighboring pictures a chance to share a texture.
It cannot join sprites across separate layers or make every drawing
setting agree.

Restore both the loads and the release code before the next test.

### Make the level ten times longer

Change `WIDTH` from `3840.0` to `38400.0` and the loop from `0..60`
to `0..600`.

Keep the camera and the window the same size. Start a new round.
Look at the numbers in the first stretch of grass.

You have given the renderer many more items to leave out.
Look for a rise in Culled. You should not need ten times as many
draw calls to show the same stretch of ground.

The extra tiles still take memory and time to create. Culling
saves drawing work. It does not make an arbitrarily large level
free to store or build.

Restore the original width and loop after the test.

## First Appearance Stutters

An image is copied to the GPU the first time it is drawn, in that frame, so
it is never missing: a level that shows many new images at once makes that
frame slower, and `texture_bytes_over_upload_budget` says by how much it went
past the [upload budget](#texture-budgets). To keep that cost off frames
that matter, use a loading screen that **prewarms** the content: prewarm
uploads are what the budget paces, a few MiB per frame.
[Loading screens](@/concepts/assets-loading.md#loading-screens) shows how.

## Textures That Change During Play

Some textures change after they are on the GPU: an atlas page when you add
an image to it, a palette page when you create or update a palette variant,
and the engine's letter pages when text shows a letter for the first time.
The engine can send just the changed area, such as a palette row or a new
letter. A 64 x 64 atlas image with its one-pixel border occupies 66 x 66
texels. A partial upload costs about 4.25 KiB for indexed pixels or
17 KiB for full color.

A new page, a page that grew, or a texture that missed too many changes
can need a whole upload. `ctx.render_stats.uploaded_texture_bytes` shows
what each frame sent.

## Texture Size And Memory

Most games never need the GPU's size limits: an atlas sizes its pages for
you, and a picture larger than the limit still draws as a sprite, cut into
tiles. Two queries help when you do:

- `ctx.renderer.max_texture_size()` is the largest picture side, in pixels,
  the device's GPU accepts; older phones accept less than desktops. Check it
  when your game builds a big sheet of its own in code, or when a picture is
  meant for a mesh, which cannot be cut into tiles
  ([Large pictures on a mesh](@/concepts/meshes.md#large-pictures-on-a-mesh)).
- `ctx.render_stats.resident_texture_bytes` is how much GPU memory textures
  use after the last frame. Hosts keep it under the
  [resident budget](#texture-budgets) (64 MiB by default) by dropping the
  textures drawn least recently, which upload again when next drawn.

```rust
engine::log::debug!(
    "textures: {} KiB on the GPU, largest side {} px",
    ctx.render_stats.resident_texture_bytes / 1024,
    ctx.renderer.max_texture_size()
);
```

Watching the resident bytes while a scene plays shows whether its textures
fit the budget. When they don't, textures keep being dropped and uploaded
again, which shows up as `texture_uploads` every frame.

## Texture Budgets

Two numbers decide how the engine moves pictures to the GPU. Both are
settings of your game, in a `TextureBudget`:

| Setting | Default | What it limits |
|---|---|---|
| `upload_bytes_per_frame` | 8 MiB, two 1024 x 1024 pictures | Picture data copied to the GPU in one frame for prewarm requests, after what the frame draws. What a frame draws always uploads that frame, over the budget if it must. Prewarm uploads that do not fit wait for the next frame; the first upload of a frame always goes through, so a picture bigger than the budget still makes progress. |
| `resident_bytes` | 64 MiB | Picture data kept on the GPU. Beyond it, the pictures drawn least recently are dropped, and upload again the next time they are drawn. Pictures drawn this frame are never dropped. |

Both count the bytes the GPU really stores: width x height x 4 for a
full-color picture, width x height for an indexed (palette) one. A 2048 x
2048 background is 16 MiB; the same size as an indexed image is 4 MiB.

A large picture that is only greys, with no transparency, also takes width x
height on most devices, and looks the same. The engine notices by itself. It
must be at least about 128 x 128 pixels, no larger than the device's largest
texture, and not packed on an atlas page. In a macOS app and on the PlayStation
Vita it takes four times that, like any other picture. A smoothly filtered mesh
that repeats the picture adds a copy at four times that too.

**When to change them.** The defaults suit a 2D game on a phone with 1 GB
of memory. Change them when the numbers from
[render stats](#measure-with-render-stats) say so:

| You see | Means | Try |
|---|---|---|
| Loading screens take many frames; `deferred_texture_uploads` is often above 0 | The upload budget paces the prewarm | A larger `upload_bytes_per_frame`, or only behind loading screens (below) |
| Frames that show new pictures are slow; `texture_bytes_over_upload_budget` is above 0 | They upload more than the budget, on frames that draw | Prewarm those pictures on a loading screen, or add fewer new pictures per frame |
| Frames that show new pictures stutter on slow phones | Visible draws must upload immediately | Prewarm on a loading screen. Lower `upload_bytes_per_frame` to spread that prewarm work over more frames. |
| `texture_uploads` above 0 while nothing new appears; `resident_texture_bytes` stays at the budget | The scene's pictures do not fit, so they keep being dropped and uploaded again | A larger `resident_bytes`, or smaller pictures (indexed images use a quarter of the memory) |
| The game targets low-memory phones and also holds a lot of other data | Textures compete with everything else for the same memory | A smaller `resident_bytes` |

On desktops, 256 MiB or more resident is usually fine. On phones, stay near
the default unless you measured on your weakest target device: GPU memory
there is shared with everything else the phone runs.

**Set them at startup** in `GameConfig`:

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

**Change them while the game runs** with `ctx.renderer.set_texture_budget`;
the change applies from the next frame. A loading screen is the classic case:
nothing moves behind it, so a slow frame is not noticed, and a large upload
budget gets the next scene onto the GPU in fewer frames. Return to the usual
budget for play:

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

Keep the usual budget from `ctx.renderer.texture_budget()` in `new`, so the
loading screen returns to whatever your `GameConfig` chose.

## Work Your Game Controls

- Load files when a screen starts, not in the middle of play.
- Put items that come and go, such as bullets and particles, on a small layer
  of their own. Creating, destroying, hiding
  ([Hiding an item](@/concepts/typed-mutations-diagnostics.md#hiding-an-item)) or
  changing the `z` of one costs about the same there, however large the rest
  of the scene is, so use whichever suits your code. On a large layer, any of
  them rebuilds that layer.
- Change text only when the shown value changes: changing text lays out its
  letters again.
- Avoid rebuilding large meshes, palette variants, or bitmap fonts every
  frame; change positions and transforms instead. To animate a mesh's
  shape, edit its vertices with `update_mesh_vertices`
  ([Moving shapes](@/concepts/meshes.md#moving-shapes)).
- Move heavy calculations to a [background worker](@/concepts/background-work.md).

The [Mesh Basics](@/examples/mesh-basics.md) and [Text HUD](@/examples/text-hud.md)
examples are good places to watch the numbers change.
