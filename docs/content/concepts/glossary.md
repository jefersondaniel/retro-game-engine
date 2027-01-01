+++
title = "Glossary"
weight = 1000
+++

Words these docs use, in plain terms. Each entry links to the page that
explains it.

## The Game And Its Frames

**Game.** Your type that implements the `Game` trait. It holds your state
(positions, score, what screen is showing) and the engine calls its functions.
See [Game lifecycle](@/concepts/game-lifecycle.md).

**Frame.** One turn through the [game loop](@/concepts/engine-model.md#what-happens-in-one-frame).
The host samples input, calls your `frame` function and handles the picture.
The time between calls can vary.

**Callback.** A function you write for the host to call. For example,
[`Game::new`](@/concepts/game-lifecycle.md) builds the game before its first frame.

**`ctx` (the frame context).** The `FrameContext` the engine passes to your
functions. Everything your game can use comes from it: input, time, the
renderer, audio, assets. See [The frame context](@/concepts/frame-context.md).

**`dt` (delta time).** The time step for this frame, as a `Duration`.
It is capped at 250 ms. Libretro uses a fixed step of 1/60 second.
Multiply a speed in pixels per second by `ctx.dt.as_secs_f32()` to get
the distance for this step. See [frame time](@/concepts/frame-context.md#elapsed-time-dt).

**Platform (or host).** Where the game runs: desktop window, browser,
Android, iOS, or RetroArch (libretro). The engine has one piece of platform
code for each; your game is the same everywhere. See
[Platforms](@/concepts/host-targets.md).

**Logical resolution.** The fixed size of your game's screen in pixels, for
example 320 x 180, set in `GameConfig::internal_resolution`. The engine
scales it to the real window. All positions in your game use these
coordinates. See [Screen size and scaling](@/concepts/viewport-projection.md).

**`Vec2`, `UVec2`, `vec2`, `uvec2`.** 2D vectors from the
[glam](https://docs.rs/glam) math library, re-exported by the engine.
`Vec2` holds two `f32` (positions, sizes); `UVec2` holds two `u32` (pixel
sizes). `vec2(x, y)` and `uvec2(x, y)` build them.

## Pictures On Screen

**Item.** Something drawn on screen: a sprite, a text, or a mesh. You create
it once and get an `ItemId` back; it stays on screen, drawn every frame, until
you destroy it. To move it, you send it a change. This is what "retained"
means in these docs: the engine keeps (retains) your items between frames, so
you do not redraw everything each frame.

**HUD (heads-up display).** Information that stays in place while the
world moves, such as a [score](@/concepts/text-fonts.md).

**Glyph.** The shape a font draws for a character. A font can load
successfully and still have no glyph for a particular character.

**Baseline.** The line most letters stand on. A text item's position
gives the top of the first line. See [how to find the baseline](@/concepts/text-layout.md#place-the-last-line-by-its-baseline).

**Sprite.** An item that shows a picture (or part of one) at a position. See
[Sprites and sprite sheets](@/concepts/atlases-sprites.md).

**Image.** A picture loaded from a PNG or JPEG file, or built in memory. An
image is not on screen by itself; a sprite or a mesh shows it.

**Sprite sheet, sprite region.** A sprite sheet is one image that already
holds many pictures, such as every frame of a walk animation, packed by an
artist or a tool. A `SpriteSheet` is the engine's handle for such an image,
and a `SpriteRegion` is one rectangle of it, used as a sprite's picture. See
[Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md).

**Atlas, page.** An `Atlas` is a group of separate images that the engine
packs into shared textures, its pages, so their sprites draw together; the
game creates it, fills it, and destroys it with everything in it. Unlike a
sprite sheet, the game never sees where a picture lands. See
[Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md).

**Indexed image and palette.** An indexed image stores, for each pixel, a
number (0 to 255) instead of a color. A palette maps those numbers to colors.
Showing the same image with another palette recolors it for free, as retro
consoles did. See [Images and palettes](@/concepts/images-palettes.md).

**Layer.** A sheet that items are drawn on. Layers are stacked in order
(background, world, HUD) and each can be moved as a whole, which is how a
camera works. See [Layers and camera](@/concepts/layers-transforms.md).

**Mutation.** A change you send to an item: `SpriteMutation`,
`TextMutation`, `MeshMutation`. Only the fields you set change. See
[Changing items](@/concepts/typed-mutations-diagnostics.md).

**Visible, hidden.** Every item and layer can be hidden with
`visible(false)` (`set_layer_visible` for a layer) and shown again. A hidden
item keeps its place in the drawing order and costs nothing to draw. See
[Hiding an item](@/concepts/typed-mutations-diagnostics.md#hiding-an-item).

**Layer reuse, rebuild.** The engine keeps what it built for each layer and
draws it again as it is while nothing on the layer changed (reused).
Changing an item rebuilds its layer; moving the layer does not. See
[What a layer costs](@/concepts/layers-transforms.md#what-a-layer-costs).

**Culling.** Skipping items that cannot show because they are off screen or
clipped away. The engine does it for you; `render_stats.culled_items`
counts them.

**Transform.** A move, scale, rotation, or slant applied to points
(`Transform2D`). Layers use one for the camera; sprites and meshes can have an
extra one.

**Blend mode.** How an item's pixels mix with what is already on screen:
normal transparency, adding light, multiplying, and so on. See
[Blending, clipping, color effects](@/concepts/blending-clipping.md).

**Clip.** A rectangle that limits where an item or layer is drawn; anything
outside is cut off.

**Mesh.** An item with a free shape, made of triangles, each corner
(vertex) saying which point of the image it shows (its UV, from 0 to 1).
See [Meshes](@/concepts/meshes.md).

**Texture, GPU.** The graphics chip (GPU) draws from copies of your images in
its own memory, called textures. Each image has a texture of its own, except
images in an atlas, which share its pages.

**Upload.** Copying a picture to the GPU. It happens the first time the
picture is drawn or prewarmed, and again when needed after a change or
eviction. An update can send only the changed area. A growing atlas
page can need a whole upload.

**Prewarm.** Asking the engine to upload a picture before anything draws it
(`ctx.renderer.prewarm(&source)`), so its first visible draw has less
work to do. Repeat the request while loading. See
[Loading screens](@/concepts/assets-loading.md#loading-screens).

**Texture budget.** Settings for upload work and the pictures kept on
the GPU. Visible draws can exceed the upload budget. Prewarming uses
the room left over. See
[Performance](@/advanced/batching-performance.md#texture-budgets).

**Draw call, batch.** A draw call is one request to the GPU. The engine
groups neighboring items that use the same texture and settings into one
batch, drawn with one call. Fewer calls run faster. See
[Performance](@/advanced/batching-performance.md).

**Quad.** The four-cornered shape a sprite, a sprite tile or a single
letter of text is drawn as. `render_stats` counts them.

**Render stats.** Numbers from the previous render attempt, in
`ctx.render_stats`: draw calls, quads, uploads, layers reused and rebuilt,
culled items. See
[Measure with render stats](@/advanced/batching-performance.md#measure-with-render-stats).

## Files And Loading

**Asset.** A file your game uses: an image, a sound, a font, a level file.
See [Assets and loading](@/concepts/assets-loading.md).

**Handle.** What a load call returns right away: a small ID such as `Image`,
`Sound`, `Font`, or `Handle<T>`, standing for the file while it loads. You
can use a handle immediately; a sprite made from a still-loading image appears
once the image is ready.

**Loading, installing, ready, failed.** A file can be loading, ready or
failed. Some resources also report `Installing` while the host prepares
them for use. Loading can still cost frame time in a browser. A load fails with
`AssetNotFound` when the file does not exist, and with another error when it
exists but cannot be read or decoded; see
[When a file is missing](@/concepts/assets-loading.md#when-a-file-is-missing).

**Ranged read.** Loading only part of a file with `load_binary_range`, for
formats that say where their contents are. Some sources must fetch the whole
file anyway; see
[Reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file).

**Mapped load.** Loading a whole file with `load_binary_mapped`, so that where
the platform can, its bytes are a memory mapping the system reads in and drops
as needed, not part of the game's memory; see
[Keeping big files out of memory](@/concepts/assets-loading.md#keeping-big-files-out-of-memory).

**Loader.** Code that turns a file's bytes into data. The engine has loaders
for images, sounds, and fonts; you can write your own for your file formats.
See [Your own file formats](@/advanced/custom-asset-pipelines.md).

**Source, `user://`.** Where files come from. Paths without a prefix are
your game's own files; `user://` is files the player added; other prefixes
are sources your game mounted, such as a zip file.

**Unload, destroy.** Free a file's memory (`unload`) or remove an item from
the screen (`destroy`). See [Freeing resources](@/concepts/resource-lifetime.md).

## Input

**Physical input.** What the hardware did: a key or a pad button went down.

**Controls (player and system buttons).** What it means for your game: player
1 pressed Right, player 2 pressed A, the Back button was pressed. Bindings turn
physical input into controls. See [Input](@/concepts/input.md).

**Binding.** A rule such as "the Z key is player 1's A button".

**Pressed, released, down.** `pressed()` is true the frame a button went
down, `released()` the frame it went up, and `is_down()` while it is held.

**Event.** An input change with the time the host observed it. Polled
changes can share a timestamp. A short tap can fall between samples,
and a full event list can lose later events. Use events when order matters.

## Sound

**Sound.** A handle (`Sound`) to audio that may still be loading.
`play` returns a **playback** handle (`PlaybackHandle`) on success.
Plays of the same sound file can overlap. See
[Audio](@/concepts/audio.md).

**Volume group.** A set of playbacks with one shared volume, such as "music"
and "effects" for a settings menu.

**Loop region.** The part of a music track that repeats, after an intro
that plays once.

**Resident and streamed.** A resident sound keeps its decoded samples
in memory. A streamed sound decodes as it plays and can still keep the
whole compressed file. Browsers stream even short MP3 files.

**PCM.** Raw audio samples: numbers describing the sound wave. A PCM stream
lets your game generate sound itself.

## The Rest

**Host effect.** A request from your game to the platform, such as
fullscreen, a window title, or quitting. See
[The frame context](@/concepts/frame-context.md#requesting-host-actions).

**Storage.** Small saved data, such as settings and high scores, kept
between sessions. See [Saving data](@/concepts/saving-data.md).

**Worker.** Code with its own state that receives messages and sends
replies. It usually runs off the game thread. A browser can fall back
to the main thread, where slow work delays frames. See
[Background work](@/concepts/background-work.md).
