+++
title = "Engine Model"
weight = 5
+++

## Start With Three Owners

A game built with this framework has three cooperating layers. Your `Game` type
owns rules and simulation state. Framework subsystems own portable resources and
operations. A host runner owns platform integration such as the event loop,
graphics context, input devices, content transport, and audio device.

Keeping those responsibilities separate is the central design rule:

| Layer | Owns | Does not own |
|---|---|---|
| Game/helpers | world state, screens, animation policy, collision, fixed-step rules, content-format meaning | window APIs, GPU objects, audio devices |
| Framework | assets, retained rendering, portable input snapshots, playback handles, resource lifetime | genre rules, level formats, host event loops |
| Host runner | frame cadence, device sampling, content bytes, graphics/audio backends, packaging | gameplay state or game-specific parsing |

The same `Game` implementation can therefore run through different hosts
without conditional gameplay code.

## Follow One Frame

Before each callback, the host samples devices and settles completed loading
work. The framework exposes those results through `FrameContext`. Your game
reads the immutable input snapshot, advances its own state, and mutates retained
renderer/audio resources. After the callback, the host extracts and presents the
result.

```text
host samples + settles work
            -> FrameContext
            -> Game::frame
            -> retained mutations / audio calls / host requests
            -> host presents output
```

`Game::frame` is synchronous and must not perform platform I/O or expensive
parsing. Submit loads through `Assets`; put pure parsing in loaders; retain
handles and IDs in game state for later frames.

## Separate Simulation From Presentation

Gameplay values such as positions, health, timers, current screen, and animation
clock belong to your game. A sprite `ItemId`, `Sound`, or `Font` is a reference
to framework-owned presentation state. This distinction matters for restarts,
snapshots, testing, and graphics reset: gameplay state should remain meaningful
without GPU or audio-device objects.

The renderer is retained. Create an item once, update it when state changes, and
destroy it when its ownership scope ends. The game does not rebuild an immediate
draw list every frame.

## Build Domain Systems Above The Framework

The framework intentionally does not prescribe animation graphs, collision,
physics, scenes, entity storage, command recognition, deterministic simulation,
or save formats. Helpers can implement those policies using portable inputs,
assets, retained items, and direct audio calls. Keeping policies above the
framework lets different games choose radically different data models without
weakening the host-neutral boundary.

**Next:** [Game Lifecycle](/concepts/game-lifecycle/) shows when configuration,
loaders, construction, frames, and reset handling occur. Later,
[Time And Simulation](/advanced/time-and-simulation/) explains how to layer a
fixed simulation over the single frame callback.
