# Changelog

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
