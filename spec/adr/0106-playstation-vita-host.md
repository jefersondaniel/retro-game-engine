# 0106. An experimental PlayStation Vita host that draws with GXM

- Status: Accepted
- Date: 2026-12-29
- Amended by: [0114](0114-vita-games-outside-the-engine.md) (games outside the repository) and [0115](0115-new-crates-are-published-in-beta.md) (the crate is published)

## Context

The Vita has a 960x544 screen, a Cortex-A9 and a PowerVR SGX543MP4+. Its
native graphics API is GXM; OpenGL ES exists there only as third-party layers
over GXM. The target `armv7-sony-vita-newlibeabihf` is tier 3 in Rust and links
with VitaSDK. GXM takes compiled shader programs only, and Sony's compiler
cannot be shipped. `engine-sunxi` is the precedent for a host that owns its
whole device.

## Decision

- `crates/engine-vita` (`rge-vita`, not published) is a host of its own beside
  `engine-sunxi`: `engine_vita::run::<G>()`. It draws with GXM directly, from
  the same render primitives as the other renderers. `engine-gl` is untouched,
  and nothing was taken out of it: the two share the primitives and no more.
- One shader pair covers every draw. It is written out as GPU instructions by
  `gxp.rs`, so building needs no shader compiler and the repository holds no
  binaries. Desaturation is done on the CPU, in the texture or its palette.
- Clip rectangles are cut on the CPU, because GXM's region clip works in whole
  tiles. A mesh repeating part of a texture gets that part as its own texture.
- The game draws at 960x544, or into an offscreen image when its viewport
  configuration asks for one. The display queue paces it at 60 Hz.
- `scripts/vita/build.sh` is the only thing that needs VitaSDK and the nightly
  toolchain. On any other target the crate is empty but for code its unit tests
  run, so workspace builds need nothing new. `cargo rge` does not package for it.
- A game names its icon as it does for Android ([0104](0104-a-games-icon.md)):
  `icon` in `[package.metadata.rge.vita]`, a 128x128 PNG with an 8-bit palette
  and no transparency. `scripts/vita/settings.py` refuses any other before the
  build. It is checked and not converted, so no image library is needed and the
  game's artist chooses the 256 colours.
- There is one build, with NEON, for a console and for an emulator. Vita3K 0.2.1
  skips the 64-bit saturating instructions the compiler uses for ordinary code, so
  the engine is tested with a Vita3K that has them. A second build without NEON
  would hide the emulator's fault, and leave the players' file untested.
- Packages are "safe": they ask for no extended permissions, so installing one
  needs no "unsafe homebrew" setting.
- The host asks the system for its full speed at start, which costs battery. A
  program that asks for nothing probably runs a quarter slower.
- Sound is mixed on a thread of its own ([0108](0108-sound-is-mixed-on-its-own-thread.md))
  and goes to the music port at 44.1 kHz in blocks of 512, the setup a Godot
  port found clean on a console. Its 48 kHz ones crackled; which part of them was
  to blame is not known.
- The sound thread is the most urgent, then the game, then every other thread. The
  system does not share a core between threads of equal urgency, and Rust starts
  threads as more urgent than the program's first: decoding could stop the game.
- Every release offers the platform demo as a download, with checksums: for a
  Vita, and for Linux and Windows computers. CI builds it with a
  VitaSDK release pinned by SHA-256. It holds up neither the crates nor the docs.
- Each download carries its licences. `scripts/third_party_notices.py` gathers
  them from the crates that were linked, so the list cannot fall behind. The
  demo's asset list names only packs under CC0.

## Consequences

The examples run in Vita3K. The host has never run on a console: frame rate,
memory use and the hand-written shaders are unproven there.

A new effect in the engine's colour stage means writing GPU instructions by
hand; if that becomes common, an open shader compiler is worth its build.

A mesh whose vertices vary in both colour and alpha interpolates their product
rather than each apart. Linear filtering of a repeat whose side is not a power
of two is checked in the emulator only. There is one controller, no rumble, no
rear touch, and no pictures for the page a game starts from (LiveArea).

A program linked for the Vita contains `pthread-embedded`, which Rust's
standard library asks for and VitaSDK provides. It is LGPL-2.0-or-later, the one
part of this host that is not permissively licensed: whoever ships a game must
meet that licence for a statically linked library. Every package has its text,
where its source is, and how to put another version in. None of its code is here.

Desaturating a sprite whose texture has its own colours converts the sprite's
texels on the CPU at every new amount, and a mesh its whole texture.
A tint alpha above 1 does the same. The texels are edited before filtering and
not after, so the soft edges of a linearly filtered sprite are less opaque than
on other hosts. So are the translucent texels of a mesh whose vertices disagree
on an alpha above 1, which is drawn as at 1. Doing either right takes more
instructions in the fragment program, which wait for a console to try them on.

An atlas page that holds both straight and premultiplied images takes its GPU
memory twice.

Saving is not atomic there: replacing a file removes the old one and then
renames the new one, so a power cut in between leaves only `<key>.bin.tmp`,
which nothing reads back.
