+++
title = "Own and release a scene"
weight = 4
template = "page.html"
+++

A scene can be an ordinary Rust struct that groups resources belonging to one part of your game. This engine does not impose a node tree: your game chooses when a scene begins and which resources survive its replacement.

This walkthrough creates a flag and a sound group, then replaces them on Space. The flag alternates between two positions so replacement is visible. The new scene plays a coin sound. Follow [text and sound feedback](/tutorials/add-text-and-sound/) first if playback handles are unfamiliar.

## Release in dependency order

Destroy the layer to remove its retained items, and destroy the group to stop its playbacks. Then unload the image and sound owned by this scene. These handles are explicit resource identifiers: dropping the Rust struct alone does not call this cleanup.

<!-- BEGIN COMPILED: scene-release -->

```rust
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.layer)?;
        ctx.audio.destroy_group(self.group)?;
        ctx.renderer.unload_image(self.image)?;
        ctx.audio.unload_sound(self.sound)?;
        Ok(())
    }
```
<!-- END COMPILED: scene-release -->

Release is idempotent for these same-runtime handles. Copies become stale after release; copying a handle does not preserve the resource. These cleanup operations also ignore foreign handles; ordinary resource reads and mutations reject handles from another runtime. Resources shared with another scene belong in a longer-lived owner and must be excluded from this method.

## Replace the scene

The frame releases the old scene, deliberately repeats cleanup to demonstrate idempotence, then creates a fresh scene and starts its sound. The new resource handles replace the old ones. This tutorial propagates failures to the host; a larger game could instead show a loading or error screen.

<!-- BEGIN COMPILED: scene-replace -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.players().p1().a().pressed() {
            self.scene.release(ctx)?;
            // Repeating cleanup of these same-runtime handles is safe.
            self.scene.release(ctx)?;
            self.right = !self.right;
            let x = if self.right { 476.0 } else { 100.0 };
            self.scene = Scene::create(ctx, vec2(x, 148.0))?;
            ctx.audio.play(
                self.scene.sound,
                PlayParams::default().group(self.scene.group),
            )?;
        }
        Ok(())
    }
```
<!-- END COMPILED: scene-replace -->

Removing a layer does not unload every asset used by its items. Likewise, stopping a group and unloading a sound are separate operations. Keep that ownership distinction when adding persistent fonts, shared atlases, or background music.

## Run and experiment

Run the exact game shown on this page from the repository root:

```sh
cargo run -p learning-paths-snippet --features native --bin release-a-scene
```

Edit `docs/snippets/learning-paths/src/scene.rs` and run the same command again. Press Space repeatedly. Each replacement should show one flag and start only its new one-shot sound.

## Troubleshooting and next references

If multiple flags accumulate, confirm you destroy the old layer before replacing the Scene value. If sound is silent, check browser unlock and the sound path.

Read [Resource lifetime](/concepts/resource-lifetime/) and [Audio](/concepts/audio/) for a broader treatment. The [API reference](/reference/) lists the owner methods and types used here.

## Complete checked game

This is the source compiled by that command. The small native launcher calls this same `Game` implementation; host packaging does not duplicate the game logic. See [host targets](/concepts/host-targets/) for current runtime availability.

<!-- BEGIN COMPILED: scene-game -->

```rust
use engine::prelude::*;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::Space,
    PlayerId::P1,
    PlayerButton::A,
)];

struct Scene {
    layer: LayerId,
    image: Image,
    sound: Sound,
    group: AudioGroupId,
}

impl Scene {
    fn create(ctx: &mut FrameContext<'_>, position: Vec2) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(
            "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png",
        );
        let sound = ctx
            .assets
            .load_audio("examples/assets/audio-formats/kenney-sfx-coin.wav");
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let group = ctx.audio.create_group()?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position),
        )?;
        Ok(Self {
            layer,
            image,
            sound,
            group,
        })
    }

    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.layer)?;
        ctx.audio.destroy_group(self.group)?;
        ctx.renderer.unload_image(self.image)?;
        ctx.audio.unload_sound(self.sound)?;
        Ok(())
    }
}

/// Replaces a game-owned scene on Space, releasing its resources explicitly.
pub struct SceneOwnershipGame {
    scene: Scene,
    right: bool,
}

impl Game for SceneOwnershipGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Press Space to replace the scene",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self {
            scene: Scene::create(ctx, vec2(100.0, 148.0))?,
            right: false,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.players().p1().a().pressed() {
            self.scene.release(ctx)?;
            // Repeating cleanup of these same-runtime handles is safe.
            self.scene.release(ctx)?;
            self.right = !self.right;
            let x = if self.right { 476.0 } else { 100.0 };
            self.scene = Scene::create(ctx, vec2(x, 148.0))?;
            ctx.audio.play(
                self.scene.sound,
                PlayParams::default().group(self.scene.group),
            )?;
        }
        Ok(())
    }
}
```
<!-- END COMPILED: scene-game -->

Continue with [resource lifetime](/concepts/resource-lifetime/) and the [API reference](/reference/).
