+++
title = "Allwinner systems without a GPU"
weight = 124
+++

Use this page to decide whether the separate `rge-sunxi` host fits
your hardware. It runs a Linux program that takes over the display.
A matching CPU alone tells you very little about whether it will work.

| Evidence | What it covers |
| --- | --- |
| Run on hardware | Two Cortex-A7 systems without a GPU ran games. |
| Feature observed | On one, two gamepads worked and the game returned to the system menu. On the other, play was confirmed with built-in controls and a rotated screen. |
| Untested | Other boards, kernel interfaces and control layouts need their own checks. Those runs also tell us little about sound on another system. |

## Check the system first

If the device runs a desktop with windows and you just need to draw on
the CPU, try the [CPU renderer](@/advanced/cpu-renderer.md). If a menu
loads games as cores, check [libretro targets](@/advanced/libretro-targets.md).
The program described here needs direct access to the hardware.

| What to check | What the host does |
| --- | --- |
| Display and memory | Opens `/dev/disp` to control a display layer and `/dev/ion` to allocate buffers the display can read. The kernel must understand the requests the host sends to both. File names alone cannot establish this. |
| Buttons | Reads Linux input events under `/dev/input`. Check each direction and button on the actual layout. There is no keyboard, pointer or rumble. |
| Sound | Writes samples to `/dev/snd/pcmC0D0p`. If the output cannot open or stops responding, playback time can still advance while the host discards the samples. Listen as well as checking the game's playback state. |

The CPU draws at the game's logical size. The display hardware then
scales that picture to the screen. On the rotated layout the host
turns the picture so the game can still use landscape coordinates.

Try lowering the logical size if drawing takes too long. Changing
`RenderResolution` has no effect here. The display scaler smooths the
result even if you request a different presentation filter. The CPU
renderer itself lacks linear texture filtering. These are two separate
steps. Check fine lines and text on the final display. The borders
around a game have only been seen in black.

## Try a short run on matching hardware

A developer building for this system needs a Linux launcher that calls
`engine_sunxi::run` with the game's type. The library comes from
[`rge-sunxi`](https://crates.io/crates/rge-sunxi).
`engine::run!` does not select it. The following check assumes you
already have a compatible executable called `game` and a way to read
its standard error output.

Put the game's `assets` folder inside `content`. Pass the directory
that contains `assets` as the first argument. Without that argument
the game looks in the current directory. Leave room for writes under
`content/save` if the game saves progress. Neither `user://` nor
`app://` is available.

```sh
ENGINE_SUNXI_FRAMES=600 ENGINE_SUNXI_STATS=60 ENGINE_SUNXI_LOG_INPUT=1 ./game content
```

This limits the run to 600 frames and requests timings every 60.
Move in each direction and compare the logged input with the movement
on screen. If the game cannot start, check the first device error
before changing the art. If the picture appears but controls are
wrong, compare the events with the game's bindings.

Run again without the frame limit. Hold Select and Start together for
a second to ask the host to quit. Check that the menu regains the
display and that any saved progress survives a second launch.
