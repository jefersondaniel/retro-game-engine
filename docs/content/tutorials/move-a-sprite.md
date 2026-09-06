+++
title = "Move a sprite with input"
weight = 1
template = "page.html"
+++

A moving sprite connects three engine ideas: an asset handle names image data, an item retains drawing state, and your game stores the position used to update that item. You create the item once; each frame changes its position.

This walkthrough starts after [Quick Start](/quick-start/). Run commands from the repository root so the committed asset paths resolve. Arrow keys move a yellow flag; diagonal input has the same speed as horizontal input.

## Create a retained sprite

`load_image` returns a handle before loading necessarily finishes. A sprite can refer to that handle immediately. The renderer resolves its image as loading completes. Keep the returned item ID for subsequent changes; creating a new sprite every frame would accumulate retained items.

<!-- BEGIN COMPILED: moving-create -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png",
        );
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(100.0, 100.0);
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position),
        )?;
        Ok(Self { sprite, position })
    }
```
<!-- END COMPILED: moving-create -->

## Sample input and advance position

Keyboard bindings translate arrows into player-one directions. The frame reads held state, constructs a direction vector, and normalizes it so diagonals do not move faster. Multiplying by seconds makes 120 a speed in logical pixels per second. The 100 ms cap is this game's pause policy, not a fixed engine timestep.

<!-- BEGIN COMPILED: moving-update -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let player = ctx.input.players().p1();
        let direction = vec2(
            player.right().is_down() as u8 as f32 - player.left().is_down() as u8 as f32,
            player.down().is_down() as u8 as f32 - player.up().is_down() as u8 as f32,
        )
        .normalize_or_zero();
        self.position += direction * 120.0 * ctx.dt.as_secs_f32().min(0.1);
        self.position = self.position.clamp(Vec2::ZERO, vec2(576.0, 296.0));
        ctx.renderer
            .update_sprite(self.sprite, SpriteMutation::new().position(self.position))
    }
```
<!-- END COMPILED: moving-update -->

The clamp keeps this 64-pixel flag within the 640 × 360 logical viewport. Resize the window to see that logical movement coordinates remain the same.

## Run and experiment

Run the exact game shown on this page from the repository root:

```sh
cargo run -p learning-paths-snippet --features native --bin move-a-sprite
```

Edit `docs/snippets/learning-paths/src/moving.rs` and run the same command again. Try changing the speed to 240 or removing direction normalization. Compare diagonal movement.

## Troubleshooting and next references

If the flag is missing, check that you launched from the repository root. If it does not move, focus the game window and use arrow keys.

Read [Input](/concepts/input/) and [Bouncing Sprite](/examples/bouncing-sprite/) for a broader treatment. The [API reference](/reference/) lists the owner methods and types used here.

## Complete checked game

This is the source compiled by that command. The small native launcher calls this same `Game` implementation; host packaging does not duplicate the game logic. See [host targets](/concepts/host-targets/) for current runtime availability.

<!-- BEGIN COMPILED: moving-game -->

```rust
use engine::prelude::*;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
];

/// The moving-sprite walkthrough's complete game.
pub struct MovingSpriteGame {
    sprite: ItemId,
    position: Vec2,
}

impl Game for MovingSpriteGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Move a sprite",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png",
        );
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(100.0, 100.0);
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position),
        )?;
        Ok(Self { sprite, position })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let player = ctx.input.players().p1();
        let direction = vec2(
            player.right().is_down() as u8 as f32 - player.left().is_down() as u8 as f32,
            player.down().is_down() as u8 as f32 - player.up().is_down() as u8 as f32,
        )
        .normalize_or_zero();
        self.position += direction * 120.0 * ctx.dt.as_secs_f32().min(0.1);
        self.position = self.position.clamp(Vec2::ZERO, vec2(576.0, 296.0));
        ctx.renderer
            .update_sprite(self.sprite, SpriteMutation::new().position(self.position))
    }
}
```
<!-- END COMPILED: moving-game -->

Continue with [Animate a spritesheet](/tutorials/animate-a-spritesheet/).
