# Changelog

## [0.15.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.14.0...v0.15.0) (2027-01-02)


### ⚠ BREAKING CHANGES

* **net:** links speak version 2 of their protocol. A program with an earlier rge-net and one with this can't connect: both see the link end as incompatible.

### Features

* **net:** finish a link without losing messages, tell its path, share the name look-up ([#172](https://github.com/jefersondaniel/retro-game-engine/issues/172)) ([d6a69f1](https://github.com/jefersondaniel/retro-game-engine/commit/d6a69f1376c6a10a954837d90a8869d3f07cd255))


### Bug Fixes

* **vita:** destroy the graphics context before the program ends ([#169](https://github.com/jefersondaniel/retro-game-engine/issues/169)) ([0d409cb](https://github.com/jefersondaniel/retro-game-engine/commit/0d409cbb9a09855b6833e24798a525fb9a165f42))


### Documentation

* correct what the guides and the reference say wrongly ([#174](https://github.com/jefersondaniel/retro-game-engine/issues/174)) ([f6f197c](https://github.com/jefersondaniel/retro-game-engine/commit/f6f197c36201cb6b338db242b3c08aae961a39f9))
* explain browser exports and troubleshooting under a subdirectory ([#199](https://github.com/jefersondaniel/retro-game-engine/issues/199)) ([1b820ac](https://github.com/jefersondaniel/retro-game-engine/commit/1b820ac0fa31f258a0647b82c6137fe363388739))
* explain game dependencies and host responsibilities in crate READMEs ([#226](https://github.com/jefersondaniel/retro-game-engine/issues/226)) ([5dfca88](https://github.com/jefersondaniel/retro-game-engine/commit/5dfca88fd37595c04320b0c20738e3cef6dc8fa8))
* explain game frames, startup settings, errors and logging ([#185](https://github.com/jefersondaniel/retro-game-engine/issues/185)) ([7056332](https://github.com/jefersondaniel/retro-game-engine/commit/70563325b0bb2267aa5a2a391d2e07673bb7a827))
* explain host rendering, runtime services and save backends ([#225](https://github.com/jefersondaniel/retro-game-engine/issues/225)) ([42335b2](https://github.com/jefersondaniel/retro-game-engine/commit/42335b254d135a0645f7ecec921a3f45b9a2cfbd))
* explain how to build, configure and distribute RetroArch cores ([#205](https://github.com/jefersondaniel/retro-game-engine/issues/205)) ([f2dda02](https://github.com/jefersondaniel/retro-game-engine/commit/f2dda02406e3e3cec1a23cdea76793b956a98e7b))
* explain how to extend the engine and drive a game from a host ([#224](https://github.com/jefersondaniel/retro-game-engine/issues/224)) ([c6f862c](https://github.com/jefersondaniel/retro-game-engine/commit/c6f862ca1627601b955b8e10cc0f9a4ade8aea3f))
* explain platform choices, portable projects and cargo rge builds ([#197](https://github.com/jefersondaniel/retro-game-engine/issues/197)) ([59efe88](https://github.com/jefersondaniel/retro-game-engine/commit/59efe88f7afc4d041f205cd1994b0fd4c869e142))
* explain player content imports and large file reads ([#217](https://github.com/jefersondaniel/retro-game-engine/issues/217)) ([61b3793](https://github.com/jefersondaniel/retro-game-engine/commit/61b379382b27f9f386e766b8c8bcbfc9fb3d744d))
* explain renderer and platform host crates ([#227](https://github.com/jefersondaniel/retro-game-engine/issues/227)) ([749bd1f](https://github.com/jefersondaniel/retro-game-engine/commit/749bd1f47fdbe1fd138e4ed4daac8bda8753c0cf))
* explain Vita packaging and Allwinner hardware support ([#209](https://github.com/jefersondaniel/retro-game-engine/issues/209)) ([e895585](https://github.com/jefersondaniel/retro-game-engine/commit/e895585005900e1501e8fc1d38d58e87ce460981))
* guide readers through the example gallery and check for merge conflicts ([#231](https://github.com/jefersondaniel/retro-game-engine/issues/231)) ([3606f69](https://github.com/jefersondaniel/retro-game-engine/commit/3606f69402f6718f29b616119bc0d69b81fa220a))
* keep reference links in sync with engine releases ([#232](https://github.com/jefersondaniel/retro-game-engine/issues/232)) ([edea496](https://github.com/jefersondaniel/retro-game-engine/commit/edea4964ad61bf045314f94c37951ef5c4114df2))
* organize game rules and teach fixed steps and rewind ([#221](https://github.com/jefersondaniel/retro-game-engine/issues/221)) ([2fd163e](https://github.com/jefersondaniel/retro-game-engine/commit/2fd163eec9eaa893d183699582bd1a9233ac81b7))
* organize the API reference and explain viewport settings ([#228](https://github.com/jefersondaniel/retro-game-engine/issues/228)) ([843fa2e](https://github.com/jefersondaniel/retro-game-engine/commit/843fa2e394613fdd7b127df54a194dd9b3cebceb))
* replace repeated reference setup with practical usage guidance ([#229](https://github.com/jefersondaniel/retro-game-engine/issues/229)) ([7755cd5](https://github.com/jefersondaniel/retro-game-engine/commit/7755cd5b9bd93d9e718c2856cf2bad1dce133ff2))
* separate iOS Simulator setup from device signing ([#207](https://github.com/jefersondaniel/retro-game-engine/issues/207)) ([65a8765](https://github.com/jefersondaniel/retro-game-engine/commit/65a876522b98148172db0255dc6850aa5d69b65b))
* teach Android packaging and testing with a playable game ([#201](https://github.com/jefersondaniel/retro-game-engine/issues/201)) ([994f137](https://github.com/jefersondaniel/retro-game-engine/commit/994f137bbb5d7463b539a4fe043fc6474d9260a0))
* teach archive sources and dependent asset loaders ([#218](https://github.com/jefersondaniel/retro-game-engine/issues/218)) ([b887710](https://github.com/jefersondaniel/retro-game-engine/commit/b8877101aa0f1a9fbd810df8068091c0349d0470))
* teach audio playback and saved volume controls ([#189](https://github.com/jefersondaniel/retro-game-engine/issues/189)) ([5667855](https://github.com/jefersondaniel/retro-game-engine/commit/5667855c8ecac407a9be612440817ee0df00c3f0))
* teach bitmap fonts, fallback coverage and perspective meshes ([#212](https://github.com/jefersondaniel/retro-game-engine/issues/212)) ([6ed10ee](https://github.com/jefersondaniel/retro-game-engine/commit/6ed10ee00a897c66c9dd27af4aaec01e38252119))
* teach bounded jobs, stale replies and worker failures ([#223](https://github.com/jefersondaniel/retro-game-engine/issues/223)) ([f4ce301](https://github.com/jefersondaniel/retro-game-engine/commit/f4ce3011c4f1225452d3878c7a472f6f2f282428))
* teach desktop distribution and Windows packaging ([#206](https://github.com/jefersondaniel/retro-game-engine/issues/206)) ([7fa270d](https://github.com/jefersondaniel/retro-game-engine/commit/7fa270dcbcbd0d871ee7afe3a77ae23a89a82079))
* teach file loading, loading screens and level cleanup ([#194](https://github.com/jefersondaniel/retro-game-engine/issues/194)) ([196bc57](https://github.com/jefersondaniel/retro-game-engine/commit/196bc575dcdd78377cbd8c8288edb1c1ee22123a))
* teach font loading, score updates and text layout ([#187](https://github.com/jefersondaniel/retro-game-engine/issues/187)) ([1e09604](https://github.com/jefersondaniel/retro-game-engine/commit/1e096043dea6c57a0d5de2af734bbe416e25105a))
* teach frame diagnosis, rendering costs and memory budgets ([#211](https://github.com/jefersondaniel/retro-game-engine/issues/211)) ([c5f7551](https://github.com/jefersondaniel/retro-game-engine/commit/c5f755199c6719e929be08896db922ad075a7689))
* teach level validation and content index generation ([#220](https://github.com/jefersondaniel/retro-game-engine/issues/220)) ([ca996da](https://github.com/jefersondaniel/retro-game-engine/commit/ca996daf30817764a1eb6725b7ea34addaa2d3ab))
* teach one finished game, from an empty folder to a copy to share ([#175](https://github.com/jefersondaniel/retro-game-engine/issues/175)) ([0f56cdf](https://github.com/jefersondaniel/retro-game-engine/commit/0f56cdfb422d6453723cadd519dd81e7c17b64d2))
* teach overlapping voices and PCM stream buffering ([#214](https://github.com/jefersondaniel/retro-game-engine/issues/214)) ([96a5518](https://github.com/jefersondaniel/retro-game-engine/commit/96a5518a5889a4247e1568e04235ea46263012af))
* teach playing over a network, from two windows to a real lobby ([#173](https://github.com/jefersondaniel/retro-game-engine/issues/173)) ([c536ef6](https://github.com/jefersondaniel/retro-game-engine/commit/c536ef6d43508715af12452623d4006cf29dcc03))
* teach pointer dragging and ordered input recovery ([#191](https://github.com/jefersondaniel/retro-game-engine/issues/191)) ([504a5e7](https://github.com/jefersondaniel/retro-game-engine/commit/504a5e716a734fc55b21703c04bd53ecb98c4d9c))
* teach projection, retained frames, palettes, blending and clipping ([#196](https://github.com/jefersondaniel/retro-game-engine/issues/196)) ([2476796](https://github.com/jefersondaniel/retro-game-engine/commit/2476796cca9219f40c50610d5eb9a7b1cdbb4033))
* teach saving, migration, recovery and rewind ([#192](https://github.com/jefersondaniel/retro-game-engine/issues/192)) ([40dfb0c](https://github.com/jefersondaniel/retro-game-engine/commit/40dfb0c57e529146aa18c7cbd92ee8e639e673fd))
* teach sprite animation, camera movement and item selection ([#195](https://github.com/jefersondaniel/retro-game-engine/issues/195)) ([2463556](https://github.com/jefersondaniel/retro-game-engine/commit/24635565979b29d6281b7124b3df2212e8483d92))
* teach two-player input, saved bindings and controller vibration ([#190](https://github.com/jefersondaniel/retro-game-engine/issues/190)) ([48bb2cb](https://github.com/jefersondaniel/retro-game-engine/commit/48bb2cb12ee4afc90e311fb1efcebe82cb766949))

## [0.14.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.13.0...v0.14.0) (2027-01-01)


### ⚠ BREAKING CHANGES

* **vita:** a host that builds `FrameContext` itself must set `available_heap_bytes`, `None` where it is not known.
* `RendererBackendCaps` has a new field, `grey_textures`, for a host outside this repository to set (false keeps RGBA8), and in `rge-gl` `TextureUploadSource::pixels` is now `texels`, which also gives the size and format to upload in. Games need no change.

### Features

* publish rge-vita and rge-net on crates.io, in beta ([#161](https://github.com/jefersondaniel/retro-game-engine/issues/161)) ([f19c7b4](https://github.com/jefersondaniel/retro-game-engine/commit/f19c7b42909d1e4c94b5148ae639553d94414d6a))
* **vita:** build, run and package games outside this repository ([#160](https://github.com/jefersondaniel/retro-game-engine/issues/160)) ([0dcbd47](https://github.com/jefersondaniel/retro-game-engine/commit/0dcbd47d7498c1df4915dfac3b4180f74fdf8b45))


### Bug Fixes

* **renderer:** free the glyph pages an unloaded font leaves on the GPU ([#158](https://github.com/jefersondaniel/retro-game-engine/issues/158)) ([fff4d66](https://github.com/jefersondaniel/retro-game-engine/commit/fff4d6686600f06f392805554601e2219b25bcf1))
* **renderer:** keep other text on screen and free full-colour pages when a font is unloaded ([#159](https://github.com/jefersondaniel/retro-game-engine/issues/159)) ([c384db6](https://github.com/jefersondaniel/retro-game-engine/commit/c384db62d1c42af16c73d24a68370241641d83b1))


### Performance

* keep opaque grey pictures at one byte per texel ([#156](https://github.com/jefersondaniel/retro-game-engine/issues/156)) ([608716d](https://github.com/jefersondaniel/retro-game-engine/commit/608716d2def14be8949612e71b2a358d8e4692b6))

## [0.13.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.12.1...v0.13.0) (2026-12-31)


### ⚠ BREAKING CHANGES

* `ImageSnapshot::pixels` and `IndexTextureSnapshot::indices` are now `TexturePixels`, read with `read()`, and a host outside this repository sets `RendererBackendCaps::uploads_textures`. `ImageData::Rgba8` has a new field, `source`, for a game that builds or matches it by its fields; one that uses `ImageData::rgba8` and the other functions needs no change.
* `PalettePageTexture` has a new public field, `solid_rows`. A host outside this repository that builds one gives it `SolidPaletteRows::default()`. One with its own program table sets `u_source_scale` wherever `ShaderVariant::scales_source` says, or weighted pictures draw nothing. Games need no change.

### Features

* draw blended and solid-palette pictures with shorter shader programs ([#152](https://github.com/jefersondaniel/retro-game-engine/issues/152)) ([423b7a1](https://github.com/jefersondaniel/retro-game-engine/commit/423b7a13e58a7f1bdf8e98841cf3004bf92e0a39))
* let a game make an image's pixels again instead of keeping them ([#153](https://github.com/jefersondaniel/retro-game-engine/issues/153)) ([1d76558](https://github.com/jefersondaniel/retro-game-engine/commit/1d765582dc0c04b53eaf33998abe349abf57635f))
* run games on PlayStation Vita and link two players over the network ([#149](https://github.com/jefersondaniel/retro-game-engine/issues/149)) ([be797ff](https://github.com/jefersondaniel/retro-game-engine/commit/be797ff9dbc9d7be2d47880849d980e5ec929c96))


### Bug Fixes

* **libretro:** repeat a frame's edges for frontends that smooth it ([#155](https://github.com/jefersondaniel/retro-game-engine/issues/155)) ([13d2ca3](https://github.com/jefersondaniel/retro-game-engine/commit/13d2ca37d5fbc683c9a1d404007de6f7d259069b))

## [0.12.1](https://github.com/jefersondaniel/retro-game-engine/compare/v0.12.0...v0.12.1) (2026-12-23)


### Bug Fixes

* **audio:** start on output devices that refuse the requested format ([#147](https://github.com/jefersondaniel/retro-game-engine/issues/147)) ([25a2437](https://github.com/jefersondaniel/retro-game-engine/commit/25a2437a9e1749cba98c1a11fc9421f734374560))

## [0.12.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.11.1...v0.12.0) (2026-12-23)


### Features

* give games an icon for their window and their Android app ([#145](https://github.com/jefersondaniel/retro-game-engine/issues/145)) ([87b6a24](https://github.com/jefersondaniel/retro-game-engine/commit/87b6a24dc4a397c8b6b135d090fd7de0fa5717f1))
* **sunxi:** support the SJGAM M22 Pro's display and controls ([#141](https://github.com/jefersondaniel/retro-game-engine/issues/141)) ([787b45f](https://github.com/jefersondaniel/retro-game-engine/commit/787b45f1d869ba4af664f4c3898a8aa5a6f1b0e1))

## [0.11.1](https://github.com/jefersondaniel/retro-game-engine/compare/v0.11.0...v0.11.1) (2026-12-21)


### Bug Fixes

* **wasm:** fetch a whole file again when the browser cache cuts it short ([#142](https://github.com/jefersondaniel/retro-game-engine/issues/142)) ([0e4c158](https://github.com/jefersondaniel/retro-game-engine/commit/0e4c15846f1d6fb4a7cf2e9077e51404b2592cfa))
* **wasm:** stop judging a root's lengths after a retry gains nothing ([#143](https://github.com/jefersondaniel/retro-game-engine/issues/143)) ([fea1839](https://github.com/jefersondaniel/retro-game-engine/commit/fea183964a6a0692a9668ac118a9547311bb7ac3))


### Documentation

* make the README a quick start that links to the docs ([#135](https://github.com/jefersondaniel/retro-game-engine/issues/135)) ([ed12e33](https://github.com/jefersondaniel/retro-game-engine/commit/ed12e3302ec94c96c0d963e9d385489566c89bce))
* open the README with what the engine is for ([#137](https://github.com/jefersondaniel/retro-game-engine/issues/137)) ([93d30d7](https://github.com/jefersondaniel/retro-game-engine/commit/93d30d7bb8114fd923fe899e173edda1a67c81c9))

## [0.11.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.10.1...v0.11.0) (2026-11-30)


### Features

* **cli:** add rge-cli with `cargo rge web` and `cargo rge asset-index` ([#125](https://github.com/jefersondaniel/retro-game-engine/issues/125)) ([510b901](https://github.com/jefersondaniel/retro-game-engine/commit/510b901d80dee30d002e0f2a56b0c4a7ef796560))
* **cli:** package Android APKs with `cargo rge apk` ([#129](https://github.com/jefersondaniel/retro-game-engine/issues/129)) ([4cfbc93](https://github.com/jefersondaniel/retro-game-engine/commit/4cfbc938a6ab1fdd35f22e3747326d97aa5f536c))
* **cli:** package iOS apps with `cargo rge ios` ([#130](https://github.com/jefersondaniel/retro-game-engine/issues/130)) ([1532186](https://github.com/jefersondaniel/retro-game-engine/commit/153218617a4d20a8ccc386f8ec2c8b6784809d22))


### Bug Fixes

* **cli:** neutral names for the export marker and the build lock ([#133](https://github.com/jefersondaniel/retro-game-engine/issues/133)) ([ce7fdf5](https://github.com/jefersondaniel/retro-game-engine/commit/ce7fdf5980c9d6646bfb7f9ae8ef80a19c2a6be4))


### Documentation

* teach games made from crates.io, not a clone ([#131](https://github.com/jefersondaniel/retro-game-engine/issues/131)) ([089a044](https://github.com/jefersondaniel/retro-game-engine/commit/089a044578cc34690dde7cc1400c3d8739e31438))

## [0.10.1](https://github.com/jefersondaniel/retro-game-engine/compare/v0.10.0...v0.10.1) (2026-11-30)


### Bug Fixes

* **core:** ask for serde's derive feature that rge-core uses ([#123](https://github.com/jefersondaniel/retro-game-engine/issues/123)) ([cb64aa8](https://github.com/jefersondaniel/retro-game-engine/commit/cb64aa82ddf1b0bbbb7ce2e01025cbae90f2c6ba))


### Documentation

* make the README a reader's introduction ([#124](https://github.com/jefersondaniel/retro-game-engine/issues/124)) ([73c7c72](https://github.com/jefersondaniel/retro-game-engine/commit/73c7c72db72f0160b74026fd1fb7c93a6aa6b891))

## [0.10.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.9.0...v0.10.0) (2026-11-29)


### ⚠ BREAKING CHANGES

* a project depending on the engine by path names the package: `engine = { package = "rge-engine", path = "…/crates/engine" }`.

### Features

* **libretro:** supersample frames smaller than the game, with an Output quality option ([#116](https://github.com/jefersondaniel/retro-game-engine/issues/116)) ([e1597e9](https://github.com/jefersondaniel/retro-game-engine/commit/e1597e91faa6f48acb2eb951eb28fc3e3e62ee8b))
* publish the engine as rge-* on crates.io, docs on GitHub Pages, CI on every PR ([#120](https://github.com/jefersondaniel/retro-game-engine/issues/120)) ([05b299f](https://github.com/jefersondaniel/retro-game-engine/commit/05b299f8d68c2db849670f95722a1f7e0a9280ec))


### Bug Fixes

* **docs:** build the site for the Pages custom domain ([#122](https://github.com/jefersondaniel/retro-game-engine/issues/122)) ([5b65e10](https://github.com/jefersondaniel/retro-game-engine/commit/5b65e106bc8df418c1a39e90d8e402e4b1dc3956))


### Documentation

* serve the site under any base path, and check its links after the build ([#118](https://github.com/jefersondaniel/retro-game-engine/issues/118)) ([21d871a](https://github.com/jefersondaniel/retro-game-engine/commit/21d871ab2ed4cf396827480cd06efe2abc555c67))

## [0.9.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.8.0...v0.9.0) (2026-11-28)


### Features

* **libretro:** draw no more pixels than the screen shows, with an Output size option ([#114](https://github.com/jefersondaniel/retro-game-engine/issues/114)) ([f62a4fb](https://github.com/jefersondaniel/retro-game-engine/commit/f62a4fb0b3f520a49fffd045610a71c5c6dd6919))

## [0.8.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.7.0...v0.8.0) (2026-11-25)


### Features

* **assets:** load whole files mapped, and allocate atlas pages once ([#110](https://github.com/jefersondaniel/retro-game-engine/issues/110)) ([e849703](https://github.com/jefersondaniel/retro-game-engine/commit/e849703c9e537c7403516218d14e039b8d36e402))


### Bug Fixes

* **sunxi:** give the display layer back as it was found ([#113](https://github.com/jefersondaniel/retro-game-engine/issues/113)) ([74db4de](https://github.com/jefersondaniel/retro-game-engine/commit/74db4dedaf893611b39e5812cdfa5788041f6455))

## [0.7.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.6.0...v0.7.0) (2026-11-25)


### Features

* a CPU renderer for desktop and libretro games, and a host for GPU-less sticks ([#109](https://github.com/jefersondaniel/retro-game-engine/issues/109)) ([0e3f83f](https://github.com/jefersondaniel/retro-game-engine/commit/0e3f83f238585682bcb469edb92750ae8305af51))
* **renderer:** indexed images from a lent buffer, with a largest index the caller knows ([#106](https://github.com/jefersondaniel/retro-game-engine/issues/106)) ([41150e6](https://github.com/jefersondaniel/retro-game-engine/commit/41150e6ae3cf6501fd7fa7e6e64f7ce745163d56))

## [0.6.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.5.0...v0.6.0) (2026-11-24)


### ⚠ BREAKING CHANGES

* **audio:** OGG Vorbis with more than two channels is refused by the software audio backend (re-encode to stereo). Whole-loaded MP3 sounds install asynchronously and drop the encoder delay and padding. `BackendInstall` gains the `Deferred` variant for hosts that implement an audio backend.
* **android:** scripts/android/build_apk.sh and the documented 32-bit Android build now default to the thumbv7neon-linux-androideabi Rust target. Install it with `rustup target add thumbv7neon-linux-androideabi`; the library requires NEON. Pass --target armv7-linux-androideabi to keep the previous build.

### Bug Fixes

* **audio:** a streamed sound starts without a gap, and resumes on the right frame after running dry ([#101](https://github.com/jefersondaniel/retro-game-engine/issues/101)) ([55f3464](https://github.com/jefersondaniel/retro-game-engine/commit/55f3464593fea5e0a9e04c23fdd1456b592f4534))
* **audio:** symphonia decodes MP3 and OGG Vorbis everywhere; lewton and puremp3 leave ([#104](https://github.com/jefersondaniel/retro-game-engine/issues/104)) ([52dae3e](https://github.com/jefersondaniel/retro-game-engine/commit/52dae3e0e5bab04f407928ba42fd20d4362e6d37))
* **libretro:** cores start on GPUs with OpenGL ES 2.0 only (ask for ES 2 before ES 3) ([#102](https://github.com/jefersondaniel/retro-game-engine/issues/102)) ([fea0dbe](https://github.com/jefersondaniel/retro-game-engine/commit/fea0dbe927452a6cd20bcd5f60ddff575ea739f0))


### Performance

* **audio:** the software mixer makes no library call per sample and mixes in integer runs ([#99](https://github.com/jefersondaniel/retro-game-engine/issues/99)) ([2f5e9fc](https://github.com/jefersondaniel/retro-game-engine/commit/2f5e9fcb5fca461889940807475ffe0fb2c71ecb))


### Documentation

* **libretro:** screen orientation on phones, and loading a game from RetroArch's menu ([#105](https://github.com/jefersondaniel/retro-game-engine/issues/105)) ([ec08e2d](https://github.com/jefersondaniel/retro-game-engine/commit/ec08e2d3c29c2a4616182aa1eeef2018990634ad))


### Build

* **android:** 32-bit ARM builds assume NEON (thumbv7neon by default) ([#100](https://github.com/jefersondaniel/retro-game-engine/issues/100)) ([9eac70e](https://github.com/jefersondaniel/retro-game-engine/commit/9eac70e2501d90d96787596a8b43fcfcff652d61))

## [0.5.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.4.0...v0.5.0) (2026-11-22)


### ⚠ BREAKING CHANGES

* **gl:** the engine-gl planning functions take the prewarm split, and RenderStats gains texture_bytes_over_upload_budget.
* **storage, input:** flush() returns a StorageFlush; a match arm that used it as () must make it a statement.
* **text:** `TextOptions` gains a public `palette_lookup_offset` field. Code building it with a struct literal adds `palette_lookup_offset: Vec2::ZERO`, or starts from `TextOptions::default()`.
* **renderer:** `ImageData::Rgba8` gains `alpha` and `filter` fields, and `RenderTexture::Image` and `RenderTexture::BitmapFontPage` gain `alpha`. Code building them with struct literals adds the fields (`AlphaMode::Straight` and `TextureFilter::Nearest` keep the old behaviour) or uses the constructors.
* **renderer:** ViewportConfig::offscreen_fit takes the clear mode as its second argument; pass renderer.clear_mode() (or ClearMode::Always for the old result). SubmissionPlanner::plan_frame_into takes Option<GlClearColor>; wrap the clear color in Some, or pass None to draw over the target.
* **renderer:** the fields of BlendMode::AlphaSrcDst are BlendWeight, not u8. Build the mode through alpha_src_dst or alpha_src_dst_u8, or read a weight with BlendWeight::get.
* **renderer:** `MeshVertex` has a new public field, so struct literals no longer compile. Build vertices with `MeshVertex::new(position, uv, color)`, and `.w(w)` for a perspective weight.
* **text:** BitmapFontColorMode has a new PaletteLookup variant, and TextInit a new public `palette` field: exhaustive matches on the mode and TextInit struct literals need updating. A palette-lookup page's rgba_pixels() is empty; read indices() instead.
* **input:** FrameContext has a new `rumble: &mut Rumble` field. A custom host that builds a FrameContext passes one (Rumble::default()) and, after each frame, drains it with engine::host::rumble::take_requests.

### Features

* a game can be fullscreen on televisions, chosen apart from touchscreens ([#86](https://github.com/jefersondaniel/retro-game-engine/issues/86)) ([4adef2f](https://github.com/jefersondaniel/retro-game-engine/commit/4adef2fc7a952f499b31a7450af16394b79b8ec0))
* **assets:** app:// serves files shipped beside the program ([#77](https://github.com/jefersondaniel/retro-game-engine/issues/77)) ([d795cee](https://github.com/jefersondaniel/retro-game-engine/commit/d795ceec9a31a7e5203aa3ea7f9993bd842eeed0))
* **assets:** load optionally for searches, and say what chose the content root ([#64](https://github.com/jefersondaniel/retro-game-engine/issues/64)) ([1787ca7](https://github.com/jefersondaniel/retro-game-engine/commit/1787ca708e9c6e7f790916c82b66e00309f28fa4))
* **audio:** mix at the device's rate when it can't play the requested one ([#70](https://github.com/jefersondaniel/retro-game-engine/issues/70)) ([9f49bfa](https://github.com/jefersondaniel/retro-game-engine/commit/9f49bfa332c6f2142124bfd0454df965a7eca46e))
* **gl:** what a frame draws always uploads; the budget paces prewarm ([#72](https://github.com/jefersondaniel/retro-game-engine/issues/72)) ([856a341](https://github.com/jefersondaniel/retro-game-engine/commit/856a34198d7c4c7271eab8b3030e26dd4dcbd754))
* **host:** record frame stages when compiled in, and keep the present quad ([#69](https://github.com/jefersondaniel/retro-game-engine/issues/69)) ([7a4d52f](https://github.com/jefersondaniel/retro-game-engine/commit/7a4d52fc89bd7008039e3f92cb7c41f123b789bc))
* **input:** give each Android controller its own slot, with sticks and hot-plug ([3a96022](https://github.com/jefersondaniel/retro-game-engine/commit/3a96022718f32655153943453c5c9f1a7a04037e))
* **input:** rumble controllers through ctx.rumble ([5033e15](https://github.com/jefersondaniel/retro-game-engine/commit/5033e15665008b6e9b1ce7f41ab721c9c782e43e))
* **native:** ship desktop controller mapping tables from SDL and SDL_GameControllerDB ([#81](https://github.com/jefersondaniel/retro-game-engine/issues/81)) ([49be177](https://github.com/jefersondaniel/retro-game-engine/commit/49be1773c6aecdf8d8ff0f6502fc88ce9341e00f))
* **renderer:** add images to an atlas within a byte limit, and tell each page apart ([#73](https://github.com/jefersondaniel/retro-game-engine/issues/73)) ([b8f04c2](https://github.com/jefersondaniel/retro-game-engine/commit/b8f04c232eacc4b27665650ce18df47028a4238a))
* **renderer:** exact blend weights ([#62](https://github.com/jefersondaniel/retro-game-engine/issues/62)) ([def4458](https://github.com/jefersondaniel/retro-game-engine/commit/def4458676fc3c686adc81044465c24394886665))
* **renderer:** let a layer color grey and invert ([dd8464c](https://github.com/jefersondaniel/retro-game-engine/commit/dd8464c3487afce39451bf8d0a5063cd030556c4))
* **renderer:** let a mesh vertex carry a homogeneous weight for perspective ([#61](https://github.com/jefersondaniel/retro-game-engine/issues/61)) ([6851138](https://github.com/jefersondaniel/retro-game-engine/commit/68511384ef05a2b96d8a084490961ad3f2768e76))
* **renderer:** let frames draw over the one before with ClearMode::Never ([#63](https://github.com/jefersondaniel/retro-game-engine/issues/63)) ([dd6b121](https://github.com/jefersondaniel/retro-game-engine/commit/dd6b1212892d9349d0709b8ac862cb3698c7abd9))
* **renderer:** premultiplied-alpha textures, and images that choose their filter ([#65](https://github.com/jefersondaniel/retro-game-engine/issues/65)) ([0a9c032](https://github.com/jefersondaniel/retro-game-engine/commit/0a9c03258b87cdd8ddc6e84868a283ddc3ff9e7c))
* **renderer:** reuse freed atlas space, count atlas memory, free only what nothing draws ([#71](https://github.com/jefersondaniel/retro-game-engine/issues/71)) ([0e76183](https://github.com/jefersondaniel/retro-game-engine/commit/0e7618345c9f1da5de2a3e084badd17c4c6d92c5))
* **renderer:** set a text item's text in place ([#59](https://github.com/jefersondaniel/retro-game-engine/issues/59)) ([3a60e2e](https://github.com/jefersondaniel/retro-game-engine/commit/3a60e2e3dda6d73647ea298dbc1c1b72c7f0f5ef))
* **storage, input:** each flush reports its own outcome; iOS controllers and non-standard web pads ([#68](https://github.com/jefersondaniel/retro-game-engine/issues/68)) ([832bac9](https://github.com/jefersondaniel/retro-game-engine/commit/832bac9234cfd6eefd6bc4a6d96d72b3dfeb97ec))
* **text:** bitmap fonts may mix palette-lookup and RGBA pages, drawn in letter order ([#66](https://github.com/jefersondaniel/retro-game-engine/issues/66)) ([77a2f12](https://github.com/jefersondaniel/retro-game-engine/commit/77a2f12107afa4a980945c7419cd20755de59f9c))
* **text:** palette text, hard-edged TrueType fonts and font metrics ([#57](https://github.com/jefersondaniel/retro-game-engine/issues/57)) ([f424018](https://github.com/jefersondaniel/retro-game-engine/commit/f4240181a1f0d2353df490d001dfe46cbdedcfe8))
* **text:** tell whether a TrueType font draws a character ([#78](https://github.com/jefersondaniel/retro-game-engine/issues/78)) ([a1de0b9](https://github.com/jefersondaniel/retro-game-engine/commit/a1de0b9e0603961c62c45b4f3513cc0e77894114))
* **text:** TrueType fonts draw missing characters from fallback faces ([#76](https://github.com/jefersondaniel/retro-game-engine/issues/76)) ([8ebfbf0](https://github.com/jefersondaniel/retro-game-engine/commit/8ebfbf00c352e257a42d93971069a9f5b17735d7))
* **wasm:** slow browsers keep real-time speed: one GL error check, a lean canvas, a memory reserve ([#87](https://github.com/jefersondaniel/retro-game-engine/issues/87)) ([41756a2](https://github.com/jefersondaniel/retro-game-engine/commit/41756a22d872a5cb5b954a8e3835c9cf9c5c2ca1))
* **workers:** a game can ask whether its workers run in the background ([#80](https://github.com/jefersondaniel/retro-game-engine/issues/80)) ([3648905](https://github.com/jefersondaniel/retro-game-engine/commit/364890508613f58ed5f15b38bf2f9ba9a768df62))


### Bug Fixes

* **audio:** pick the best device sample format, not the first listed ([#58](https://github.com/jefersondaniel/retro-game-engine/issues/58)) ([bf32cc3](https://github.com/jefersondaniel/retro-game-engine/commit/bf32cc386c1d6313e5c0387618f0d89335ff3c21))
* **core:** a run extracted alone keeps what its layer's other runs found ([#96](https://github.com/jefersondaniel/retro-game-engine/issues/96)) ([85fb707](https://github.com/jefersondaniel/retro-game-engine/commit/85fb7075e8c091022e6a1f4d8725081b0b4e7460))
* **core:** an item partly culled records its layer's cull area ([#98](https://github.com/jefersondaniel/retro-game-engine/issues/98)) ([08b50e5](https://github.com/jefersondaniel/retro-game-engine/commit/08b50e501d0cc844d8ebe1fb98dbb1fbb1cf2c67))
* **gl:** a frame that fails mid-build gives back its geometry slot and its pending releases ([#93](https://github.com/jefersondaniel/retro-game-engine/issues/93)) ([e680b95](https://github.com/jefersondaniel/retro-game-engine/commit/e680b95dfabf222944a0265be77f51684ad9f062))
* **host:** keep the screen on from Android without a deadlock ([06cdf0b](https://github.com/jefersondaniel/retro-game-engine/commit/06cdf0b4493fe828b5a5d0c57e9fb26fc0e52574))
* **input:** clear the exception of each failed rumble lookup on Android ([d4dd058](https://github.com/jefersondaniel/retro-game-engine/commit/d4dd058aaebb06e95be9848850c304e1337746c8))
* **input:** place Android pads' right stick and faces like SDL, then correct at run time ([ed8e9c4](https://github.com/jefersondaniel/retro-game-engine/commit/ed8e9c4f41df355842a26d64e2320e21840d052a))
* **input:** read trigger buttons and C/Z that a desktop pad's mapping leaves out ([f6a71f3](https://github.com/jefersondaniel/retro-game-engine/commit/f6a71f318b0de2c6fdacb6093fcb474cf5305819))
* **input:** the web host reads a pad the browser doesn't map with the layout SDL knows for it ([#82](https://github.com/jefersondaniel/retro-game-engine/issues/82)) ([86a5455](https://github.com/jefersondaniel/retro-game-engine/commit/86a5455e97fd68ee9e5c6e025d5ca5bd921ec819))
* **input:** the web host reads an Android pad the browser gives no mapping in the standard order ([#83](https://github.com/jefersondaniel/retro-game-engine/issues/83)) ([b37d861](https://github.com/jefersondaniel/retro-game-engine/commit/b37d8612826907e512bd0a5653f3d299d5506a92))
* **render:** repeat a frame under either clear mode ([#79](https://github.com/jefersondaniel/retro-game-engine/issues/79)) ([16d3f64](https://github.com/jefersondaniel/retro-game-engine/commit/16d3f64623f72bda5ef36806ccfd0b1fca08e97e))
* **web:** a tap starts the sound, and a game can be fullscreen on touchscreens ([#84](https://github.com/jefersondaniel/retro-game-engine/issues/84)) ([2b69270](https://github.com/jefersondaniel/retro-game-engine/commit/2b692704f9492594b2155a5a8a0cc8bad37336d1))


### Performance

* **gl:** plan steady frames' textures from a dense resident table, without hashing ([#91](https://github.com/jefersondaniel/retro-game-engine/issues/91)) ([d1b576a](https://github.com/jefersondaniel/retro-game-engine/commit/d1b576a334ba375847309c69ebf5f48bf80bc6b8))
* **gl:** rebuild a layer run in one pass, from extraction to the frame's vertices ([#92](https://github.com/jefersondaniel/retro-game-engine/issues/92)) ([5f74bbb](https://github.com/jefersondaniel/retro-game-engine/commit/5f74bbbafa0f608615fa6f26f892552c9ee2b05d))
* **renderer:** layers that are hidden, empty or unchanged cost nothing per frame ([#95](https://github.com/jefersondaniel/retro-game-engine/issues/95)) ([7d3aab4](https://github.com/jefersondaniel/retro-game-engine/commit/7d3aab4507767235a872d2512bcd5d57ef44f6b1))
* **renderer:** make palette variants without hashing or copying the palette ([45f3f01](https://github.com/jefersondaniel/retro-game-engine/commit/45f3f016d8652d54e102edac61bbd3212ea90407))
* **renderer:** never write into textures the GPU may still be reading ([#74](https://github.com/jefersondaniel/retro-game-engine/issues/74)) ([00bf3c5](https://github.com/jefersondaniel/retro-game-engine/commit/00bf3c59a260faccab56ddd328c5301932860dc9))
* **renderer:** untinted shader programs for batches with no tint ([f521869](https://github.com/jefersondaniel/retro-game-engine/commit/f521869d709e7cacd408ab2fc805329e5959203d))
* **text:** read TrueType outlines when a glyph is drawn ([#75](https://github.com/jefersondaniel/retro-game-engine/issues/75)) ([d2cb48a](https://github.com/jefersondaniel/retro-game-engine/commit/d2cb48a701b7f418f6c0777e147f44d683db3f11))
* **wasm:** a frame made at the logical size goes straight onto a canvas of that size ([#88](https://github.com/jefersondaniel/retro-game-engine/issues/88)) ([27fd685](https://github.com/jefersondaniel/retro-game-engine/commit/27fd685cb1e8afb8909ade728ccf5ba9921260ca))
* **wasm:** ask the browser each frame only what no event says ([#89](https://github.com/jefersondaniel/retro-game-engine/issues/89)) ([c58d474](https://github.com/jefersondaniel/retro-game-engine/commit/c58d474f09d40e4c2c627a131e8fb13590360cdd))
* **wasm:** fence only the submissions a placement may need ([#97](https://github.com/jefersondaniel/retro-game-engine/issues/97)) ([777781b](https://github.com/jefersondaniel/retro-game-engine/commit/777781bd2a44a1343692b63afb869342fb2eced0))


### Documentation

* **adr:** mark ADRs 0056 to 0063 accepted, as merging accepts an ADR ([#67](https://github.com/jefersondaniel/retro-game-engine/issues/67)) ([c844da7](https://github.com/jefersondaniel/retro-game-engine/commit/c844da7dbb773ff99a65e4cb4720c682efeb7918))
* **spec:** describe desktop pad buttons the mapping leaves out ([4069cb3](https://github.com/jefersondaniel/retro-game-engine/commit/4069cb33e35817900033bd069eeebcd70d71f944))

## [0.4.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.3.0...v0.4.0) (2026-11-04)


### ⚠ BREAKING CHANGES

* **assets:** AssetSource::read_range returns a BinaryRange instead of a Vec<u8>, and slice_range is gone. Wrap bytes in BinaryRange::new(start, bytes), or use BinaryRange::from_slice for a file held in memory.
* **assets:** Assets::take_binary returns the bytes as Vec<u8> instead of a StreamPayload; wrap them in std::io::Cursor to read them as a stream.
* **renderer:** `RenderStats::path` and `RenderPath` are removed; read `layers_reused`, `layers_rebuilt` and `uploaded_vertex_bytes` instead. Neighboring layers no longer share a batch.
* **renderer:** `Atlas` (regions of one image) is now `SpriteSheet`, `AtlasRegion` is `SpriteRegion`, `AtlasRegionRect` is `SpriteRegionRect`, and `create_atlas(image)`, `atlas_region(s)`, `destroy_atlas`, `destroy_atlas_region` and `atlas_image` are `create_sprite_sheet`, `sprite_region(s)`, `destroy_sprite_sheet`, `destroy_sprite_region` and `sprite_sheet_image`. `create_indexed_image` no longer packs small images; create them with `create_indexed_image_in` in an `Atlas` to keep them batching. `ImageSnapshot` has a new `revision` field, and `HandleKind` has `Atlas`.
* **core:** `Transform2D::shear(Vec2)` is now `Transform2D::skew(Vec2)` with the same meaning (`x += y * skew.x`, `y += x * skew.y`). Replace calls one for one.

### Features

* **android:** treat a TV remote's center button as South ([9ed8b33](https://github.com/jefersondaniel/retro-game-engine/commit/9ed8b330321c3dcd88515e07933398c0a2442b67))
* **assets:** make ranged reads cheap and honest on every host ([f35907e](https://github.com/jefersondaniel/retro-game-engine/commit/f35907ecb10a83041bfc002409460ac36805a902))
* **assets:** report missing files as AssetNotFound, and take binary bytes without a copy ([604cb5a](https://github.com/jefersondaniel/retro-game-engine/commit/604cb5acedc39d5bbd6dc6ae813b3e3c6c277f73))
* **host:** let a game keep the screen on ([af0e0a3](https://github.com/jefersondaniel/retro-game-engine/commit/af0e0a370ef7292223a14cb4201ba2d8c41df990)), closes [#30](https://github.com/jefersondaniel/retro-game-engine/issues/30)
* **renderer:** cap the offscreen image at the output, add a present filter ([288abde](https://github.com/jefersondaniel/retro-game-engine/commit/288abde864774f04da90de6e4c1ef019e1d4058b))
* **renderer:** fade and tint a whole layer without rebuilding it ([b65a91e](https://github.com/jefersondaniel/retro-game-engine/commit/b65a91ed55e2f784c7609946da9472ae645ccf6a))
* **renderer:** give images their own texture and add explicit atlases ([2ba9441](https://github.com/jefersondaniel/retro-game-engine/commit/2ba9441bfba72af4fb0bbfec695060ce717d9ed3))
* **renderer:** hide items and layers, and edit mesh vertices in place ([fa53394](https://github.com/jefersondaniel/retro-game-engine/commit/fa53394f19b3684a47ef909ea2a9319a4daf2200))


### Bug Fixes

* **assets:** report the stored case from probe on every filesystem ([#49](https://github.com/jefersondaniel/retro-game-engine/issues/49)) ([e7c62ab](https://github.com/jefersondaniel/retro-game-engine/commit/e7c62ab236de3fc1aa9843e0cbe552fd24f91002))
* **audio:** play damaged MP3 files that common players accept ([#22](https://github.com/jefersondaniel/retro-game-engine/issues/22)) ([499ccc7](https://github.com/jefersondaniel/retro-game-engine/commit/499ccc7c39b24ceeda2071c9260533387aee4e9c))
* **ci:** follow geometry buffers in the native resource cleanup check ([cf93750](https://github.com/jefersondaniel/retro-game-engine/commit/cf937503802a479d2756d0cc4d1b72d740601d2d))
* **ci:** match the split output scale call and report every source check ([#48](https://github.com/jefersondaniel/retro-game-engine/issues/48)) ([b86c7aa](https://github.com/jefersondaniel/retro-game-engine/commit/b86c7aac4e0082f73a1f291c11f68c0175d5eec3)), closes [#44](https://github.com/jefersondaniel/retro-game-engine/issues/44)
* **gl:** upload a texture first drawn in the frame that frees another ([c3c9252](https://github.com/jefersondaniel/retro-game-engine/commit/c3c925268412633fc52ba10c61fe5654c04cc519))
* **ios:** restore iOS builds and run device builds with build_app.sh --run ([#20](https://github.com/jefersondaniel/retro-game-engine/issues/20)) ([2b60976](https://github.com/jefersondaniel/retro-game-engine/commit/2b60976a0406f7ed2a2d8a74634cf834db561ece))
* **native:** resize the surface when a window size is applied at once ([89b7a7c](https://github.com/jefersondaniel/retro-game-engine/commit/89b7a7c117ecfc36af07aa6e4a82ac0baaf37b48))
* **native:** stop spinning a core while the platform withholds redraws ([e96377c](https://github.com/jefersondaniel/retro-game-engine/commit/e96377ce05b2e1693b072c5e326cc7316e75f81b))


### Performance

* **renderer:** cull items that cannot show at extraction ([5778f7f](https://github.com/jefersondaniel/retro-game-engine/commit/5778f7fee641e685037a69bc61771ac7c40b2e73))
* **renderer:** give each layer run GPU buffers of its own ([a537da3](https://github.com/jefersondaniel/retro-game-engine/commit/a537da304b1c24e53576453f9acc0e9b40052d0e))
* **renderer:** keep draw order per layer ([44714c3](https://github.com/jefersondaniel/retro-game-engine/commit/44714c331c9afe1ea07bc99d9e3ca500bdcdb237)), closes [#40](https://github.com/jefersondaniel/retro-game-engine/issues/40)
* **renderer:** re-sort the draw order only when a depth changes ([d026f1a](https://github.com/jefersondaniel/retro-game-engine/commit/d026f1a3a23e47cf9ad6b6a6d273f25d6780d0a4))
* **renderer:** rebuild large layers for less and prepare glyphs on change ([0c501c0](https://github.com/jefersondaniel/retro-game-engine/commit/0c501c0472890f1613340b75b7251b0db375fcc5))
* **renderer:** rebuild only the layers a resource change affects ([95be0cc](https://github.com/jefersondaniel/retro-game-engine/commit/95be0ccb7010c24e0a99a19795d25ed3b6d1e52a))
* **renderer:** reuse unchanged layers and move layers on the GPU ([538f98f](https://github.com/jefersondaniel/retro-game-engine/commit/538f98f64d57b6105252baf843c57508240bf02b))
* **renderer:** upload only the changed parts of textures that change in place ([94b1a87](https://github.com/jefersondaniel/retro-game-engine/commit/94b1a87034ebdd948742fe018fecb6ce6320b6fa))


### Documentation

* **spec:** add reference notes on mobile GPUs and ARM CPUs ([a99659c](https://github.com/jefersondaniel/retro-game-engine/commit/a99659c49cf4c8cf2c75405fc47de359dcd08dee))
* **spec:** correct draw order capacity figures and explain the heap growth ([84185f5](https://github.com/jefersondaniel/retro-game-engine/commit/84185f5d4e05bb01f564ee7b5c6e6fa87142652a))
* **spec:** state the no-GPU capacity figure as measured ([4edefc4](https://github.com/jefersondaniel/retro-game-engine/commit/4edefc4e73aa46396e7d1362d4fa07e89df116ba))
* teach newcomers what their choices cost, with a scrolling-level tutorial ([6f8ee6b](https://github.com/jefersondaniel/retro-game-engine/commit/6f8ee6b6595beca27923db37d4cd74731902f5bf))


### Refactoring

* **core:** rename Transform2D::shear to skew ([88a6567](https://github.com/jefersondaniel/retro-game-engine/commit/88a6567481aa805f307b067cb5222d3045e1e95e))

## [0.3.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.2.0...v0.3.0) (2026-10-31)


### ⚠ BREAKING CHANGES

* `SampledInputs::text` and `TextInputSnapshot` no longer exist, and `GameConfig` has a new `texture_budget` field.

### Features

* let games set texture budgets and report silent limits ([#19](https://github.com/jefersondaniel/retro-game-engine/issues/19)) ([9fe5d99](https://github.com/jefersondaniel/retro-game-engine/commit/9fe5d99ae89c686302913c6a66c46874d1e8254c))
* **renderer:** warn about oversized mesh images and add explicit shrinking ([#18](https://github.com/jefersondaniel/retro-game-engine/issues/18)) ([9c97f26](https://github.com/jefersondaniel/retro-game-engine/commit/9c97f26a7fa93d13297b414e7ecf44b9461ef8bb))


### Documentation

* rewrite the docs for readers new to the engine ([#16](https://github.com/jefersondaniel/retro-game-engine/issues/16)) ([e34df64](https://github.com/jefersondaniel/retro-game-engine/commit/e34df64ce810a6cff0bd1cfa1737de504fedd774))

## [0.2.0](https://github.com/jefersondaniel/retro-game-engine/compare/v0.1.0...v0.2.0) (2026-10-31)


### ⚠ BREAKING CHANGES

* many game-facing APIs changed shape (blend modes, color transform order, input events and bindings, loop region accessors, FrameContext and GameConfig fields, asset path rules). The engine has no users yet, so there is no migration path; the guide and docs describe the new API.

### Features

* **android:** run apps from Android 5.1 (API 22), with OpenSL ES audio ([#14](https://github.com/jefersondaniel/retro-game-engine/issues/14)) ([40be4a4](https://github.com/jefersondaniel/retro-game-engine/commit/40be4a4169cdae990008621269174bf23bf4a481))
* close renderer, audio, input, host, and asset gaps for content-heavy 2D games ([631be36](https://github.com/jefersondaniel/retro-game-engine/commit/631be3626fafcf1c9051e708a34db79002e80e8c))


### Bug Fixes

* **ci:** deploy the docs with Wrangler 4 and republish tags from main ([e33aa76](https://github.com/jefersondaniel/retro-game-engine/commit/e33aa768c9314778f315f32d97545c9842095b5e))

## 0.1.0 (2026-10-30)

### Features

* **android:** run apps full screen in sticky immersive mode ([bd567da](https://github.com/jefersondaniel/retro-game-engine/commit/bd567da74eae48eaabb276c0326459b12d7fc94a))
* **android:** run games as NativeActivity apps through engine-native ([7cde391](https://github.com/jefersondaniel/retro-game-engine/commit/7cde391ff5ca8d531bb9c43c0c48447fb683735c))
* bootstrap a portable 2D Rust engine with native and wasm runtimes ([#1](https://github.com/jefersondaniel/retro-game-engine/issues/1)) ([f70bf05](https://github.com/jefersondaniel/retro-game-engine/commit/f70bf054669e6d822c5f31a16e387d17a56be35a))
* **libretro:** add portable frontend runtime ([#2](https://github.com/jefersondaniel/retro-game-engine/issues/2)) ([2fb195f](https://github.com/jefersondaniel/retro-game-engine/commit/2fb195f412440b9319060791eca7b1163c30ee11))
* **renderer:** pace texture uploads with a per-frame budget ([a9922e4](https://github.com/jefersondaniel/retro-game-engine/commit/a9922e4620df5dea45fcc34222f5d2221358fe4c))
* run games on macOS and iOS ([#7](https://github.com/jefersondaniel/retro-game-engine/issues/7)) ([d7aa202](https://github.com/jefersondaniel/retro-game-engine/commit/d7aa202ffe2a836ed56f24e57975fc654f0adf5e))
* **storage:** add pluggable persistent game storage ([fab75a5](https://github.com/jefersondaniel/retro-game-engine/commit/fab75a5492eff4fb06485609ff6b8b19262aab75))
* verify Windows builds under Wine and on CI ([#8](https://github.com/jefersondaniel/retro-game-engine/issues/8)) ([5face2f](https://github.com/jefersondaniel/retro-game-engine/commit/5face2fd1959cb236c5e603c4c2490cfe0042b52))
* **wasm:** recover from real WebGL context loss ([c4e56f5](https://github.com/jefersondaniel/retro-game-engine/commit/c4e56f56a2ea5c771e0ef3329985ab61f0a72dd9))
* **workers:** add message-passing background workers on every host ([58f3975](https://github.com/jefersondaniel/retro-game-engine/commit/58f3975d82a5f5a0ba8b6b70fe1b4fb696b583ef))


### Bug Fixes

* **docs:** point worker reference links at generated API anchors ([7fd775a](https://github.com/jefersondaniel/retro-game-engine/commit/7fd775af2efe2c425e7069cbee2c534cf0b736d9))


### Performance

* **wasm:** spread asset decoding across frames with a time budget ([9e89585](https://github.com/jefersondaniel/retro-game-engine/commit/9e8958581d2f0576d833f69914a058845f128fcf))


### Documentation

* **adr:** clarify where heavy work runs in ADR 0005 ([afffcc0](https://github.com/jefersondaniel/retro-game-engine/commit/afffcc00bcc682e36d3d8b089d2f5f5d91fb2b45))
* **examples:** add a background-worker physics example ([21b5133](https://github.com/jefersondaniel/retro-game-engine/commit/21b5133ef657148270bb585cb390bcbbb1f07aad))
* make Android a first-class host in docs, examples, and specs ([97c52ee](https://github.com/jefersondaniel/retro-game-engine/commit/97c52ee0d79fbb7ca4ee5dc11890f0153255237f))
* **spec:** drop references to an external review document ([dcc3d00](https://github.com/jefersondaniel/retro-game-engine/commit/dcc3d00757346c56ef48adf308436114e68cabff))
* **spec:** record engine gaps from the 2026-10-29 requirements review ([a45acfd](https://github.com/jefersondaniel/retro-game-engine/commit/a45acfd84024398f22aed6cc0aadb32b00e10a69))
* **spec:** record the Android app host and supersede the three-host rule ([d5551aa](https://github.com/jefersondaniel/retro-game-engine/commit/d5551aabca89c7115df176cd323ae88f21f5d1f6))
* **spec:** record v1 launch items in the backlog ([6e20b68](https://github.com/jefersondaniel/retro-game-engine/commit/6e20b68b312748f5786783e356e8b5f601349cd5))
* **spec:** refresh roadmap and backlog ([a0f3b85](https://github.com/jefersondaniel/retro-game-engine/commit/a0f3b85a8d2736c1c1751349bc7ce75ea245d775))
* **workflow:** commit and push completed changes by default ([4d531eb](https://github.com/jefersondaniel/retro-game-engine/commit/4d531eb5de239929ae323b2d99f565bda216d32a))
* **workflow:** drop direct-to-main exception for docs fixes ([c279049](https://github.com/jefersondaniel/retro-game-engine/commit/c279049c0efa4293a60b34e772bd46403f09ece8))
* **workflow:** keep local testing light and defer full runs to CI ([cc30db1](https://github.com/jefersondaniel/retro-game-engine/commit/cc30db133644ae1645639d031e8c5bdce34a4a9d))
* **workflow:** replace plans with ADRs and drop custom agents ([#3](https://github.com/jefersondaniel/retro-game-engine/issues/3)) ([b5bd5e1](https://github.com/jefersondaniel/retro-game-engine/commit/b5bd5e1b37ed2e70bc53edbdfe76226a0e4e981b))
* **workflow:** require conventional commits ([45e7352](https://github.com/jefersondaniel/retro-game-engine/commit/45e7352a557993c61c3b2ba072aa393a6879a8c3))
