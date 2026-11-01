# Changelog

## [0.3.1](https://github.com/jefersondaniel/retro-game-engine/compare/v0.3.0...v0.3.1) (2026-11-01)


### Bug Fixes

* **ios:** restore iOS builds and run device builds with build_app.sh --run ([#20](https://github.com/jefersondaniel/retro-game-engine/issues/20)) ([2b60976](https://github.com/jefersondaniel/retro-game-engine/commit/2b60976a0406f7ed2a2d8a74634cf834db561ece))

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
