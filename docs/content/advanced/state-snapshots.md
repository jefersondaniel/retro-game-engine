+++
title = "Quick-Save And Rewind"
weight = 40
+++

## What A Snapshot Is

A **snapshot** is a copy of the exact state of a game in progress: where
everything is, every timer, the score, which screen is showing. With
snapshots a game can offer:

- **quick-save and quick-load** in the middle of a level;
- **rewind**, by keeping a snapshot every second and stepping back through
  them;
- **replays and rollback netplay**, which restore a past moment and
  simulate forward again.

The engine has no snapshot feature, because what must be saved differs per
game. It does not need one: if your rules keep their state in plain Rust
values, a snapshot is a copy of those values. This page shows how to
organize a game so that copy is easy. Saving the copy to disk uses
[Saving data](@/concepts/saving-data.md).

## Keep The Rules' State In One Place

Split your game struct in two:

- the **core**: everything the rules need, as plain data. Positions, speeds,
  health, timers, the random-number generator, the current level's name.
  It can be copied, compared, and saved.
- the **view**: what is on screen and playing, as engine IDs. Layers,
  sprite IDs, the music's playback handle. It is rebuilt from the core and
  never saved.

```rust
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Core {
    level: String,                 // which level, by name
    player: Player,                // position, speed, health
    enemies: Vec<Enemy>,
    coins_left: Vec<Vec2>,
    score: u32,
    rng_seed: u64,                 // your random-number generator's state
    step: u64,                     // fixed steps simulated so far
}

struct View {
    world: LayerId,
    player_sprite: ItemId,
    enemy_sprites: Vec<ItemId>,
    coin_sprites: Vec<ItemId>,
    music: PlaybackHandle,
}

struct MyGame {
    core: Core,
    view: View,
}
```

Each frame, your rules change `core`, then the game updates `view` to match.
`ItemId`, `PlaybackHandle`, and other engine IDs never go into `core`: they
mean nothing after a restart.

## Quick-Save And Quick-Load

Saving copies the core into storage:

```rust
fn quick_save(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    let bytes = serde_json::to_vec(&self.core)?;
    ctx.storage.set("quick-save", bytes)?;
    ctx.storage.flush();
    Ok(())
}
```

Loading reads the core back, throws the old view away, and builds a new one
from the loaded core:

```rust
fn quick_load(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    let Some(bytes) = ctx.storage.get("quick-save") else {
        return Ok(()); // nothing saved yet
    };
    let core: Core = serde_json::from_slice(bytes)?;

    ctx.renderer.destroy_layer(self.view.world)?;   // removes every old sprite
    ctx.audio.stop(self.view.music);
    self.view = View::build(ctx, &core)?;            // sprites from the loaded state
    self.core = core;
    Ok(())
}
```

`View::build` is the same function the game uses when a level starts: it
creates a sprite for the player, one per enemy and coin, and starts the
level's music. Writing it once and using it for both is what makes loading
reliable.

If the loaded level needs pictures that are not loaded yet, `View::build`
can create the sprites right away: they appear when their pictures are
ready. Data the rules need, such as a level file, must be ready before
`core` is used; see [Waiting for data](@/concepts/assets-loading.md#waiting-for-data-before-going-on).

## Rewind

Rewind keeps recent snapshots in memory, no disk involved:

```rust
// Every 30 fixed steps (half a second at 60 steps per second):
if self.core.step % 30 == 0 {
    self.history.push(self.core.clone());
    if self.history.len() > 20 {
        self.history.remove(0); // keep the last 10 seconds
    }
}

// When the player holds the rewind button:
if let Some(past) = self.history.pop() {
    self.core = past;
    self.view.update_from(ctx, &self.core)?; // move sprites to the restored positions
}
```

Rewinding only moves existing sprites, so it can reuse a cheaper update
instead of rebuilding the view.

## Getting It Right

- **Do not replay effects.** Restoring a moment should not play every sound
  that happened before it. Play sounds when rules decide them, not when a
  view is built.
- **Version your saves.** Put a version number in `Core`, or use
  `#[serde(default)]` for new fields, so saves from an older version of the
  game still load, or fail with a clear message.
- **Test the round trip.** Save, run 100 steps, load, run the same 100
  steps with the same input, and check the core is identical both times. With
  `#[derive(PartialEq)]` on `Core` this is a short test.
- **Same input, same result.** Rewind and replays depend on the rules
  repeating exactly; [Fixed-step simulation](@/advanced/time-and-simulation.md#same-inputs-same-result)
  lists what breaks that.
