# rge-soft

`rge-soft` draws the game's scene into a pixel buffer on the CPU.
It needs no graphics driver. The desktop and libretro hosts can use
it when requested or when OpenGL is unavailable. The sunxi host uses
it directly.

**Writing a game?** Depend on `rge-engine`. You can
[choose the CPU renderer](https://jefersondaniel.com/retro-game-engine/advanced/cpu-renderer/)
at startup without changing the game. If a scaled sprite looks blocky,
check its texture filter. This renderer uses the nearest pixel even
when the game requests linear filtering.

## Writing a host

Import the crate as `engine_soft`. Its host interfaces can change, so
keep it on the same release as the core.

For a window, keep a `SoftRenderer`, an `Image` and a `Presenter`
across frames. Use `Image::size_for` to choose the drawing size,
then call `Image::draw`. Use the presenter to scale the picture and
fill the bars around it. Your host submits the finished buffer.

If the window stays blank, inspect `Image::pixels` before the copy.
If the picture is already there, check the destination rectangle and
pixel order. See [Draw, then present](https://jefersondaniel.com/retro-game-engine/advanced/host-rendering/#draw-then-present).

Unit tests compare frame bytes across different thread counts and
row group sizes. They don't check what reaches the display.
