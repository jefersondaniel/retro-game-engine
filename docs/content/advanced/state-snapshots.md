+++
title = "State Snapshots"
weight = 40
+++

## Snapshot Game Meaning, Not Backend State

The framework does not prescribe a save-state API because games disagree about
what must be restorable. A robust game-owned snapshot contains authoritative
simulation data and enough content identity to rebuild presentation. It does not
serialize GPU objects, audio devices, host events, loader channels, or raw
framework internals.

Good snapshot candidates include screen/state identifiers, entity data, fixed
tick remainder, pending logical input, RNG state, animation clocks, and stable
content keys. `ItemId`, `PlaybackHandle`, and backend-native values are live
references and should be reconstructed.

## Split Core And Live State

```rust
struct GameCore {
    tick: u64,
    rng: DeterministicRng,
    world: WorldState,
    screen: ScreenId,
}

struct GameLive {
    world_layer: LayerId,
    sprites: Vec<ItemId>,
    music: Option<PlaybackHandle>,
}
```

The exact types are game-owned; the useful rule is that `GameCore` can be
serialized, compared, and tested without a graphics or audio backend. `GameLive`
can be destroyed and rebuilt from core state plus loaded content.

## Version And Validate Snapshots

Include a schema version and content identity. Reject incompatible data loudly
instead of applying stale entity layouts or different assets. Validate counts,
indices, finite values, and memory bounds before allocating large collections.

If content loads asynchronously, restore in phases: deserialize core state,
request required assets, wait for readiness, rebuild retained resources, then
resume simulation. Do not block `Game::frame` on I/O.

## Restore Side Effects Deliberately

Audio, transient particles, diagnostics, and host requests should not replay
accidentally during reconstruction. Restore long-lived music according to game
policy, recreate visible retained state, and suppress historical one-shot effects
unless the product explicitly wants them.

Graphics reset is a smaller version of the same idea. Framework CPU mirrors
rebuild ordinary resources automatically; `on_graphics_reset` exists only for
extra game-owned live state.

## Prove Round Trips

Test `save -> advance -> restore -> advance` and compare an authoritative state
hash at each tick. Run the same logical inputs after restore and confirm state,
RNG, and event decisions match. Presentation screenshots can supplement these
tests but should not be the authority for simulation equality.

Keep this contract in a helper or game crate. Portable save/load can be triggered
through game-owned input/UI and written with
[`ctx.storage`](/concepts/saving-data/). A custom host coupled to the
concrete game may call additional game-owned snapshot methods, but that is
optional product integration outside the reference `Game` lifecycle; it does not
add serialization requirements to every engine user.
