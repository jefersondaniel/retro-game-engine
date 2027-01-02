# rge-vita

`rge-vita` is a **beta** host that draws with GXM, reads buttons and
touch input, and sends sound to the system. Its API can change.

An emulator showed the game scene and captured music in a file.
Button presses reached the game inconsistently. Nobody listened to
the recording. Installation and play on hardware remain untested.

Keep your game in its library. `engine::run!` doesn't select this
host. Create a separate binary package that
depends on the game and on `rge-vita` at the same version as
`rge-engine`. In Rust the host library is named `engine_vita`.
Its entry points are available only when targeting Vita.

- Call `engine_vita::run` with your game type to read assets from
  the installed package.
- Choose `engine_vita::run_from` to supply a directory on the memory
  card instead. Put every required file there. Missing files do not
  fall back to the package.

Follow [Package your Vita game](https://jefersondaniel.com/retro-game-engine/advanced/vita-package/)
for the launcher, SDK, nightly Rust toolchain and matching source
archive. Its build script makes a VPK. The
[experimental host guide](https://jefersondaniel.com/retro-game-engine/advanced/playstation-vita/)
covers emulator setup, controls and startup errors.

## Licence

MIT or Apache-2.0, at your choice. The finished program also includes
a threading library under the GNU LGPL. Before sharing it, check the
source and relinking instructions in `THIRD-PARTY-NOTICES.txt` inside
the VPK and provide the materials players need to relink it.
