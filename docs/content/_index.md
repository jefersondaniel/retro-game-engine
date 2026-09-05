+++
title = "Retro Game Engine Documentation"
template = "index.html"
+++

Build 2D games in Rust with sprites, animation, text, sound, and portable input.
You write the game rules; the engine loads assets and presents the result.

## Start Here

**New to the engine?** Follow [Quick Start](/quick-start/) to run an example,
change its background color, and create your own game crate. You will need basic
Rust knowledge: structs, traits, and returning errors with `Result` and `?`.

**Want to understand the design first?** Read the
[engine overview](/concepts/engine-model/). It explains what a game stores, what
the engine manages, and what happens during one frame.

**Prefer to explore working code?** Browse the [examples](/examples/). Start
with Clear Color, then Bouncing Sprite. Each page explains the result and shows
the shared game source.

**Ready to build a feature?** Follow the [tutorials](/tutorials/) to move a sprite,
animate a sheet, add feedback, and replace a scene. Each page includes the exact
compiled game you can run and change.

**Looking up a type or method?** Open the [API reference](/reference/) for
construct introductions, complete operation tables, and enum choices.

## How You Build A Game

Your game is a Rust type implementing `Game`. Its `new` method creates the
initial state. Its `frame` method reads input, advances your rules, and updates
what the player sees and hears.

Graphics are **retained**: create a sprite once and it stays in the scene. Move
it by updating its position; remove it when it is no longer needed. Loading an
image gives you a handle immediately, so you can create the sprite while its
image is still loading.

The engine does not require a scene editor or a particular way to organize
entities. Start with ordinary Rust fields for position, health, score, and
resource handles. Add your own scene or entity system when your game needs one.

## Find A Task

| I want to… | Read this | See it working |
|---|---|---|
| Understand startup and the frame callback | [Game lifecycle](/concepts/game-lifecycle/) | [Clear Color](/examples/clear-color/) |
| Load an image and put it on screen | [Assets and loading](/concepts/assets-loading/), then [sprites](/concepts/atlases-sprites/) | [Bouncing Sprite](/examples/bouncing-sprite/) |
| Read controls and move something | [Move a sprite tutorial](/tutorials/move-a-sprite/) | [Bouncing Sprite](/examples/bouncing-sprite/) |
| Animate a spritesheet | [Atlases and sprites](/concepts/atlases-sprites/#animation-is-source-mutation) | [Sprite Animation](/examples/sprite-animation/) |
| Arrange backgrounds and a camera | [Layers and transforms](/concepts/layers-transforms/) | [Platform Scene](/examples/platform-scene/) |
| Draw a score or label | [Text and fonts](/concepts/text-fonts/) | [Text HUD](/examples/text-hud/) |
| Play sound effects or music | [Audio](/concepts/audio/) | [Platform Scene](/examples/platform-scene/) |
| Fit the game to different screen sizes | [Viewport and projection](/concepts/viewport-projection/) | [Logical Viewport](/examples/logical-viewport/) |
| Release a scene's resources | [Release a scene tutorial](/tutorials/release-a-scene/) | Run and replace the tutorial scene with Space |

## Go Deeper When You Need To

[Concepts](/concepts/) explains everyday engine behavior, including loading,
ownership, drawing order, and error handling. [Advanced topics](/advanced/)
cover custom asset pipelines, fixed-step simulation, performance, and host
integration. You do not need those advanced systems to start making a game.

Desktop and browser runtimes are implemented. Mobile and libretro currently
provide compile/API seams; their full runtimes remain planned. The shared
`Game` API keeps platform details out of your game logic. See
[host targets](/concepts/host-targets/) for the current boundaries.
