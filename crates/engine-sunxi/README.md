# rge-sunxi

`rge-sunxi` runs a game on Linux systems without a GPU that provide
compatible display and ION memory interfaces. It takes over the display.
The CPU draws at the game's logical size and the display hardware
scales the picture. A matching CPU alone doesn't guarantee support.

Keep your game on `rge-engine`. Add `rge-sunxi` to a separate Linux
launcher and call `engine_sunxi::run` with your game type.
`engine::run!` doesn't select this host. Pass the folder containing
`assets` as the first argument. Otherwise the game starts looking in
the current directory.

Games ran on two Cortex-A7 systems without a GPU. One handled two
gamepads. The other used built-in controls and a rotated screen.
Other kernels and button layouts need testing. Check sound by ear
because playback time can advance even when the host discards samples.

See the [hardware checks and short test run](https://jefersondaniel.com/retro-game-engine/advanced/allwinner/)
before building a launcher.
