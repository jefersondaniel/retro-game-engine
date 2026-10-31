+++
title = "Engine Model"
weight = 10
+++

## A Game Is State That Changes Over Time

Imagine a player walking across the screen. Your game stores the player's
position, decides whether a wall blocks movement, and chooses the animation
frame. The engine displays a sprite at the position you supply and plays sounds
when you ask it to.

That division is enough to begin. You do not need to build an entity system,
scene manager, or asset pipeline before drawing your first sprite. This page
introduces the terms you will meet in the rest of the documentation.

## The Main Pieces

| Construct | Why you use it | Where to learn more |
|---|---|---|
| `Game` | Store your game state and implement startup and frame logic. | [Game lifecycle](/concepts/game-lifecycle/) |
| `FrameContext` | Access this frame's input, elapsed time, and engine services. | [FrameContext](/concepts/frame-context/) |
| `Assets` | Request files without waiting for them inside your frame callback. | [Assets and loading](/concepts/assets-loading/) |
| `Renderer` | Create and update sprites, layers, meshes, and text. | [Layers and transforms](/concepts/layers-transforms/) |
| `Audio` | Play sounds and control individual playbacks or groups. | [Audio](/concepts/audio/) |
| Input snapshots | Read the controls sampled for the current frame. | [Input](/concepts/input/) |

You receive these services through the context passed to `Game::new` and
`Game::frame`. Ordinary game code does not construct a renderer or open an audio
device. The **host runner** connects the same game code to a desktop window,
browser canvas, or another platform.

## Vocabulary You Will See

| Term | Meaning | Example |
|---|---|---|
| Asset | Content used by the game, such as an image, font, or sound. | A player's spritesheet. |
| Handle | A small key referring to a resource stored by the engine. Copying the key does not copy the resource. | `Image`, `Sound`, `Font`. |
| Retained item | Something the renderer remembers between frames until you change or destroy it. | A sprite identified by `ItemId`. |
| Owner | The subsystem responsible for a resource's operations and lifetime. | Query or unload a sound through `Audio`. |
| Initialization | Values used when creating an item. | `SpriteInit` supplies a layer and an initial position. |
| Mutation | A patch changing selected properties of an existing item. | `SpriteMutation` moves a sprite while keeping its other properties. |
| Logical coordinates | The game's coordinate space, independent of the physical window size. | A 320 × 180 game can be displayed in a larger window. |
| Ready | The owner has finished preparing the resource for use. | An image has been decoded and installed into renderer-owned state. |

A handle can exist before its resource is ready. For example, a sprite created
from a loading image remains invisible until the image becomes available. A
handle can also become **stale** after explicit release. Keeping another copy
does not keep the resource alive; [resource lifetime](/concepts/resource-lifetime/)
explains how to manage that deliberately.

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

## Practice the model

The [tutorial path](/tutorials/) connects these pieces in runnable steps: create a
retained sprite, drive it from input, change its atlas region, add text and sound,
and release a scene through its owners. Use the [API reference](/reference/)
when you need the complete operations or configuration choices for a construct.
