# rge-core

`rge-core` defines the `Game` callbacks and the objects a game uses to
read input, load assets, draw and play sounds. It keeps the game's
drawing commands and resources between frames. The host supplies the
window, reads devices and presents the result.

**Writing a game?** Depend on `rge-engine` and import `engine::prelude::*`.
The [Quick Start](https://jefersondaniel.com/retro-game-engine/quick-start/)
shows how to launch the same game on desktop and the web.

## Writing a host

A host that depends on this crate directly imports `engine_core::host`.
The same interfaces are available through `engine::host`. These are
internal APIs. Keep the host and core on matching versions.

Start with one `RuntimeBuilder`. Take the assets, renderer and audio
from that builder so they share a resource owner. Each part can be
taken only once. Keep them alive and lend them to a `FrameContext`
for each callback.

Construct a `GameAdapter` with that context. After each callback,
check the host requests before calling the game again. For example,
a quit request should end the loop before another frame starts.

[Drive a game from a host](https://jefersondaniel.com/retro-game-engine/advanced/writing-a-host/)
checks construction, two frames, a simulated graphics reset and quit
in a test that needs no window.
