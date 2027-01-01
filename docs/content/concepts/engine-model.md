+++
title = "How The Engine Works"
weight = 10
+++

## A Game Is State That Changes Over Time

Imagine a player walking across the screen. Your game stores the player's
position, decides whether a wall blocks the way, and chooses the animation
frame. The engine shows a sprite at the position you give it and plays sounds
when you ask.

That split is enough to begin. You do not need an entity system, a scene
manager, or an asset pipeline before drawing your first sprite. This page
introduces the pieces and words you will meet in the rest of the docs; the
[Glossary](@/concepts/glossary.md) collects them.

## The Main Pieces

| Piece | What you use it for | Learn more |
|---|---|---|
| `Game` | Your game: its state, its startup, and what happens each frame | [Game lifecycle](@/concepts/game-lifecycle.md) |
| `FrameContext` (`ctx`) | Everything available during a frame: input, elapsed time, and the services below | [The frame context](@/concepts/frame-context.md) |
| `ctx.assets` | Ask for files (images, sounds, fonts, data) without waiting for them | [Assets and loading](@/concepts/assets-loading.md) |
| `ctx.renderer` | Create and change what is on screen: sprites, text, layers | [Sprites and sprite sheets](@/concepts/atlases-sprites.md) |
| `ctx.audio` | Play sounds and music | [Audio](@/concepts/audio.md) |
| `ctx.input` | Read the keyboard, gamepads, mouse, and touch for this frame | [Input](@/concepts/input.md) |

Your game never opens a window, a graphics context, or an audio device. The
engine has a small layer of code for each platform (desktop, browser, Android,
iOS, RetroArch) that does that and hands your game the services above. These
docs call that layer the **host**; your game code is the same on all of them.

## Words You Will See

| Word | Meaning | Example |
|---|---|---|
| Asset | A file the game uses. | The player's sprite sheet. |
| Handle | A small ID standing for a loaded file. Copying it does not copy the file. | `Image`, `Sound`, `Font`. |
| Item | Something on screen, kept by the engine between frames until you change or destroy it. | A sprite, known by its `ItemId`. |
| Init | The settings for a new item. | `SpriteInit` gives a sprite its layer and starting position. |
| Mutation | A change to an existing item. Only the fields you set change. | `SpriteMutation` moves a sprite and leaves the rest alone. |
| Logical coordinates | Positions on your game's own fixed-size screen, whatever the window size. | A 320 x 180 game shown in a 1920 x 1080 window. |
| Ready | A file has finished loading and can be shown or played. | A decoded image a sprite can display. |

A handle exists before its file is ready: a sprite made from a still-loading
image simply appears once the image is ready. A handle can also outlive its
file if you free the file on purpose; [Freeing resources](@/concepts/resource-lifetime.md)
explains when to do that.

## Who Does What

| | Your code | The engine | The host (platform layer) |
|---|---|---|---|
| Does | The rules: movement, collision, score, which screen is showing, animation timing, what your data files mean | Loading files, drawing what you created, playing sounds, turning devices into input | Opening the window or page, reading devices, timing frames, talking to the GPU and speakers |
| Never touches | Windows, GPU, audio devices | Your rules, your file formats | Your game's state |

You only write the first column. That is why one game runs everywhere: the
engine and the host change per platform, and your code does not.

## What Happens In One Frame

About 60 times per second:

1. **The engine collects input** and the files that finished loading since
   the last frame.
2. **It calls your `frame`**, passing `ctx`.
3. **Your code reads the input**, updates your state (positions, score,
   timers), and **tells the engine what changed**: move this sprite, change
   that text, play this sound.
4. **The engine draws** everything on screen and the host shows it.

```rust
fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    // 3a. Read input.
    let jump = ctx.input.players().p1().a().pressed();
    // 3b. Update your state.
    if jump && self.on_ground {
        self.speed_y = -300.0;
        ctx.audio.play(self.jump_sound, PlayParams::default())?; // 3c. ask for a sound
    }
    self.speed_y += 900.0 * ctx.dt.as_secs_f32(); // gravity
    self.y += self.speed_y * ctx.dt.as_secs_f32();
    // 3c. Tell the engine what changed.
    ctx.renderer.update_sprite(self.player, SpriteMutation::new().position(vec2(self.x, self.y)))?;
    Ok(())
}
```

`frame` should be quick: it runs every frame. Loading files and other slow
work never happen inside it; you ask for a file and get it on a later frame.

## Your State, The Engine's State

Keep two kinds of things apart in your game struct:

- **Your game's state:** positions, health, score, the current screen,
  animation timers. Plain Rust values that mean something to your rules.
- **IDs of engine things:** the `ItemId` of a sprite, a `Sound`, a `Font`.
  They point at what the engine shows or plays.

Your rules work on the first kind and then update the second. That keeps the
rules easy to test, to save, and to restart: none of them depend on what is
on screen.

Things on screen stay there between frames: you create a sprite once, update
it when your state changes, and destroy it when you no longer need it. You
never redraw the whole screen yourself.

## What You Write Yourself

The engine gives you drawing, sound, input, and files. These are yours, in
plain Rust or with a crate:

| Need | Simple start | When it grows |
|---|---|---|
| Collision | A distance check for a character and coins in one lane ([Collect coins](@/tutorials/add-text-and-sound.md#detect-a-pickup)) | [rapier2d](https://rapier.rs) for physics |
| Screens (title, level, result) | An `enum` holding the current screen ([Change screens](@/tutorials/release-a-scene.md#model-the-screens)) | A stack of screens for menus over gameplay |
| Many enemies or bullets | A `Vec` of structs | An entity crate such as [hecs](https://docs.rs/hecs) |
| Random numbers | The [rand](https://docs.rs/rand) crate, seeded from `ctx.time.unix_time()` | |
| Saving | `ctx.storage` for small values ([Saving data](@/concepts/saving-data.md)) | [serde](https://serde.rs) for whole structs |
| A steady simulation rate | `ctx.dt` | [Fixed-step simulation](@/advanced/time-and-simulation.md) |

## Next

[Game lifecycle](@/concepts/game-lifecycle.md) shows the three functions every
game writes and when the engine calls them. If you prefer to learn by
building, the [tutorials](@/tutorials/_index.md) walk through a small game, and the
[Reference](@/reference/_index.md) lists every type and function.
