+++
title = "Construct reference"
template = "index.html"
[extra]
generated_by = "docs-generator"
+++

Look up a game type [by subsystem](#by-subsystem) or [by name](#alphabetical-index).
For a walkthrough, [find a task](@/concepts/_index.md).

## Common operations

| I want to… | Start here |
| --- | --- |
| Run game logic each frame | [Game::frame](@/reference/game.md#api-engine-3a-3aGame-3a-3aframe) receives a [FrameContext](@/reference/frame-context.md) with input, timing and drawing tools. |
| Load a picture | [Assets::load_image](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fimage) gives you an image to draw. |
| Fit the picture to the screen | [ViewportConfig](@/reference/viewport-config.md) sets the game size and [Projection](@/reference/projection.md) controls the fit. |
| Play a sound | [Audio::play](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplay) starts playback. |
| Save progress | [Storage::set](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aset) changes a value. Check [flush_status](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aflush-5fstatus) after requesting a flush. |

## Separate crates and host interfaces

These crates have their own imports.

<!-- x-release-please-start-version -->

- [Networking guide](@/advanced/networked-games.md) · [`rge-net` API](https://docs.rs/rge-net/0.15.0/engine_net/)
- [Vita guide](@/advanced/playstation-vita.md) · [`engine_vita::run` and `run_from` source](https://docs.rs/crate/rge-vita/0.15.0/source/src/lib.rs). The hosted API build targets Linux, where this crate is empty.

<!-- x-release-please-end -->

If you supply the game loop yourself, start with [writing a host](@/advanced/writing-a-host.md)
and the [host interfaces](#host-interfaces).

## By subsystem

### Audio

[`Audio`](@/reference/audio.md#api-engine-3a-3aAudio), [`AudioConfig`](@/reference/audio-config.md#api-engine-3a-3aAudioConfig), [`AudioGroupId`](@/reference/audio-group-id.md#api-engine-3a-3aAudioGroupId), [`DecodedPcm`](@/reference/decoded-pcm.md#api-engine-3a-3aDecodedPcm), [`LoopRegion`](@/reference/loop-region.md#api-engine-3a-3aLoopRegion), [`PcmStreamConfig`](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig), [`PlayParams`](@/reference/play-params.md#api-engine-3a-3aPlayParams), [`PlaybackHandle`](@/reference/playback-handle.md#api-engine-3a-3aPlaybackHandle), [`PlaybackStatus`](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus), [`Sound`](@/reference/sound.md#api-engine-3a-3aSound), [`SoundData`](@/reference/sound-data.md#api-engine-3a-3aSoundData), [`SoundPayload`](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload)

### Diagnostics

[`HandleKind`](@/reference/handle-kind.md#api-engine-3a-3aHandleKind), [`RenderPrimitiveStats`](@/reference/render-primitive-stats.md#api-engine-3a-3aRenderPrimitiveStats), [`RenderStats`](@/reference/render-stats.md#api-engine-3a-3aRenderStats), [`ResourceStatus`](@/reference/resource-status.md#api-engine-3a-3aResourceStatus), [`StaleHandle`](@/reference/stale-handle.md#api-engine-3a-3aStaleHandle), [`TextureBudget`](@/reference/texture-budget.md#api-engine-3a-3aTextureBudget)

### Draw state

[`BlendMode`](@/reference/blend-mode.md#api-engine-3a-3aBlendMode), [`BlendWeight`](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight), [`ClipRect`](@/reference/clip-rect.md#api-engine-3a-3aClipRect), [`Color`](@/reference/color.md#api-engine-3a-3aColor), [`ColorTransform`](@/reference/color-transform.md#api-engine-3a-3aColorTransform), [`GrayscaleWeights`](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights), [`ItemClip`](@/reference/item-clip.md#api-engine-3a-3aItemClip), [`LayerClip`](@/reference/layer-clip.md#api-engine-3a-3aLayerClip), [`LayerColor`](@/reference/layer-color.md#api-engine-3a-3aLayerColor), [`TextureFilter`](@/reference/texture-filter.md#api-engine-3a-3aTextureFilter)

### Geometry

[`MeshGeometry`](@/reference/mesh-geometry.md#api-engine-3a-3aMeshGeometry), [`MeshInit`](@/reference/mesh-init.md#api-engine-3a-3aMeshInit), [`MeshMutation`](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation), [`MeshSource`](@/reference/mesh-source.md#api-engine-3a-3aMeshSource), [`MeshVertex`](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex), [`MeshWrap`](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap), [`TextureWrap`](@/reference/texture-wrap.md#api-engine-3a-3aTextureWrap), [`Transform2D`](@/reference/transform2-d.md#api-engine-3a-3aTransform2D)

### Images

[`AlphaMode`](@/reference/alpha-mode.md#api-engine-3a-3aAlphaMode), [`Atlas`](@/reference/atlas.md#api-engine-3a-3aAtlas), [`AtlasAdmission`](@/reference/atlas.md#api-engine-3a-3aAtlasAdmission), [`AtlasConfig`](@/reference/atlas.md#api-engine-3a-3aAtlasConfig), [`AtlasMemory`](@/reference/atlas.md#api-engine-3a-3aAtlasMemory), [`AtlasPageId`](@/reference/atlas.md#api-engine-3a-3aAtlasPageId), [`AtlasPageMemory`](@/reference/atlas.md#api-engine-3a-3aAtlasPageMemory), [`Image`](@/reference/image.md#api-engine-3a-3aImage), [`ImageData`](@/reference/image-data.md#api-engine-3a-3aImageData), [`IndexedImage`](@/reference/indexed-image.md#api-engine-3a-3aIndexedImage), [`IndexedImageData`](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData), [`IndexedImageView`](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView), [`MaskPolicy`](@/reference/mask-policy.md#api-engine-3a-3aMaskPolicy), [`Palette`](@/reference/palette.md#api-engine-3a-3aPalette), [`PaletteMemory`](@/reference/palette.md#api-engine-3a-3aPaletteMemory), [`PaletteVariant`](@/reference/palette-variant.md#api-engine-3a-3aPaletteVariant), [`ShrinkFilter`](@/reference/shrink-filter.md#api-engine-3a-3aShrinkFilter)

### Input

[`ActionBinding`](@/reference/action-binding.md#api-engine-3a-3aActionBinding), [`ActionInputSnapshot`](@/reference/action-input-snapshot.md#api-engine-3a-3aActionInputSnapshot), [`ButtonState`](@/reference/button-state.md#api-engine-3a-3aButtonState), [`ControlEvent`](@/reference/input-event.md#api-engine-3a-3aControlEvent), [`ControlEventKind`](@/reference/input-event.md#api-engine-3a-3aControlEventKind), [`ControllerAxis`](@/reference/controller-button.md#api-engine-3a-3aControllerAxis), [`ControllerButton`](@/reference/controller-button.md#api-engine-3a-3aControllerButton), [`ControllerSet`](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSet), [`ControllerSlot`](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSlot), [`ControllerSnapshot`](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot), [`DeviceEvent`](@/reference/input-event.md#api-engine-3a-3aDeviceEvent), [`DeviceEventKind`](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind), [`InputBindings`](@/reference/input-bindings.md#api-engine-3a-3aInputBindings), [`InputCapabilities`](@/reference/input-capabilities.md#api-engine-3a-3aInputCapabilities), [`InputConfig`](@/reference/input-config.md#api-engine-3a-3aInputConfig), [`KeyboardBinding`](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding), [`KeyboardKey`](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey), [`KeyboardSnapshot`](@/reference/keyboard-snapshot.md#api-engine-3a-3aKeyboardSnapshot), [`MAX_ACTIONS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fACTIONS), [`MAX_ACTION_BINDINGS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fACTION-5fBINDINGS), [`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS), [`MAX_INPUT_EVENTS`](@/reference/input-event.md#api-engine-3a-3aMAX-5fINPUT-5fEVENTS), [`MAX_KEYBOARD_BINDINGS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fKEYBOARD-5fBINDINGS), [`MAX_PLAYERS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fPLAYERS), [`MAX_RUMBLE_DURATION`](@/reference/rumble.md#api-engine-3a-3aMAX-5fRUMBLE-5fDURATION), [`PlayerButton`](@/reference/player-button.md#api-engine-3a-3aPlayerButton), [`PlayerId`](@/reference/player-id.md#api-engine-3a-3aPlayerId), [`PlayerInputSet`](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet), [`PlayerInputSnapshot`](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot), [`PointerButton`](@/reference/pointer-button.md#api-engine-3a-3aPointerButton), [`PointerInputSnapshot`](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot), [`PortableControl`](@/reference/portable-control.md#api-engine-3a-3aPortableControl), [`Rumble`](@/reference/rumble.md#api-engine-3a-3aRumble), [`RumbleEffect`](@/reference/rumble.md#api-engine-3a-3aRumbleEffect), [`SampledInputs`](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs), [`SystemButton`](@/reference/system-button.md#api-engine-3a-3aSystemButton), [`SystemInputSnapshot`](@/reference/system-input-snapshot.md#api-engine-3a-3aSystemInputSnapshot)

### Lifecycle

[`FrameContext`](@/reference/frame-context.md#api-engine-3a-3aFrameContext), [`FramePacing`](@/reference/frame-time.md#api-engine-3a-3aFramePacing), [`FrameStageSampling`](@/reference/host-effect.md#api-engine-3a-3aFrameStageSampling), [`FrameTime`](@/reference/frame-time.md#api-engine-3a-3aFrameTime), [`FullscreenPolicy`](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy), [`Game`](@/reference/game.md#api-engine-3a-3aGame), [`GameConfig`](@/reference/game-config.md#api-engine-3a-3aGameConfig), [`HostEffect`](@/reference/host-effect.md#api-engine-3a-3aHostEffect), [`Result`](@/reference/result.md#api-engine-3a-3aResult), [`UserContentImport`](@/reference/host-effect.md#api-engine-3a-3aUserContentImport), [`WebHeap`](@/reference/game-config.md#api-engine-3a-3aWebHeap), [`WindowIcon`](@/reference/game-config.md#api-engine-3a-3aWindowIcon), [`run`](@/reference/run.md#api-engine-3a-3arun)

### Loading

[`Asset`](@/reference/asset.md#api-engine-3a-3aAsset), [`AssetEntry`](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry), [`AssetEntryKind`](@/reference/asset-queries.md#api-engine-3a-3aAssetEntryKind), [`AssetListing`](@/reference/asset-queries.md#api-engine-3a-3aAssetListing), [`AssetLoadFailed`](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed), [`AssetNotFound`](@/reference/asset-not-found.md#api-engine-3a-3aAssetNotFound), [`AssetPath`](@/reference/asset-path.md#api-engine-3a-3aAssetPath), [`AssetPathCase`](@/reference/asset-path.md#api-engine-3a-3aAssetPathCase), [`AssetProbe`](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe), [`AssetRangePastEnd`](@/reference/asset-range-past-end.md#api-engine-3a-3aAssetRangePastEnd), [`AssetRead`](@/reference/asset-read.md#api-engine-3a-3aAssetRead), [`AssetReadiness`](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness), [`AssetSource`](@/reference/asset-source.md#api-engine-3a-3aAssetSource), [`AssetSourceUnavailable`](@/reference/asset-source-unavailable.md#api-engine-3a-3aAssetSourceUnavailable), [`Assets`](@/reference/assets.md#api-engine-3a-3aAssets), [`BinaryAsset`](@/reference/binary-asset.md#api-engine-3a-3aBinaryAsset), [`BinaryAssetData`](@/reference/binary-asset-data.md#api-engine-3a-3aBinaryAssetData), [`BinaryAssetMapped`](@/reference/binary-asset-mapped.md#api-engine-3a-3aBinaryAssetMapped), [`BinaryAssetTaken`](@/reference/binary-asset-taken.md#api-engine-3a-3aBinaryAssetTaken), [`BinaryRange`](@/reference/binary-range.md#api-engine-3a-3aBinaryRange), [`BoxedLoader`](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader), [`DuplicateLoaderRegistration`](@/reference/duplicate-loader-registration.md#api-engine-3a-3aDuplicateLoaderRegistration), [`FileBytes`](@/reference/file-bytes.md#api-engine-3a-3aFileBytes), [`Handle`](@/reference/handle.md#api-engine-3a-3aHandle), [`InvalidAssetPath`](@/reference/invalid-asset-path.md#api-engine-3a-3aInvalidAssetPath), [`LoadDeps`](@/reference/load-deps.md#api-engine-3a-3aLoadDeps), [`Loader`](@/reference/loader.md#api-engine-3a-3aLoader), [`MissingLoader`](@/reference/missing-loader.md#api-engine-3a-3aMissingLoader), [`ReadSeek`](@/reference/read-seek.md#api-engine-3a-3aReadSeek), [`StreamPayload`](@/reference/stream-payload.md#api-engine-3a-3aStreamPayload)

### Retained rendering

[`ItemId`](@/reference/item-id.md#api-engine-3a-3aItemId), [`LayerConfig`](@/reference/layer-config.md#api-engine-3a-3aLayerConfig), [`LayerId`](@/reference/layer-id.md#api-engine-3a-3aLayerId), [`Renderer`](@/reference/renderer.md#api-engine-3a-3aRenderer), [`SpriteInit`](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit), [`SpriteMutation`](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation), [`SpriteRegion`](@/reference/sprite-region.md#api-engine-3a-3aSpriteRegion), [`SpriteRegionRect`](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect), [`SpriteSheet`](@/reference/sprite-sheet.md#api-engine-3a-3aSpriteSheet), [`SpriteSource`](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource)

### Storage

[`FileStorage`](@/reference/storage-backend.md#api-engine-3a-3aFileStorage), [`MAX_STORAGE_KEY_LEN`](@/reference/storage-limits.md#api-engine-3a-3aMAX-5fSTORAGE-5fKEY-5fLEN), [`MAX_STORAGE_TOTAL_BYTES`](@/reference/storage-limits.md#api-engine-3a-3aMAX-5fSTORAGE-5fTOTAL-5fBYTES), [`MAX_STORAGE_VALUE_BYTES`](@/reference/storage-limits.md#api-engine-3a-3aMAX-5fSTORAGE-5fVALUE-5fBYTES), [`MemoryStorage`](@/reference/storage-backend.md#api-engine-3a-3aMemoryStorage), [`Storage`](@/reference/storage.md#api-engine-3a-3aStorage), [`StorageBackend`](@/reference/storage-backend.md#api-engine-3a-3aStorageBackend), [`StorageChange`](@/reference/storage-backend.md#api-engine-3a-3aStorageChange), [`StorageChanges`](@/reference/storage-backend.md#api-engine-3a-3aStorageChanges), [`StorageError`](@/reference/storage.md#api-engine-3a-3aStorageError), [`StorageFlush`](@/reference/storage.md#api-engine-3a-3aStorageFlush), [`StorageFlushStatus`](@/reference/storage.md#api-engine-3a-3aStorageFlushStatus), [`StorageId`](@/reference/storage-id.md#api-engine-3a-3aStorageId), [`StorageStatus`](@/reference/storage.md#api-engine-3a-3aStorageStatus), [`StoredEntries`](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries)

### Text

[`BitmapFontColorMode`](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode), [`BitmapFontData`](@/reference/bitmap-font-data.md#api-engine-3a-3aBitmapFontData), [`BitmapFontDataBuilder`](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder), [`BitmapFontMetrics`](@/reference/bitmap-font-metrics.md#api-engine-3a-3aBitmapFontMetrics), [`BitmapFontPageData`](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData), [`BitmapFontPageId`](@/reference/bitmap-font-page-id.md#api-engine-3a-3aBitmapFontPageId), [`BitmapGlyph`](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph), [`BitmapGlyphRect`](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect), [`DuplicateGlyphPolicy`](@/reference/duplicate-glyph-policy.md#api-engine-3a-3aDuplicateGlyphPolicy), [`Font`](@/reference/font.md#api-engine-3a-3aFont), [`FontMetrics`](@/reference/font-metrics.md#api-engine-3a-3aFontMetrics), [`FontSmoothing`](@/reference/font-smoothing.md#api-engine-3a-3aFontSmoothing), [`PaletteTextModulation`](@/reference/palette-text-modulation.md#api-engine-3a-3aPaletteTextModulation), [`TextAlign`](@/reference/text-align.md#api-engine-3a-3aTextAlign), [`TextInit`](@/reference/text-init.md#api-engine-3a-3aTextInit), [`TextMutation`](@/reference/text-mutation.md#api-engine-3a-3aTextMutation), [`TextOptions`](@/reference/text-options.md#api-engine-3a-3aTextOptions), [`TextSnap`](@/reference/text-snap.md#api-engine-3a-3aTextSnap), [`TtfFontData`](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData)

### Viewport

[`ClearMode`](@/reference/projection.md#api-engine-3a-3aClearMode), [`FrameImage`](@/reference/projection.md#api-engine-3a-3aFrameImage), [`InvalidLogicalViewport`](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport), [`PresentColor`](@/reference/projection.md#api-engine-3a-3aPresentColor), [`PresentFilter`](@/reference/projection.md#api-engine-3a-3aPresentFilter), [`Projection`](@/reference/projection.md#api-engine-3a-3aProjection), [`RenderResolution`](@/reference/projection.md#api-engine-3a-3aRenderResolution), [`ViewportConfig`](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig)

### Workers

[`Job`](@/reference/job-pool.md#api-engine-3a-3aJob), [`JobId`](@/reference/job-pool.md#api-engine-3a-3aJobId), [`JobPool`](@/reference/job-pool.md#api-engine-3a-3aJobPool), [`MAX_WORKERS`](@/reference/worker-limits.md#api-engine-3a-3aMAX-5fWORKERS), [`Outbox`](@/reference/worker.md#api-engine-3a-3aOutbox), [`WORKER_MAILBOX_CAPACITY`](@/reference/worker-limits.md#api-engine-3a-3aWORKER-5fMAILBOX-5fCAPACITY), [`Worker`](@/reference/worker.md#api-engine-3a-3aWorker), [`WorkerError`](@/reference/worker-handle.md#api-engine-3a-3aWorkerError), [`WorkerHandle`](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle), [`WorkerMessage`](@/reference/worker.md#api-engine-3a-3aWorkerMessage), [`WorkerRegistry`](@/reference/workers.md#api-engine-3a-3aWorkerRegistry), [`WorkerStatus`](@/reference/worker-handle.md#api-engine-3a-3aWorkerStatus), [`Workers`](@/reference/workers.md#api-engine-3a-3aWorkers)

## Alphabetical index

Open a member list to find a field, method or variant. On the type's page, follow its name in the table for the full signature.

- [`engine::ActionBinding`](@/reference/action-binding.md#api-engine-3a-3aActionBinding)

  <details>
  <summary>engine::ActionBinding · 6 members</summary>

  [field::action](@/reference/action-binding.md#api-engine-3a-3aActionBinding-3a-3afield-3a-3aaction), [field::control](@/reference/action-binding.md#api-engine-3a-3aActionBinding-3a-3afield-3a-3acontrol), [new](@/reference/action-binding.md#api-engine-3a-3aActionBinding-3a-3anew), [player](@/reference/action-binding.md#api-engine-3a-3aActionBinding-3a-3aplayer), [pointer](@/reference/action-binding.md#api-engine-3a-3aActionBinding-3a-3apointer), [system](@/reference/action-binding.md#api-engine-3a-3aActionBinding-3a-3asystem)

  </details>

- [`engine::ActionInputSnapshot`](@/reference/action-input-snapshot.md#api-engine-3a-3aActionInputSnapshot): [action](@/reference/action-input-snapshot.md#api-engine-3a-3aActionInputSnapshot-3a-3aaction)
- [`engine::AlphaMode`](@/reference/alpha-mode.md#api-engine-3a-3aAlphaMode): [Premultiplied](@/reference/alpha-mode.md#api-engine-3a-3aAlphaMode-3a-3aPremultiplied), [Straight](@/reference/alpha-mode.md#api-engine-3a-3aAlphaMode-3a-3aStraight)
- [`engine::Asset`](@/reference/asset.md#api-engine-3a-3aAsset)
- [`engine::AssetEntry`](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry)

  <details>
  <summary>engine::AssetEntry · 7 members</summary>

  [directory](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3adirectory), [field::kind](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3afield-3a-3akind), [field::name](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3afield-3a-3aname), [field::size](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3afield-3a-3asize), [file](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3afile), [is_directory](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3ais-5fdirectory), [is_file](@/reference/asset-queries.md#api-engine-3a-3aAssetEntry-3a-3ais-5ffile)

  </details>

- [`engine::AssetEntryKind`](@/reference/asset-queries.md#api-engine-3a-3aAssetEntryKind): [Directory](@/reference/asset-queries.md#api-engine-3a-3aAssetEntryKind-3a-3aDirectory), [File](@/reference/asset-queries.md#api-engine-3a-3aAssetEntryKind-3a-3aFile)
- [`engine::AssetListing`](@/reference/asset-queries.md#api-engine-3a-3aAssetListing): [directories](@/reference/asset-queries.md#api-engine-3a-3aAssetListing-3a-3adirectories), [entries](@/reference/asset-queries.md#api-engine-3a-3aAssetListing-3a-3aentries), [files](@/reference/asset-queries.md#api-engine-3a-3aAssetListing-3a-3afiles), [new](@/reference/asset-queries.md#api-engine-3a-3aAssetListing-3a-3anew)
- [`engine::AssetLoadFailed`](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed)

  <details>
  <summary>engine::AssetLoadFailed · 7 members</summary>

  [field::asset_type_name](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aasset-5ftype-5fname), [field::id](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aid), [field::kind](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3akind), [field::loader_name](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aloader-5fname), [field::path](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3apath), [field::route](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aroute), [field::source](@/reference/asset-load-failed.md#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3asource)

  </details>

- [`engine::AssetNotFound`](@/reference/asset-not-found.md#api-engine-3a-3aAssetNotFound): [field::path](@/reference/asset-not-found.md#api-engine-3a-3aAssetNotFound-3a-3afield-3a-3apath), [hint](@/reference/asset-not-found.md#api-engine-3a-3aAssetNotFound-3a-3ahint), [new](@/reference/asset-not-found.md#api-engine-3a-3aAssetNotFound-3a-3anew)
- [`engine::AssetPath`](@/reference/asset-path.md#api-engine-3a-3aAssetPath)

  <details>
  <summary>engine::AssetPath · 6 members</summary>

  [Relative](@/reference/asset-path.md#api-engine-3a-3aAssetPath-3a-3aRelative), [Relative::field::0](@/reference/asset-path.md#api-engine-3a-3aAssetPath-3a-3aRelative-3a-3afield-3a-3a0), [Root](@/reference/asset-path.md#api-engine-3a-3aAssetPath-3a-3aRoot), [Root::field::0](@/reference/asset-path.md#api-engine-3a-3aAssetPath-3a-3aRoot-3a-3afield-3a-3a0), [relative](@/reference/asset-path.md#api-engine-3a-3aAssetPath-3a-3arelative), [root](@/reference/asset-path.md#api-engine-3a-3aAssetPath-3a-3aroot)

  </details>

- [`engine::AssetPathCase`](@/reference/asset-path.md#api-engine-3a-3aAssetPathCase): [Exact](@/reference/asset-path.md#api-engine-3a-3aAssetPathCase-3a-3aExact), [Insensitive](@/reference/asset-path.md#api-engine-3a-3aAssetPathCase-3a-3aInsensitive)
- [`engine::AssetProbe`](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe)

  <details>
  <summary>engine::AssetProbe · 6 members</summary>

  [entry](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe-3a-3aentry), [exists](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe-3a-3aexists), [is_directory](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe-3a-3ais-5fdirectory), [is_file](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe-3a-3ais-5ffile), [new](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe-3a-3anew), [size](@/reference/asset-queries.md#api-engine-3a-3aAssetProbe-3a-3asize)

  </details>

- [`engine::AssetRangePastEnd`](@/reference/asset-range-past-end.md#api-engine-3a-3aAssetRangePastEnd): [field::file_length](@/reference/asset-range-past-end.md#api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3afile-5flength), [field::path](@/reference/asset-range-past-end.md#api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3apath), [field::range](@/reference/asset-range-past-end.md#api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3arange)
- [`engine::AssetRead`](@/reference/asset-read.md#api-engine-3a-3aAssetRead)
- [`engine::AssetReadiness`](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness): [Failed](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness-3a-3aFailed), [Failed::field::0](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness-3a-3aFailed-3a-3afield-3a-3a0), [Loading](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness-3a-3aLoading), [Ready](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness-3a-3aReady), [Ready::field::0](@/reference/asset-readiness.md#api-engine-3a-3aAssetReadiness-3a-3aReady-3a-3afield-3a-3a0)
- [`engine::AssetSource`](@/reference/asset-source.md#api-engine-3a-3aAssetSource): [list](@/reference/asset-source.md#api-engine-3a-3aAssetSource-3a-3alist), [probe](@/reference/asset-source.md#api-engine-3a-3aAssetSource-3a-3aprobe), [read](@/reference/asset-source.md#api-engine-3a-3aAssetSource-3a-3aread), [read_mapped](@/reference/asset-source.md#api-engine-3a-3aAssetSource-3a-3aread-5fmapped), [read_range](@/reference/asset-source.md#api-engine-3a-3aAssetSource-3a-3aread-5frange)
- [`engine::AssetSourceUnavailable`](@/reference/asset-source-unavailable.md#api-engine-3a-3aAssetSourceUnavailable): [field::path](@/reference/asset-source-unavailable.md#api-engine-3a-3aAssetSourceUnavailable-3a-3afield-3a-3apath), [field::source_name](@/reference/asset-source-unavailable.md#api-engine-3a-3aAssetSourceUnavailable-3a-3afield-3a-3asource-5fname)
- [`engine::Assets`](@/reference/assets.md#api-engine-3a-3aAssets)

  <details>
  <summary>engine::Assets · 31 members</summary>

  [binary_error](@/reference/assets.md#api-engine-3a-3aAssets-3a-3abinary-5ferror), [binary_status](@/reference/assets.md#api-engine-3a-3aAssets-3a-3abinary-5fstatus), [error](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aerror), [get](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aget), [list](@/reference/assets.md#api-engine-3a-3aAssets-3a-3alist), [load](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload), [load_audio](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5faudio), [load_binary](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary), [load_binary_mapped](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5fmapped), [load_binary_range](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5frange), [load_image](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fimage), [load_image_in](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fimage-5fin), [load_optional](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional), [load_optional_binary](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary), [load_optional_binary_mapped](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary-5fmapped), [load_optional_binary_range](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5foptional-5fbinary-5frange), [load_ttf](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fttf), [mount](@/reference/assets.md#api-engine-3a-3aAssets-3a-3amount), [path_case](@/reference/assets.md#api-engine-3a-3aAssets-3a-3apath-5fcase), [probe](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aprobe), [readiness](@/reference/assets.md#api-engine-3a-3aAssets-3a-3areadiness), [register_boxed](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aregister-5fboxed), [register_loader](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aregister-5floader), [status](@/reference/assets.md#api-engine-3a-3aAssets-3a-3astatus), [take_binary](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary), [take_binary_mapped](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped), [take_binary_range](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5frange), [unload](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aunload), [unload_binary](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aunload-5fbinary), [unmount](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aunmount), [user_content_revision](@/reference/assets.md#api-engine-3a-3aAssets-3a-3auser-5fcontent-5frevision)

  </details>

- [`engine::Atlas`](@/reference/atlas.md#api-engine-3a-3aAtlas): [debug_id](@/reference/atlas.md#api-engine-3a-3aAtlas-3a-3adebug-5fid)
- [`engine::AtlasAdmission`](@/reference/atlas.md#api-engine-3a-3aAtlasAdmission): [Created](@/reference/atlas.md#api-engine-3a-3aAtlasAdmission-3a-3aCreated), [Created::field::0](@/reference/atlas.md#api-engine-3a-3aAtlasAdmission-3a-3aCreated-3a-3afield-3a-3a0), [Full](@/reference/atlas.md#api-engine-3a-3aAtlasAdmission-3a-3aFull), [Full::field::0](@/reference/atlas.md#api-engine-3a-3aAtlasAdmission-3a-3aFull-3a-3afield-3a-3a0)
- [`engine::AtlasConfig`](@/reference/atlas.md#api-engine-3a-3aAtlasConfig): [DEFAULT_PAGE_SIZE](@/reference/atlas.md#api-engine-3a-3aAtlasConfig-3a-3aDEFAULT-5fPAGE-5fSIZE), [SMALLEST_PAGE_SIZE](@/reference/atlas.md#api-engine-3a-3aAtlasConfig-3a-3aSMALLEST-5fPAGE-5fSIZE), [field::page_size](@/reference/atlas.md#api-engine-3a-3aAtlasConfig-3a-3afield-3a-3apage-5fsize)
- [`engine::AtlasMemory`](@/reference/atlas.md#api-engine-3a-3aAtlasMemory): [field::cell_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3acell-5fbytes), [field::idle_free_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3aidle-5ffree-5fbytes), [field::page_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3apage-5fbytes), [field::standalone_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3astandalone-5fbytes), [total_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasMemory-3a-3atotal-5fbytes)
- [`engine::AtlasPageId`](@/reference/atlas.md#api-engine-3a-3aAtlasPageId)
- [`engine::AtlasPageMemory`](@/reference/atlas.md#api-engine-3a-3aAtlasPageMemory): [field::cell_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasPageMemory-3a-3afield-3a-3acell-5fbytes), [field::images](@/reference/atlas.md#api-engine-3a-3aAtlasPageMemory-3a-3afield-3a-3aimages), [field::page](@/reference/atlas.md#api-engine-3a-3aAtlasPageMemory-3a-3afield-3a-3apage), [field::page_bytes](@/reference/atlas.md#api-engine-3a-3aAtlasPageMemory-3a-3afield-3a-3apage-5fbytes)
- [`engine::Audio`](@/reference/audio.md#api-engine-3a-3aAudio)

  <details>
  <summary>engine::Audio · 21 members</summary>

  [config](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aconfig), [create_group](@/reference/audio.md#api-engine-3a-3aAudio-3a-3acreate-5fgroup), [create_pcm_stream](@/reference/audio.md#api-engine-3a-3aAudio-3a-3acreate-5fpcm-5fstream), [create_sound](@/reference/audio.md#api-engine-3a-3aAudio-3a-3acreate-5fsound), [destroy_group](@/reference/audio.md#api-engine-3a-3aAudio-3a-3adestroy-5fgroup), [group_volume](@/reference/audio.md#api-engine-3a-3aAudio-3a-3agroup-5fvolume), [is_unlocked](@/reference/audio.md#api-engine-3a-3aAudio-3a-3ais-5funlocked), [pause](@/reference/audio.md#api-engine-3a-3aAudio-3a-3apause), [pcm_stream_free_frames](@/reference/audio.md#api-engine-3a-3aAudio-3a-3apcm-5fstream-5ffree-5fframes), [play](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplay), [playback_status](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplayback-5fstatus), [push_pcm](@/reference/audio.md#api-engine-3a-3aAudio-3a-3apush-5fpcm), [resume](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aresume), [set_group_volume](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aset-5fgroup-5fvolume), [set_params](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aset-5fparams), [sound_error](@/reference/audio.md#api-engine-3a-3aAudio-3a-3asound-5ferror), [sound_status](@/reference/audio.md#api-engine-3a-3aAudio-3a-3asound-5fstatus), [stop](@/reference/audio.md#api-engine-3a-3aAudio-3a-3astop), [stop_all](@/reference/audio.md#api-engine-3a-3aAudio-3a-3astop-5fall), [stop_group](@/reference/audio.md#api-engine-3a-3aAudio-3a-3astop-5fgroup), [unload_sound](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aunload-5fsound)

  </details>

- [`engine::AudioConfig`](@/reference/audio-config.md#api-engine-3a-3aAudioConfig): [field::channels](@/reference/audio-config.md#api-engine-3a-3aAudioConfig-3a-3afield-3a-3achannels), [field::sample_rate](@/reference/audio-config.md#api-engine-3a-3aAudioConfig-3a-3afield-3a-3asample-5frate)
- [`engine::AudioGroupId`](@/reference/audio-group-id.md#api-engine-3a-3aAudioGroupId): [raw](@/reference/audio-group-id.md#api-engine-3a-3aAudioGroupId-3a-3araw)
- [`engine::BinaryAsset`](@/reference/binary-asset.md#api-engine-3a-3aBinaryAsset): [debug_id](@/reference/binary-asset.md#api-engine-3a-3aBinaryAsset-3a-3adebug-5fid)
- [`engine::BinaryAssetData`](@/reference/binary-asset-data.md#api-engine-3a-3aBinaryAssetData): [new](@/reference/binary-asset-data.md#api-engine-3a-3aBinaryAssetData-3a-3anew)
- [`engine::BinaryAssetMapped`](@/reference/binary-asset-mapped.md#api-engine-3a-3aBinaryAssetMapped)
- [`engine::BinaryAssetTaken`](@/reference/binary-asset-taken.md#api-engine-3a-3aBinaryAssetTaken)
- [`engine::BinaryRange`](@/reference/binary-range.md#api-engine-3a-3aBinaryRange)

  <details>
  <summary>engine::BinaryRange · 9 members</summary>

  [field::bytes](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3afield-3a-3abytes), [field::file_length](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3afield-3a-3afile-5flength), [field::start](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3afield-3a-3astart), [from_slice](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3afrom-5fslice), [get](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3aget), [is_whole_file](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3ais-5fwhole-5ffile), [new](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3anew), [whole_file](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3awhole-5ffile), [with_file_length](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3awith-5ffile-5flength)

  </details>

- [`engine::BitmapFontColorMode`](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode)

  <details>
  <summary>engine::BitmapFontColorMode · 7 members</summary>

  [PaletteLookup](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3aPaletteLookup), [PaletteLookup::field::mask](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3aPaletteLookup-3a-3afield-3a-3amask), [PreservePalette](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette), [PreservePalette::field::mask](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette-3a-3afield-3a-3amask), [PreservePalette::field::modulation](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette-3a-3afield-3a-3amodulation), [palette_lookup](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3apalette-5flookup), [preserve_palette](@/reference/bitmap-font-color-mode.md#api-engine-3a-3aBitmapFontColorMode-3a-3apreserve-5fpalette)

  </details>

- [`engine::BitmapFontData`](@/reference/bitmap-font-data.md#api-engine-3a-3aBitmapFontData): [builder](@/reference/bitmap-font-data.md#api-engine-3a-3aBitmapFontData-3a-3abuilder), [metrics](@/reference/bitmap-font-data.md#api-engine-3a-3aBitmapFontData-3a-3ametrics), [native_glyph_height_px](@/reference/bitmap-font-data.md#api-engine-3a-3aBitmapFontData-3a-3anative-5fglyph-5fheight-5fpx)
- [`engine::BitmapFontDataBuilder`](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder)

  <details>
  <summary>engine::BitmapFontDataBuilder · 6 members</summary>

  [build](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder-3a-3abuild), [default_advance_px](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder-3a-3adefault-5fadvance-5fpx), [duplicate_glyphs](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder-3a-3aduplicate-5fglyphs), [glyph](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder-3a-3aglyph), [page](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder-3a-3apage), [space_advance_px](@/reference/bitmap-font-data-builder.md#api-engine-3a-3aBitmapFontDataBuilder-3a-3aspace-5fadvance-5fpx)

  </details>

- [`engine::BitmapFontMetrics`](@/reference/bitmap-font-metrics.md#api-engine-3a-3aBitmapFontMetrics): [line_gap](@/reference/bitmap-font-metrics.md#api-engine-3a-3aBitmapFontMetrics-3a-3aline-5fgap), [line_gap_px](@/reference/bitmap-font-metrics.md#api-engine-3a-3aBitmapFontMetrics-3a-3aline-5fgap-5fpx), [native_glyph_height_px](@/reference/bitmap-font-metrics.md#api-engine-3a-3aBitmapFontMetrics-3a-3anative-5fglyph-5fheight-5fpx), [native_height_px](@/reference/bitmap-font-metrics.md#api-engine-3a-3aBitmapFontMetrics-3a-3anative-5fheight-5fpx)
- [`engine::BitmapFontPageData`](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData)

  <details>
  <summary>engine::BitmapFontPageData · 8 members</summary>

  [alpha_mode](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3aalpha-5fmode), [dimensions](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3adimensions), [id](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3aid), [indexed](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3aindexed), [indices](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3aindices), [premultiplied_rgba](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3apremultiplied-5frgba), [rgba](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3argba), [rgba_pixels](@/reference/bitmap-font-page-data.md#api-engine-3a-3aBitmapFontPageData-3a-3argba-5fpixels)

  </details>

- [`engine::BitmapFontPageId`](@/reference/bitmap-font-page-id.md#api-engine-3a-3aBitmapFontPageId): [new](@/reference/bitmap-font-page-id.md#api-engine-3a-3aBitmapFontPageId-3a-3anew), [raw](@/reference/bitmap-font-page-id.md#api-engine-3a-3aBitmapFontPageId-3a-3araw)
- [`engine::BitmapGlyph`](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph)

  <details>
  <summary>engine::BitmapGlyph · 6 members</summary>

  [advance_px](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph-3a-3aadvance-5fpx), [ch](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph-3a-3ach), [new](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph-3a-3anew), [offset_px](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph-3a-3aoffset-5fpx), [page](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph-3a-3apage), [source_rect](@/reference/bitmap-glyph.md#api-engine-3a-3aBitmapGlyph-3a-3asource-5frect)

  </details>

- [`engine::BitmapGlyphRect`](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect): [field::height](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3aheight), [field::width](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3awidth), [field::x](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3ax), [field::y](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3ay), [xywh](@/reference/bitmap-glyph-rect.md#api-engine-3a-3aBitmapGlyphRect-3a-3axywh)
- [`engine::BlendMode`](@/reference/blend-mode.md#api-engine-3a-3aBlendMode)

  <details>
  <summary>engine::BlendMode · 10 members</summary>

  [Add](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAdd), [Alpha](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlpha), [AlphaSrcDst](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst), [AlphaSrcDst::field::dst](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3adst), [AlphaSrcDst::field::src](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3asrc), [Multiply](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aMultiply), [None](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aNone), [Subtract](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aSubtract), [alpha_src_dst](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst), [alpha_src_dst_u8](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst-5fu8)

  </details>

- [`engine::BlendWeight`](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight): [ONE](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight-3a-3aONE), [ZERO](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight-3a-3aZERO), [from_u8](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight-3a-3afrom-5fu8), [get](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight-3a-3aget), [new](@/reference/blend-weight.md#api-engine-3a-3aBlendWeight-3a-3anew)
- [`engine::BoxedLoader`](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader): [extensions](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader-3a-3aextensions), [loader_name](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader-3a-3aloader-5fname), [new](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader-3a-3anew), [output_name](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader-3a-3aoutput-5fname), [output_type](@/reference/boxed-loader.md#api-engine-3a-3aBoxedLoader-3a-3aoutput-5ftype)
- [`engine::ButtonState`](@/reference/button-state.md#api-engine-3a-3aButtonState): [from_down_transition](@/reference/button-state.md#api-engine-3a-3aButtonState-3a-3afrom-5fdown-5ftransition), [is_down](@/reference/button-state.md#api-engine-3a-3aButtonState-3a-3ais-5fdown), [pressed](@/reference/button-state.md#api-engine-3a-3aButtonState-3a-3apressed), [released](@/reference/button-state.md#api-engine-3a-3aButtonState-3a-3areleased)
- [`engine::ClearMode`](@/reference/projection.md#api-engine-3a-3aClearMode): [Always](@/reference/projection.md#api-engine-3a-3aClearMode-3a-3aAlways), [Never](@/reference/projection.md#api-engine-3a-3aClearMode-3a-3aNever)
- [`engine::ClipRect`](@/reference/clip-rect.md#api-engine-3a-3aClipRect): [field::height](@/reference/clip-rect.md#api-engine-3a-3aClipRect-3a-3afield-3a-3aheight), [field::width](@/reference/clip-rect.md#api-engine-3a-3aClipRect-3a-3afield-3a-3awidth), [field::x](@/reference/clip-rect.md#api-engine-3a-3aClipRect-3a-3afield-3a-3ax), [field::y](@/reference/clip-rect.md#api-engine-3a-3aClipRect-3a-3afield-3a-3ay), [xywh](@/reference/clip-rect.md#api-engine-3a-3aClipRect-3a-3axywh)
- [`engine::Color`](@/reference/color.md#api-engine-3a-3aColor)

  <details>
  <summary>engine::Color · 9 members</summary>

  [BLACK](@/reference/color.md#api-engine-3a-3aColor-3a-3aBLACK), [WHITE](@/reference/color.md#api-engine-3a-3aColor-3a-3aWHITE), [field::a](@/reference/color.md#api-engine-3a-3aColor-3a-3afield-3a-3aa), [field::b](@/reference/color.md#api-engine-3a-3aColor-3a-3afield-3a-3ab), [field::g](@/reference/color.md#api-engine-3a-3aColor-3a-3afield-3a-3ag), [field::r](@/reference/color.md#api-engine-3a-3aColor-3a-3afield-3a-3ar), [modulate](@/reference/color.md#api-engine-3a-3aColor-3a-3amodulate), [rgb](@/reference/color.md#api-engine-3a-3aColor-3a-3argb), [rgba](@/reference/color.md#api-engine-3a-3aColor-3a-3argba)

  </details>

- [`engine::ColorTransform`](@/reference/color-transform.md#api-engine-3a-3aColorTransform)

  <details>
  <summary>engine::ColorTransform · 14 members</summary>

  [add](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3aadd), [add_color](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3aadd-5fcolor), [desaturate](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3adesaturate), [desaturate_amount](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3adesaturate-5famount), [flash](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3aflash), [grayscale](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3agrayscale), [grayscale_weights](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3agrayscale-5fweights), [identity](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3aidentity), [inverted](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3ainverted), [is_identity](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3ais-5fidentity), [is_inverted](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3ais-5finverted), [with_grayscale_weights](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3awith-5fgrayscale-5fweights), [with_invert](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3awith-5finvert), [without_invert](@/reference/color-transform.md#api-engine-3a-3aColorTransform-3a-3awithout-5finvert)

  </details>

- [`engine::ControlEvent`](@/reference/input-event.md#api-engine-3a-3aControlEvent): [field::kind](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3akind), [field::sequence](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3asequence), [field::time](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3atime)
- [`engine::ControlEventKind`](@/reference/input-event.md#api-engine-3a-3aControlEventKind)

  <details>
  <summary>engine::ControlEventKind · 7 members</summary>

  [Player](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aPlayer), [Player::field::button](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3abutton), [Player::field::down](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3adown), [Player::field::player](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3aplayer), [System](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aSystem), [System::field::button](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aSystem-3a-3afield-3a-3abutton), [System::field::down](@/reference/input-event.md#api-engine-3a-3aControlEventKind-3a-3aSystem-3a-3afield-3a-3adown)

  </details>

- [`engine::ControllerAxis`](@/reference/controller-button.md#api-engine-3a-3aControllerAxis)

  <details>
  <summary>engine::ControllerAxis · 7 members</summary>

  [ALL](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aALL), [COUNT](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aCOUNT), [LeftX](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aLeftX), [LeftY](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aLeftY), [RightX](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aRightX), [RightY](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aRightY), [index](@/reference/controller-button.md#api-engine-3a-3aControllerAxis-3a-3aindex)

  </details>

- [`engine::ControllerButton`](@/reference/controller-button.md#api-engine-3a-3aControllerButton)

  <details>
  <summary>engine::ControllerButton · 19 members</summary>

  [ALL](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aALL), [COUNT](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aCOUNT), [DpadDown](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aDpadDown), [DpadLeft](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aDpadLeft), [DpadRight](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aDpadRight), [DpadUp](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aDpadUp), [East](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aEast), [LeftShoulder](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aLeftShoulder), [LeftStick](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aLeftStick), [LeftTrigger](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aLeftTrigger), [North](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aNorth), [RightShoulder](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aRightShoulder), [RightStick](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aRightStick), [RightTrigger](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aRightTrigger), [Select](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aSelect), [South](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aSouth), [Start](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aStart), [West](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aWest), [index](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aindex)

  </details>

- [`engine::ControllerSet`](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSet): [connected](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSet-3a-3aconnected), [slot](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSet-3a-3aslot)
- [`engine::ControllerSlot`](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSlot): [from_index](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSlot-3a-3afrom-5findex), [index](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSlot-3a-3aindex)
- [`engine::ControllerSnapshot`](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot)

  <details>
  <summary>engine::ControllerSnapshot · 6 members</summary>

  [axis](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot-3a-3aaxis), [button](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot-3a-3abutton), [first_pressed](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot-3a-3afirst-5fpressed), [has_rumble](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot-3a-3ahas-5frumble), [is_connected](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot-3a-3ais-5fconnected), [name](@/reference/controller-snapshot.md#api-engine-3a-3aControllerSnapshot-3a-3aname)

  </details>

- [`engine::DecodedPcm`](@/reference/decoded-pcm.md#api-engine-3a-3aDecodedPcm): [field::channels](@/reference/decoded-pcm.md#api-engine-3a-3aDecodedPcm-3a-3afield-3a-3achannels), [field::sample_rate](@/reference/decoded-pcm.md#api-engine-3a-3aDecodedPcm-3a-3afield-3a-3asample-5frate), [field::samples](@/reference/decoded-pcm.md#api-engine-3a-3aDecodedPcm-3a-3afield-3a-3asamples), [new](@/reference/decoded-pcm.md#api-engine-3a-3aDecodedPcm-3a-3anew)
- [`engine::DeviceEvent`](@/reference/input-event.md#api-engine-3a-3aDeviceEvent): [field::kind](@/reference/input-event.md#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3akind), [field::sequence](@/reference/input-event.md#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3asequence), [field::time](@/reference/input-event.md#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3atime)
- [`engine::DeviceEventKind`](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind)

  <details>
  <summary>engine::DeviceEventKind · 10 members</summary>

  [ControllerButton](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton), [ControllerButton::field::button](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3abutton), [ControllerButton::field::down](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3adown), [ControllerButton::field::slot](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3aslot), [ControllerConnected](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected), [ControllerConnected::field::connected](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected-3a-3afield-3a-3aconnected), [ControllerConnected::field::slot](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected-3a-3afield-3a-3aslot), [Key](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aKey), [Key::field::down](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aKey-3a-3afield-3a-3adown), [Key::field::key](@/reference/input-event.md#api-engine-3a-3aDeviceEventKind-3a-3aKey-3a-3afield-3a-3akey)

  </details>

- [`engine::DuplicateGlyphPolicy`](@/reference/duplicate-glyph-policy.md#api-engine-3a-3aDuplicateGlyphPolicy): [KeepFirst](@/reference/duplicate-glyph-policy.md#api-engine-3a-3aDuplicateGlyphPolicy-3a-3aKeepFirst), [Reject](@/reference/duplicate-glyph-policy.md#api-engine-3a-3aDuplicateGlyphPolicy-3a-3aReject), [Replace](@/reference/duplicate-glyph-policy.md#api-engine-3a-3aDuplicateGlyphPolicy-3a-3aReplace)
- [`engine::DuplicateLoaderRegistration`](@/reference/duplicate-loader-registration.md#api-engine-3a-3aDuplicateLoaderRegistration): [field::extension](@/reference/duplicate-loader-registration.md#api-engine-3a-3aDuplicateLoaderRegistration-3a-3afield-3a-3aextension), [field::output](@/reference/duplicate-loader-registration.md#api-engine-3a-3aDuplicateLoaderRegistration-3a-3afield-3a-3aoutput)
- [`engine::FileBytes`](@/reference/file-bytes.md#api-engine-3a-3aFileBytes): [is_mapped](@/reference/file-bytes.md#api-engine-3a-3aFileBytes-3a-3ais-5fmapped)
- [`engine::FileStorage`](@/reference/storage-backend.md#api-engine-3a-3aFileStorage): [new](@/reference/storage-backend.md#api-engine-3a-3aFileStorage-3a-3anew)
- [`engine::Font`](@/reference/font.md#api-engine-3a-3aFont): [debug_id](@/reference/font.md#api-engine-3a-3aFont-3a-3adebug-5fid), [id](@/reference/font.md#api-engine-3a-3aFont-3a-3aid)
- [`engine::FontMetrics`](@/reference/font-metrics.md#api-engine-3a-3aFontMetrics): [field::ascent](@/reference/font-metrics.md#api-engine-3a-3aFontMetrics-3a-3afield-3a-3aascent), [field::descent](@/reference/font-metrics.md#api-engine-3a-3aFontMetrics-3a-3afield-3a-3adescent), [field::line_height](@/reference/font-metrics.md#api-engine-3a-3aFontMetrics-3a-3afield-3a-3aline-5fheight)
- [`engine::FontSmoothing`](@/reference/font-smoothing.md#api-engine-3a-3aFontSmoothing): [AntiAliased](@/reference/font-smoothing.md#api-engine-3a-3aFontSmoothing-3a-3aAntiAliased), [None](@/reference/font-smoothing.md#api-engine-3a-3aFontSmoothing-3a-3aNone)
- [`engine::FrameContext`](@/reference/frame-context.md#api-engine-3a-3aFrameContext)

  <details>
  <summary>engine::FrameContext · 15 members</summary>

  [field::assets](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3aassets), [field::audio](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3aaudio), [field::available_heap_bytes](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3aavailable-5fheap-5fbytes), [field::dt](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3adt), [field::focused](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3afocused), [field::frame](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3aframe), [field::host_effects](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3ahost-5feffects), [field::input](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput), [field::input_bindings](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput-5fbindings), [field::render_stats](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3arender-5fstats), [field::renderer](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3arenderer), [field::rumble](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3arumble), [field::storage](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3astorage), [field::time](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3atime), [field::workers](@/reference/frame-context.md#api-engine-3a-3aFrameContext-3a-3afield-3a-3aworkers)

  </details>

- [`engine::FrameImage`](@/reference/projection.md#api-engine-3a-3aFrameImage): [Kept](@/reference/projection.md#api-engine-3a-3aFrameImage-3a-3aKept), [WhenNeeded](@/reference/projection.md#api-engine-3a-3aFrameImage-3a-3aWhenNeeded)
- [`engine::FramePacing`](@/reference/frame-time.md#api-engine-3a-3aFramePacing): [Fixed](@/reference/frame-time.md#api-engine-3a-3aFramePacing-3a-3aFixed), [Fixed::field::hz](@/reference/frame-time.md#api-engine-3a-3aFramePacing-3a-3aFixed-3a-3afield-3a-3ahz), [Variable](@/reference/frame-time.md#api-engine-3a-3aFramePacing-3a-3aVariable)
- [`engine::FrameStageSampling`](@/reference/host-effect.md#api-engine-3a-3aFrameStageSampling): [Start](@/reference/host-effect.md#api-engine-3a-3aFrameStageSampling-3a-3aStart), [Stop](@/reference/host-effect.md#api-engine-3a-3aFrameStageSampling-3a-3aStop)
- [`engine::FrameTime`](@/reference/frame-time.md#api-engine-3a-3aFrameTime): [elapsed](@/reference/frame-time.md#api-engine-3a-3aFrameTime-3a-3aelapsed), [pacing](@/reference/frame-time.md#api-engine-3a-3aFrameTime-3a-3apacing), [unix_time](@/reference/frame-time.md#api-engine-3a-3aFrameTime-3a-3aunix-5ftime)
- [`engine::FullscreenPolicy`](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy): [WHEN_ASKED](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy-3a-3aWHEN-5fASKED), [covers_televisions](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy-3a-3acovers-5ftelevisions), [covers_touchscreens](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy-3a-3acovers-5ftouchscreens), [on_televisions](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy-3a-3aon-5ftelevisions), [on_touchscreens](@/reference/game-config.md#api-engine-3a-3aFullscreenPolicy-3a-3aon-5ftouchscreens)
- [`engine::Game`](@/reference/game.md#api-engine-3a-3aGame)

  <details>
  <summary>engine::Game · 7 members</summary>

  [config](@/reference/game.md#api-engine-3a-3aGame-3a-3aconfig), [frame](@/reference/game.md#api-engine-3a-3aGame-3a-3aframe), [loaders](@/reference/game.md#api-engine-3a-3aGame-3a-3aloaders), [new](@/reference/game.md#api-engine-3a-3aGame-3a-3anew), [on_graphics_reset](@/reference/game.md#api-engine-3a-3aGame-3a-3aon-5fgraphics-5freset), [storage](@/reference/game.md#api-engine-3a-3aGame-3a-3astorage), [workers](@/reference/game.md#api-engine-3a-3aGame-3a-3aworkers)

  </details>

- [`engine::GameConfig`](@/reference/game-config.md#api-engine-3a-3aGameConfig)

  <details>
  <summary>engine::GameConfig · 13 members</summary>

  [field::asset_path_case](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3aasset-5fpath-5fcase), [field::audio](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3aaudio), [field::fullscreen](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3afullscreen), [field::icon](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3aicon), [field::input](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3ainput), [field::internal_resolution](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3ainternal-5fresolution), [field::present_filter](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3apresent-5ffilter), [field::projection](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3aprojection), [field::render_resolution](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3arender-5fresolution), [field::storage_id](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3astorage-5fid), [field::texture_budget](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3atexture-5fbudget), [field::title](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3atitle), [field::web_heap](@/reference/game-config.md#api-engine-3a-3aGameConfig-3a-3afield-3a-3aweb-5fheap)

  </details>

- [`engine::GrayscaleWeights`](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights): [REC_601](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights-3a-3aREC-5f601), [blue](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights-3a-3ablue), [green](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights-3a-3agreen), [new](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights-3a-3anew), [red](@/reference/grayscale-weights.md#api-engine-3a-3aGrayscaleWeights-3a-3ared)
- [`engine::Handle`](@/reference/handle.md#api-engine-3a-3aHandle): [debug_id](@/reference/handle.md#api-engine-3a-3aHandle-3a-3adebug-5fid)
- [`engine::HandleKind`](@/reference/handle-kind.md#api-engine-3a-3aHandleKind)

  <details>
  <summary>engine::HandleKind · 13 members</summary>

  [Atlas](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aAtlas), [AudioGroup](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aAudioGroup), [BinaryAsset](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aBinaryAsset), [Font](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aFont), [GenericAsset](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aGenericAsset), [Image](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aImage), [IndexedImage](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aIndexedImage), [Item](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aItem), [Layer](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aLayer), [PaletteVariant](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aPaletteVariant), [Sound](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aSound), [SpriteRegion](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aSpriteRegion), [SpriteSheet](@/reference/handle-kind.md#api-engine-3a-3aHandleKind-3a-3aSpriteSheet)

  </details>

- [`engine::HostEffect`](@/reference/host-effect.md#api-engine-3a-3aHostEffect)

  <details>
  <summary>engine::HostEffect · 19 members</summary>

  [ImportUserContent](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aImportUserContent), [ImportUserContent::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aImportUserContent-3a-3afield-3a-3a0), [ReportError](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aReportError), [ReportError::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aReportError-3a-3afield-3a-3a0), [RequestGraphicsReset](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aRequestGraphicsReset), [RequestOutputSize](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize), [RequestOutputSize::field::height](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3aheight), [RequestOutputSize::field::width](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aRequestOutputSize-3a-3afield-3a-3awidth), [RequestQuit](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aRequestQuit), [SampleFrameStages](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSampleFrameStages), [SampleFrameStages::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSampleFrameStages-3a-3afield-3a-3a0), [SetCursorVisible](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetCursorVisible), [SetCursorVisible::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetCursorVisible-3a-3afield-3a-3a0), [SetFullscreen](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetFullscreen), [SetFullscreen::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetFullscreen-3a-3afield-3a-3a0), [SetKeepScreenOn](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetKeepScreenOn), [SetKeepScreenOn::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetKeepScreenOn-3a-3afield-3a-3a0), [SetWindowTitle](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetWindowTitle), [SetWindowTitle::field::0](@/reference/host-effect.md#api-engine-3a-3aHostEffect-3a-3aSetWindowTitle-3a-3afield-3a-3a0)

  </details>

- [`engine::Image`](@/reference/image.md#api-engine-3a-3aImage): [debug_id](@/reference/image.md#api-engine-3a-3aImage-3a-3adebug-5fid), [id](@/reference/image.md#api-engine-3a-3aImage-3a-3aid)
- [`engine::ImageData`](@/reference/image-data.md#api-engine-3a-3aImageData)

  <details>
  <summary>engine::ImageData · 16 members</summary>

  [Rgba8](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8), [Rgba8::field::alpha](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aalpha), [Rgba8::field::filter](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3afilter), [Rgba8::field::height](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aheight), [Rgba8::field::pixels](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3apixels), [Rgba8::field::source](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3asource), [Rgba8::field::width](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3awidth), [alpha_mode](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3aalpha-5fmode), [dimensions](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3adimensions), [filter](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3afilter), [made_again_by](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3amade-5fagain-5fby), [pixels](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3apixels), [premultiplied_rgba8](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3apremultiplied-5frgba8), [rgba8](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3argba8), [shrunk_to_fit](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3ashrunk-5fto-5ffit), [with_filter](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3awith-5ffilter)

  </details>

- [`engine::IndexedImage`](@/reference/indexed-image.md#api-engine-3a-3aIndexedImage): [debug_id](@/reference/indexed-image.md#api-engine-3a-3aIndexedImage-3a-3adebug-5fid)
- [`engine::IndexedImageData`](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData)

  <details>
  <summary>engine::IndexedImageData · 6 members</summary>

  [height](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData-3a-3aheight), [indices](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData-3a-3aindices), [new](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData-3a-3anew), [shrunk_to_fit](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData-3a-3ashrunk-5fto-5ffit), [width](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData-3a-3awidth), [with_largest_index](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageData-3a-3awith-5flargest-5findex)

  </details>

- [`engine::IndexedImageView`](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView): [height](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView-3a-3aheight), [indices](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView-3a-3aindices), [new](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView-3a-3anew), [width](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView-3a-3awidth), [with_largest_index](@/reference/indexed-image-data.md#api-engine-3a-3aIndexedImageView-3a-3awith-5flargest-5findex)
- [`engine::InputBindings`](@/reference/input-bindings.md#api-engine-3a-3aInputBindings)

  <details>
  <summary>engine::InputBindings · 7 members</summary>

  [controller_player](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3acontroller-5fplayer), [for_host_config](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3afor-5fhost-5fconfig), [keyboard](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3akeyboard), [reset_controller_players](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3areset-5fcontroller-5fplayers), [reset_keyboard](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3areset-5fkeyboard), [set_controller_player](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3aset-5fcontroller-5fplayer), [set_keyboard](@/reference/input-bindings.md#api-engine-3a-3aInputBindings-3a-3aset-5fkeyboard)

  </details>

- [`engine::InputCapabilities`](@/reference/input-capabilities.md#api-engine-3a-3aInputCapabilities): [has_keyboard](@/reference/input-capabilities.md#api-engine-3a-3aInputCapabilities-3a-3ahas-5fkeyboard), [host_remaps_controls](@/reference/input-capabilities.md#api-engine-3a-3aInputCapabilities-3a-3ahost-5fremaps-5fcontrols)
- [`engine::InputConfig`](@/reference/input-config.md#api-engine-3a-3aInputConfig)

  <details>
  <summary>engine::InputConfig · 9 members</summary>

  [action_bindings](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3aaction-5fbindings), [field::action_bindings](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3afield-3a-3aaction-5fbindings), [field::keyboard_bindings](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3afield-3a-3akeyboard-5fbindings), [keyboard_bindings](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3akeyboard-5fbindings), [player_count](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3aplayer-5fcount), [validate](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3avalidate), [with_actions](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3awith-5factions), [with_keyboard](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3awith-5fkeyboard), [with_player_count](@/reference/input-config.md#api-engine-3a-3aInputConfig-3a-3awith-5fplayer-5fcount)

  </details>

- [`engine::InvalidAssetPath`](@/reference/invalid-asset-path.md#api-engine-3a-3aInvalidAssetPath): [field::path](@/reference/invalid-asset-path.md#api-engine-3a-3aInvalidAssetPath-3a-3afield-3a-3apath), [field::reason](@/reference/invalid-asset-path.md#api-engine-3a-3aInvalidAssetPath-3a-3afield-3a-3areason)
- [`engine::InvalidLogicalViewport`](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport)

  <details>
  <summary>engine::InvalidLogicalViewport · 8 members</summary>

  [ExceedsMaximum](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum), [ExceedsMaximum::field::height](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3aheight), [ExceedsMaximum::field::max_height](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fheight), [ExceedsMaximum::field::max_width](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3amax-5fwidth), [ExceedsMaximum::field::width](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aExceedsMaximum-3a-3afield-3a-3awidth), [ZeroSize](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize), [ZeroSize::field::height](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3aheight), [ZeroSize::field::width](@/reference/invalid-logical-viewport.md#api-engine-3a-3aInvalidLogicalViewport-3a-3aZeroSize-3a-3afield-3a-3awidth)

  </details>

- [`engine::ItemClip`](@/reference/item-clip.md#api-engine-3a-3aItemClip)

  <details>
  <summary>engine::ItemClip · 8 members</summary>

  [Local](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3aLocal), [Local::field::0](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3aLocal-3a-3afield-3a-3a0), [Screen](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3aScreen), [Screen::field::0](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3aScreen-3a-3afield-3a-3a0), [local](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3alocal), [local_xywh](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3alocal-5fxywh), [screen](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3ascreen), [screen_xywh](@/reference/item-clip.md#api-engine-3a-3aItemClip-3a-3ascreen-5fxywh)

  </details>

- [`engine::ItemId`](@/reference/item-id.md#api-engine-3a-3aItemId): [raw](@/reference/item-id.md#api-engine-3a-3aItemId-3a-3araw)
- [`engine::Job`](@/reference/job-pool.md#api-engine-3a-3aJob): [Input](@/reference/job-pool.md#api-engine-3a-3aJob-3a-3aInput), [NAME](@/reference/job-pool.md#api-engine-3a-3aJob-3a-3aNAME), [Output](@/reference/job-pool.md#api-engine-3a-3aJob-3a-3aOutput), [run](@/reference/job-pool.md#api-engine-3a-3aJob-3a-3arun)
- [`engine::JobId`](@/reference/job-pool.md#api-engine-3a-3aJobId)
- [`engine::JobPool`](@/reference/job-pool.md#api-engine-3a-3aJobPool)

  <details>
  <summary>engine::JobPool · 6 members</summary>

  [can_submit](@/reference/job-pool.md#api-engine-3a-3aJobPool-3a-3acan-5fsubmit), [finished](@/reference/job-pool.md#api-engine-3a-3aJobPool-3a-3afinished), [next_finished](@/reference/job-pool.md#api-engine-3a-3aJobPool-3a-3anext-5ffinished), [pending](@/reference/job-pool.md#api-engine-3a-3aJobPool-3a-3apending), [size](@/reference/job-pool.md#api-engine-3a-3aJobPool-3a-3asize), [submit](@/reference/job-pool.md#api-engine-3a-3aJobPool-3a-3asubmit)

  </details>

- [`engine::KeyboardBinding`](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding): [field::control](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding-3a-3afield-3a-3acontrol), [field::key](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding-3a-3afield-3a-3akey), [new](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding-3a-3anew), [player](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding-3a-3aplayer), [system](@/reference/keyboard-binding.md#api-engine-3a-3aKeyboardBinding-3a-3asystem)
- [`engine::KeyboardKey`](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey)

  <details>
  <summary>engine::KeyboardKey · 112 members</summary>

  [ALL](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aALL), [AltLeft](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aAltLeft), [AltRight](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aAltRight), [ArrowDown](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aArrowDown), [ArrowLeft](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aArrowLeft), [ArrowRight](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aArrowRight), [ArrowUp](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aArrowUp), [Backquote](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aBackquote), [Backslash](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aBackslash), [Backspace](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aBackspace), [BracketLeft](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aBracketLeft), [BracketRight](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aBracketRight), [COUNT](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aCOUNT), [CapsLock](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aCapsLock), [Comma](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aComma), [ContextMenu](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aContextMenu), [ControlLeft](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aControlLeft), [ControlRight](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aControlRight), [Delete](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDelete), [Digit0](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit0), [Digit1](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit1), [Digit2](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit2), [Digit3](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit3), [Digit4](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit4), [Digit5](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit5), [Digit6](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit6), [Digit7](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit7), [Digit8](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit8), [Digit9](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aDigit9), [End](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aEnd), [Enter](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aEnter), [Equal](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aEqual), [Escape](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aEscape), [F1](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF1), [F10](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF10), [F11](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF11), [F12](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF12), [F2](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF2), [F3](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF3), [F4](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF4), [F5](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF5), [F6](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF6), [F7](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF7), [F8](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF8), [F9](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aF9), [Home](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aHome), [Insert](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aInsert), [IntlBackslash](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aIntlBackslash), [IntlRo](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aIntlRo), [IntlYen](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aIntlYen), [KeyA](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyA), [KeyB](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyB), [KeyC](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyC), [KeyD](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyD), [KeyE](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyE), [KeyF](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyF), [KeyG](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyG), [KeyH](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyH), [KeyI](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyI), [KeyJ](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyJ), [KeyK](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyK), [KeyL](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyL), [KeyM](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyM), [KeyN](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyN), [KeyO](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyO), [KeyP](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyP), [KeyQ](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyQ), [KeyR](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyR), [KeyS](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyS), [KeyT](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyT), [KeyU](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyU), [KeyV](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyV), [KeyW](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyW), [KeyX](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyX), [KeyY](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyY), [KeyZ](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aKeyZ), [MetaLeft](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aMetaLeft), [MetaRight](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aMetaRight), [Minus](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aMinus), [NumLock](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumLock), [Numpad0](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad0), [Numpad1](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad1), [Numpad2](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad2), [Numpad3](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad3), [Numpad4](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad4), [Numpad5](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad5), [Numpad6](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad6), [Numpad7](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad7), [Numpad8](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad8), [Numpad9](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpad9), [NumpadAdd](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpadAdd), [NumpadDecimal](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpadDecimal), [NumpadDivide](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpadDivide), [NumpadEnter](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpadEnter), [NumpadMultiply](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpadMultiply), [NumpadSubtract](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aNumpadSubtract), [PageDown](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aPageDown), [PageUp](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aPageUp), [Pause](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aPause), [Period](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aPeriod), [PrintScreen](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aPrintScreen), [Quote](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aQuote), [ScrollLock](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aScrollLock), [Semicolon](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aSemicolon), [ShiftLeft](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aShiftLeft), [ShiftRight](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aShiftRight), [Slash](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aSlash), [Space](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aSpace), [Tab](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aTab), [code](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3acode), [from_code](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3afrom-5fcode), [index](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aindex)

  </details>

- [`engine::KeyboardSnapshot`](@/reference/keyboard-snapshot.md#api-engine-3a-3aKeyboardSnapshot): [down_keys](@/reference/keyboard-snapshot.md#api-engine-3a-3aKeyboardSnapshot-3a-3adown-5fkeys), [key](@/reference/keyboard-snapshot.md#api-engine-3a-3aKeyboardSnapshot-3a-3akey), [pressed_keys](@/reference/keyboard-snapshot.md#api-engine-3a-3aKeyboardSnapshot-3a-3apressed-5fkeys)
- [`engine::LayerClip`](@/reference/layer-clip.md#api-engine-3a-3aLayerClip)

  <details>
  <summary>engine::LayerClip · 8 members</summary>

  [Layer](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3aLayer), [Layer::field::0](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3aLayer-3a-3afield-3a-3a0), [Screen](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3aScreen), [Screen::field::0](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3aScreen-3a-3afield-3a-3a0), [layer](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3alayer), [layer_xywh](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3alayer-5fxywh), [screen](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3ascreen), [screen_xywh](@/reference/layer-clip.md#api-engine-3a-3aLayerClip-3a-3ascreen-5fxywh)

  </details>

- [`engine::LayerColor`](@/reference/layer-color.md#api-engine-3a-3aLayerColor)

  <details>
  <summary>engine::LayerColor · 16 members</summary>

  [add](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3aadd), [add_color](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3aadd-5fcolor), [adds_color](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3aadds-5fcolor), [desaturate](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3adesaturate), [desaturate_amount](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3adesaturate-5famount), [fade_to](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3afade-5fto), [grayscale_weights](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3agrayscale-5fweights), [identity](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3aidentity), [is_inverted](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3ais-5finverted), [multiply](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3amultiply), [multiply_color](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3amultiply-5fcolor), [needs_color_effects](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3aneeds-5fcolor-5feffects), [opacity](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3aopacity), [tint](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3atint), [with_grayscale_weights](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3awith-5fgrayscale-5fweights), [with_invert](@/reference/layer-color.md#api-engine-3a-3aLayerColor-3a-3awith-5finvert)

  </details>

- [`engine::LayerConfig`](@/reference/layer-config.md#api-engine-3a-3aLayerConfig): [field::priority](@/reference/layer-config.md#api-engine-3a-3aLayerConfig-3a-3afield-3a-3apriority)
- [`engine::LayerId`](@/reference/layer-id.md#api-engine-3a-3aLayerId): [raw](@/reference/layer-id.md#api-engine-3a-3aLayerId-3a-3araw)
- [`engine::LoadDeps`](@/reference/load-deps.md#api-engine-3a-3aLoadDeps): [load](@/reference/load-deps.md#api-engine-3a-3aLoadDeps-3a-3aload), [load_audio](@/reference/load-deps.md#api-engine-3a-3aLoadDeps-3a-3aload-5faudio), [load_binary](@/reference/load-deps.md#api-engine-3a-3aLoadDeps-3a-3aload-5fbinary), [load_image](@/reference/load-deps.md#api-engine-3a-3aLoadDeps-3a-3aload-5fimage), [load_ttf](@/reference/load-deps.md#api-engine-3a-3aLoadDeps-3a-3aload-5fttf)
- [`engine::Loader`](@/reference/loader.md#api-engine-3a-3aLoader): [Output](@/reference/loader.md#api-engine-3a-3aLoader-3a-3aOutput), [extensions](@/reference/loader.md#api-engine-3a-3aLoader-3a-3aextensions), [load](@/reference/loader.md#api-engine-3a-3aLoader-3a-3aload)
- [`engine::LoopRegion`](@/reference/loop-region.md#api-engine-3a-3aLoopRegion)

  <details>
  <summary>engine::LoopRegion · 7 members</summary>

  [end_frame](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3aend-5fframe), [end_seconds](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3aend-5fseconds), [frame_range](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3aframe-5frange), [frames](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3aframes), [seconds](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3aseconds), [start_frame](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3astart-5fframe), [start_seconds](@/reference/loop-region.md#api-engine-3a-3aLoopRegion-3a-3astart-5fseconds)

  </details>

- [`engine::MAX_ACTIONS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fACTIONS)
- [`engine::MAX_ACTION_BINDINGS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fACTION-5fBINDINGS)
- [`engine::MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS)
- [`engine::MAX_INPUT_EVENTS`](@/reference/input-event.md#api-engine-3a-3aMAX-5fINPUT-5fEVENTS)
- [`engine::MAX_KEYBOARD_BINDINGS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fKEYBOARD-5fBINDINGS)
- [`engine::MAX_PLAYERS`](@/reference/input-limits.md#api-engine-3a-3aMAX-5fPLAYERS)
- [`engine::MAX_RUMBLE_DURATION`](@/reference/rumble.md#api-engine-3a-3aMAX-5fRUMBLE-5fDURATION)
- [`engine::MAX_STORAGE_KEY_LEN`](@/reference/storage-limits.md#api-engine-3a-3aMAX-5fSTORAGE-5fKEY-5fLEN)
- [`engine::MAX_STORAGE_TOTAL_BYTES`](@/reference/storage-limits.md#api-engine-3a-3aMAX-5fSTORAGE-5fTOTAL-5fBYTES)
- [`engine::MAX_STORAGE_VALUE_BYTES`](@/reference/storage-limits.md#api-engine-3a-3aMAX-5fSTORAGE-5fVALUE-5fBYTES)
- [`engine::MAX_WORKERS`](@/reference/worker-limits.md#api-engine-3a-3aMAX-5fWORKERS)
- [`engine::MaskPolicy`](@/reference/mask-policy.md#api-engine-3a-3aMaskPolicy): [Index0Transparent](@/reference/mask-policy.md#api-engine-3a-3aMaskPolicy-3a-3aIndex0Transparent), [Opaque](@/reference/mask-policy.md#api-engine-3a-3aMaskPolicy-3a-3aOpaque)
- [`engine::MemoryStorage`](@/reference/storage-backend.md#api-engine-3a-3aMemoryStorage): [new](@/reference/storage-backend.md#api-engine-3a-3aMemoryStorage-3a-3anew), [with_entries](@/reference/storage-backend.md#api-engine-3a-3aMemoryStorage-3a-3awith-5fentries)
- [`engine::MeshGeometry`](@/reference/mesh-geometry.md#api-engine-3a-3aMeshGeometry): [indexed_triangles](@/reference/mesh-geometry.md#api-engine-3a-3aMeshGeometry-3a-3aindexed-5ftriangles), [indices](@/reference/mesh-geometry.md#api-engine-3a-3aMeshGeometry-3a-3aindices), [revision](@/reference/mesh-geometry.md#api-engine-3a-3aMeshGeometry-3a-3arevision), [vertices](@/reference/mesh-geometry.md#api-engine-3a-3aMeshGeometry-3a-3avertices)
- [`engine::MeshInit`](@/reference/mesh-init.md#api-engine-3a-3aMeshInit)

  <details>
  <summary>engine::MeshInit · 31 members</summary>

  [blend](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3ablend), [clear_clip](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3aclear-5fclip), [clear_color_transform](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3aclear-5fcolor-5ftransform), [clip](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3aclip), [color_mod](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3acolor-5fmod), [color_transform](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3acolor-5ftransform), [field::blend](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3ablend), [field::clip](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3aclip), [field::color_mod](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3acolor-5fmod), [field::color_transform](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3acolor-5ftransform), [field::geometry](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3ageometry), [field::layer](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3alayer), [field::local_transform](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3alocal-5ftransform), [field::origin](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3aorigin), [field::position](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3aposition), [field::rotation](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3arotation), [field::scale](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3ascale), [field::source](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3asource), [field::visible](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3avisible), [field::wrap](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3awrap), [field::z](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3afield-3a-3az), [local_transform](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3alocal-5ftransform), [new](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3anew), [origin](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3aorigin), [position](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3aposition), [rotation](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3arotation), [scale](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3ascale), [scale_uniform](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3ascale-5funiform), [visible](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3avisible), [wrap](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3awrap), [z](@/reference/mesh-init.md#api-engine-3a-3aMeshInit-3a-3az)

  </details>

- [`engine::MeshMutation`](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation)

  <details>
  <summary>engine::MeshMutation · 18 members</summary>

  [blend](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3ablend), [clear_clip](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3aclear-5fclip), [clear_color_transform](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3aclear-5fcolor-5ftransform), [clip](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3aclip), [color_mod](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3acolor-5fmod), [color_transform](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3acolor-5ftransform), [geometry](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3ageometry), [local_transform](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3alocal-5ftransform), [new](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3anew), [origin](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3aorigin), [position](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3aposition), [rotation](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3arotation), [scale](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3ascale), [scale_uniform](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3ascale-5funiform), [source](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3asource), [visible](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3avisible), [wrap](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3awrap), [z](@/reference/mesh-mutation.md#api-engine-3a-3aMeshMutation-3a-3az)

  </details>

- [`engine::MeshSource`](@/reference/mesh-source.md#api-engine-3a-3aMeshSource)

  <details>
  <summary>engine::MeshSource · 6 members</summary>

  [Image](@/reference/mesh-source.md#api-engine-3a-3aMeshSource-3a-3aImage), [Image::field::0](@/reference/mesh-source.md#api-engine-3a-3aMeshSource-3a-3aImage-3a-3afield-3a-3a0), [PaletteVariant](@/reference/mesh-source.md#api-engine-3a-3aMeshSource-3a-3aPaletteVariant), [PaletteVariant::field::0](@/reference/mesh-source.md#api-engine-3a-3aMeshSource-3a-3aPaletteVariant-3a-3afield-3a-3a0), [SpriteRegion](@/reference/mesh-source.md#api-engine-3a-3aMeshSource-3a-3aSpriteRegion), [SpriteRegion::field::0](@/reference/mesh-source.md#api-engine-3a-3aMeshSource-3a-3aSpriteRegion-3a-3afield-3a-3a0)

  </details>

- [`engine::MeshVertex`](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex)

  <details>
  <summary>engine::MeshVertex · 6 members</summary>

  [field::color](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex-3a-3afield-3a-3acolor), [field::position](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex-3a-3afield-3a-3aposition), [field::uv](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex-3a-3afield-3a-3auv), [field::w](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex-3a-3afield-3a-3aw), [new](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex-3a-3anew), [w](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex-3a-3aw)

  </details>

- [`engine::MeshWrap`](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap)

  <details>
  <summary>engine::MeshWrap · 7 members</summary>

  [CLAMP_TO_EDGE](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3aCLAMP-5fTO-5fEDGE), [REPEAT](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3aREPEAT), [both](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3aboth), [field::horizontal](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3afield-3a-3ahorizontal), [field::vertical](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3afield-3a-3avertical), [new](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3anew), [repeats](@/reference/texture-wrap.md#api-engine-3a-3aMeshWrap-3a-3arepeats)

  </details>

- [`engine::MissingLoader`](@/reference/missing-loader.md#api-engine-3a-3aMissingLoader): [field::extension](@/reference/missing-loader.md#api-engine-3a-3aMissingLoader-3a-3afield-3a-3aextension), [field::output](@/reference/missing-loader.md#api-engine-3a-3aMissingLoader-3a-3afield-3a-3aoutput), [field::path](@/reference/missing-loader.md#api-engine-3a-3aMissingLoader-3a-3afield-3a-3apath)
- [`engine::Outbox`](@/reference/worker.md#api-engine-3a-3aOutbox): [send](@/reference/worker.md#api-engine-3a-3aOutbox-3a-3asend)
- [`engine::Palette`](@/reference/palette.md#api-engine-3a-3aPalette): [colors](@/reference/palette.md#api-engine-3a-3aPalette-3a-3acolors), [from_colors](@/reference/palette.md#api-engine-3a-3aPalette-3a-3afrom-5fcolors), [is_empty](@/reference/palette.md#api-engine-3a-3aPalette-3a-3ais-5fempty), [len](@/reference/palette.md#api-engine-3a-3aPalette-3a-3alen)
- [`engine::PaletteMemory`](@/reference/palette.md#api-engine-3a-3aPaletteMemory): [field::page_bytes](@/reference/palette.md#api-engine-3a-3aPaletteMemory-3a-3afield-3a-3apage-5fbytes), [field::rows_in_use](@/reference/palette.md#api-engine-3a-3aPaletteMemory-3a-3afield-3a-3arows-5fin-5fuse)
- [`engine::PaletteTextModulation`](@/reference/palette-text-modulation.md#api-engine-3a-3aPaletteTextModulation): [MultiplyTextColor](@/reference/palette-text-modulation.md#api-engine-3a-3aPaletteTextModulation-3a-3aMultiplyTextColor)
- [`engine::PaletteVariant`](@/reference/palette-variant.md#api-engine-3a-3aPaletteVariant): [debug_id](@/reference/palette-variant.md#api-engine-3a-3aPaletteVariant-3a-3adebug-5fid)
- [`engine::PcmStreamConfig`](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig)

  <details>
  <summary>engine::PcmStreamConfig · 7 members</summary>

  [MAX_BUFFER_SECONDS](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3aMAX-5fBUFFER-5fSECONDS), [buffer_frames](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3abuffer-5fframes), [buffer_seconds](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3abuffer-5fseconds), [field::buffer_frames](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3abuffer-5fframes), [field::channels](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3achannels), [field::sample_rate](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3asample-5frate), [new](@/reference/pcm-stream-config.md#api-engine-3a-3aPcmStreamConfig-3a-3anew)

  </details>

- [`engine::PlayParams`](@/reference/play-params.md#api-engine-3a-3aPlayParams)

  <details>
  <summary>engine::PlayParams · 13 members</summary>

  [field::group](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3afield-3a-3agroup), [field::loop_region](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3afield-3a-3aloop-5fregion), [field::looping](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3afield-3a-3alooping), [field::pan](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3afield-3a-3apan), [field::pitch](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3afield-3a-3apitch), [field::volume](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3afield-3a-3avolume), [group](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3agroup), [loop_region](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3aloop-5fregion), [looped](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3alooped), [one_shot](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3aone-5fshot), [pan](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3apan), [pitch](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3apitch), [volume](@/reference/play-params.md#api-engine-3a-3aPlayParams-3a-3avolume)

  </details>

- [`engine::PlaybackHandle`](@/reference/playback-handle.md#api-engine-3a-3aPlaybackHandle): [raw](@/reference/playback-handle.md#api-engine-3a-3aPlaybackHandle-3a-3araw)
- [`engine::PlaybackStatus`](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus): [Paused](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aPaused), [Playing](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aPlaying), [Queued](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aQueued), [Stopped](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aStopped), [is_alive](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3ais-5falive)
- [`engine::PlayerButton`](@/reference/player-button.md#api-engine-3a-3aPlayerButton)

  <details>
  <summary>engine::PlayerButton · 14 members</summary>

  [A](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aA), [ALL](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aALL), [B](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aB), [C](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aC), [Down](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aDown), [Left](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aLeft), [Right](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aRight), [Select](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aSelect), [Start](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aStart), [Up](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aUp), [X](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aX), [Y](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aY), [Z](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aZ), [index](@/reference/player-button.md#api-engine-3a-3aPlayerButton-3a-3aindex)

  </details>

- [`engine::PlayerId`](@/reference/player-id.md#api-engine-3a-3aPlayerId)

  <details>
  <summary>engine::PlayerId · 6 members</summary>

  [P1](@/reference/player-id.md#api-engine-3a-3aPlayerId-3a-3aP1), [P2](@/reference/player-id.md#api-engine-3a-3aPlayerId-3a-3aP2), [P3](@/reference/player-id.md#api-engine-3a-3aPlayerId-3a-3aP3), [P4](@/reference/player-id.md#api-engine-3a-3aPlayerId-3a-3aP4), [from_index](@/reference/player-id.md#api-engine-3a-3aPlayerId-3a-3afrom-5findex), [index](@/reference/player-id.md#api-engine-3a-3aPlayerId-3a-3aindex)

  </details>

- [`engine::PlayerInputSet`](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet)

  <details>
  <summary>engine::PlayerInputSet · 7 members</summary>

  [iter](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3aiter), [len](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3alen), [p1](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3ap1), [p2](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3ap2), [p3](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3ap3), [p4](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3ap4), [player](@/reference/player-input-set.md#api-engine-3a-3aPlayerInputSet-3a-3aplayer)

  </details>

- [`engine::PlayerInputSnapshot`](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot)

  <details>
  <summary>engine::PlayerInputSnapshot · 13 members</summary>

  [a](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3aa), [b](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3ab), [button](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3abutton), [c](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3ac), [down](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3adown), [left](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3aleft), [right](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3aright), [select](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3aselect), [start](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3astart), [up](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3aup), [x](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3ax), [y](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3ay), [z](@/reference/player-input-snapshot.md#api-engine-3a-3aPlayerInputSnapshot-3a-3az)

  </details>

- [`engine::PointerButton`](@/reference/pointer-button.md#api-engine-3a-3aPointerButton): [Primary](@/reference/pointer-button.md#api-engine-3a-3aPointerButton-3a-3aPrimary)
- [`engine::PointerInputSnapshot`](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot): [button](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot-3a-3abutton), [delta](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot-3a-3adelta), [is_inside](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot-3a-3ais-5finside), [position](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot-3a-3aposition), [primary](@/reference/pointer-input-snapshot.md#api-engine-3a-3aPointerInputSnapshot-3a-3aprimary)
- [`engine::PortableControl`](@/reference/portable-control.md#api-engine-3a-3aPortableControl)

  <details>
  <summary>engine::PortableControl · 7 members</summary>

  [Player](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aPlayer), [Player::field::button](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aPlayer-3a-3afield-3a-3abutton), [Player::field::player](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aPlayer-3a-3afield-3a-3aplayer), [Pointer](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aPointer), [Pointer::field::0](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aPointer-3a-3afield-3a-3a0), [System](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aSystem), [System::field::0](@/reference/portable-control.md#api-engine-3a-3aPortableControl-3a-3aSystem-3a-3afield-3a-3a0)

  </details>

- [`engine::PresentColor`](@/reference/projection.md#api-engine-3a-3aPresentColor)

  <details>
  <summary>engine::PresentColor · 6 members</summary>

  [add](@/reference/projection.md#api-engine-3a-3aPresentColor-3a-3aadd), [add_color](@/reference/projection.md#api-engine-3a-3aPresentColor-3a-3aadd-5fcolor), [identity](@/reference/projection.md#api-engine-3a-3aPresentColor-3a-3aidentity), [is_identity](@/reference/projection.md#api-engine-3a-3aPresentColor-3a-3ais-5fidentity), [multiply_color](@/reference/projection.md#api-engine-3a-3aPresentColor-3a-3amultiply-5fcolor), [tint](@/reference/projection.md#api-engine-3a-3aPresentColor-3a-3atint)

  </details>

- [`engine::PresentFilter`](@/reference/projection.md#api-engine-3a-3aPresentFilter): [Linear](@/reference/projection.md#api-engine-3a-3aPresentFilter-3a-3aLinear), [Nearest](@/reference/projection.md#api-engine-3a-3aPresentFilter-3a-3aNearest)
- [`engine::Projection`](@/reference/projection.md#api-engine-3a-3aProjection): [IntegerScale](@/reference/projection.md#api-engine-3a-3aProjection-3a-3aIntegerScale), [Letterbox](@/reference/projection.md#api-engine-3a-3aProjection-3a-3aLetterbox), [Stretch](@/reference/projection.md#api-engine-3a-3aProjection-3a-3aStretch)
- [`engine::ReadSeek`](@/reference/read-seek.md#api-engine-3a-3aReadSeek)
- [`engine::RenderPrimitiveStats`](@/reference/render-primitive-stats.md#api-engine-3a-3aRenderPrimitiveStats): [field::meshes](@/reference/render-primitive-stats.md#api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3ameshes), [field::quads](@/reference/render-primitive-stats.md#api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3aquads), [field::total](@/reference/render-primitive-stats.md#api-engine-3a-3aRenderPrimitiveStats-3a-3afield-3a-3atotal)
- [`engine::RenderResolution`](@/reference/projection.md#api-engine-3a-3aRenderResolution): [Logical](@/reference/projection.md#api-engine-3a-3aRenderResolution-3a-3aLogical), [LogicalCapped](@/reference/projection.md#api-engine-3a-3aRenderResolution-3a-3aLogicalCapped), [Output](@/reference/projection.md#api-engine-3a-3aRenderResolution-3a-3aOutput)
- [`engine::RenderStats`](@/reference/render-stats.md#api-engine-3a-3aRenderStats)

  <details>
  <summary>engine::RenderStats · 13 members</summary>

  [field::batches](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3abatches), [field::buffer_uploads](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3abuffer-5fuploads), [field::culled_items](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3aculled-5fitems), [field::deferred_texture_uploads](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3adeferred-5ftexture-5fuploads), [field::draw_calls](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3adraw-5fcalls), [field::layers_rebuilt](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5frebuilt), [field::layers_reused](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5freused), [field::primitive_counts](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3aprimitive-5fcounts), [field::resident_texture_bytes](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3aresident-5ftexture-5fbytes), [field::texture_bytes_over_upload_budget](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fbytes-5fover-5fupload-5fbudget), [field::texture_uploads](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fuploads), [field::uploaded_texture_bytes](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5ftexture-5fbytes), [field::uploaded_vertex_bytes](@/reference/render-stats.md#api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5fvertex-5fbytes)

  </details>

- [`engine::Renderer`](@/reference/renderer.md#api-engine-3a-3aRenderer)

  <details>
  <summary>engine::Renderer · 85 members</summary>

  [atlas_memory](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aatlas-5fmemory), [atlas_pages](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aatlas-5fpages), [busy_texture_writes](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3abusy-5ftexture-5fwrites), [clear_color](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aclear-5fcolor), [clear_layer_clip](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aclear-5flayer-5fclip), [clear_mode](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aclear-5fmode), [create_atlas](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fatlas), [create_atlas_with](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fatlas-5fwith), [create_bitmap_font](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fbitmap-5ffont), [create_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fimage), [create_image_in](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fimage-5fin), [create_indexed_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage), [create_indexed_image_from_view](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5ffrom-5fview), [create_indexed_image_in](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin), [create_indexed_image_in_from_view](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin-5ffrom-5fview), [create_layer](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5flayer), [create_mesh](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fmesh), [create_sprite](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fsprite), [create_sprite_sheet](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fsprite-5fsheet), [create_text](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5ftext), [create_ttf_font](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5fttf-5ffont), [destroy_atlas](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fatlas), [destroy_item](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fitem), [destroy_layer](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5flayer), [destroy_palette_variant](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant), [destroy_palette_variant_if_unused](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant-5fif-5funused), [destroy_sprite_region](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fregion), [destroy_sprite_sheet](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fsheet), [font_error](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5ferror), [font_metrics](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5fmetrics), [font_status](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5fstatus), [frame_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aframe-5fimage), [has_pending_work](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3ahas-5fpending-5fwork), [image_atlas_page](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aimage-5fatlas-5fpage), [image_dimensions](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aimage-5fdimensions), [image_error](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aimage-5ferror), [image_status](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aimage-5fstatus), [indexed_image_atlas_page](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aindexed-5fimage-5fatlas-5fpage), [max_logical_viewport_size](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3amax-5flogical-5fviewport-5fsize), [max_texture_size](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3amax-5ftexture-5fsize), [measure_text](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3ameasure-5ftext), [palette_memory](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3apalette-5fmemory), [palette_variant](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3apalette-5fvariant), [present_color](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3apresent-5fcolor), [present_filter](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3apresent-5ffilter), [prewarm](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aprewarm), [prewarm_mesh](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aprewarm-5fmesh), [render_resolution](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3arender-5fresolution), [repeat_frame](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3arepeat-5fframe), [required_frame_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3arequired-5fframe-5fimage), [set_clear_color](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5fclear-5fcolor), [set_clear_mode](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5fclear-5fmode), [set_frame_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5fframe-5fimage), [set_layer_clip](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fclip), [set_layer_color](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fcolor), [set_layer_transform](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5flayer-5ftransform), [set_layer_visible](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fvisible), [set_logical_viewport](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5flogical-5fviewport), [set_present_color](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5fpresent-5fcolor), [set_present_filter](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5fpresent-5ffilter), [set_render_resolution](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5frender-5fresolution), [set_text](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5ftext), [set_texture_budget](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aset-5ftexture-5fbudget), [sprite_region](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fregion), [sprite_region_error](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fregion-5ferror), [sprite_region_rect](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fregion-5frect), [sprite_region_status](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fregion-5fstatus), [sprite_regions](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fregions), [sprite_sheet_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fsheet-5fimage), [text_size](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atext-5fsize), [texture_budget](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atexture-5fbudget), [try_create_image_in](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5fimage-5fin), [try_create_indexed_image_in](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin), [try_create_indexed_image_in_from_view](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin-5ffrom-5fview), [unload_font](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5ffont), [unload_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5fimage), [unload_image_if_unused](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5fimage-5fif-5funused), [unload_indexed_image](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage), [unload_indexed_image_if_unused](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage-5fif-5funused), [update_mesh](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aupdate-5fmesh), [update_mesh_vertices](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aupdate-5fmesh-5fvertices), [update_palette_variant](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aupdate-5fpalette-5fvariant), [update_sprite](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aupdate-5fsprite), [update_text](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aupdate-5ftext), [viewport](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aviewport)

  </details>

- [`engine::ResourceStatus`](@/reference/resource-status.md#api-engine-3a-3aResourceStatus): [Failed](@/reference/resource-status.md#api-engine-3a-3aResourceStatus-3a-3aFailed), [Installing](@/reference/resource-status.md#api-engine-3a-3aResourceStatus-3a-3aInstalling), [Loading](@/reference/resource-status.md#api-engine-3a-3aResourceStatus-3a-3aLoading), [Ready](@/reference/resource-status.md#api-engine-3a-3aResourceStatus-3a-3aReady), [Stale](@/reference/resource-status.md#api-engine-3a-3aResourceStatus-3a-3aStale)
- [`engine::Result`](@/reference/result.md#api-engine-3a-3aResult)
- [`engine::Rumble`](@/reference/rumble.md#api-engine-3a-3aRumble): [play](@/reference/rumble.md#api-engine-3a-3aRumble-3a-3aplay), [stop](@/reference/rumble.md#api-engine-3a-3aRumble-3a-3astop), [stop_all](@/reference/rumble.md#api-engine-3a-3aRumble-3a-3astop-5fall)
- [`engine::RumbleEffect`](@/reference/rumble.md#api-engine-3a-3aRumbleEffect)

  <details>
  <summary>engine::RumbleEffect · 6 members</summary>

  [dual](@/reference/rumble.md#api-engine-3a-3aRumbleEffect-3a-3adual), [duration](@/reference/rumble.md#api-engine-3a-3aRumbleEffect-3a-3aduration), [is_silent](@/reference/rumble.md#api-engine-3a-3aRumbleEffect-3a-3ais-5fsilent), [strong](@/reference/rumble.md#api-engine-3a-3aRumbleEffect-3a-3astrong), [uniform](@/reference/rumble.md#api-engine-3a-3aRumbleEffect-3a-3auniform), [weak](@/reference/rumble.md#api-engine-3a-3aRumbleEffect-3a-3aweak)

  </details>

- [`engine::SampledInputs`](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs)

  <details>
  <summary>engine::SampledInputs · 12 members</summary>

  [action](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3aaction), [capabilities](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3acapabilities), [control_events](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents), [control_events_overflowed](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents-5foverflowed), [controllers](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3acontrollers), [device_events](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3adevice-5fevents), [device_events_overflowed](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3adevice-5fevents-5foverflowed), [keyboard](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3akeyboard), [players](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3aplayers), [pointer](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3apointer), [sample_time](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3asample-5ftime), [system](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3asystem)

  </details>

- [`engine::ShrinkFilter`](@/reference/shrink-filter.md#api-engine-3a-3aShrinkFilter): [Average](@/reference/shrink-filter.md#api-engine-3a-3aShrinkFilter-3a-3aAverage), [Nearest](@/reference/shrink-filter.md#api-engine-3a-3aShrinkFilter-3a-3aNearest)
- [`engine::Sound`](@/reference/sound.md#api-engine-3a-3aSound): [debug_id](@/reference/sound.md#api-engine-3a-3aSound-3a-3adebug-5fid), [id](@/reference/sound.md#api-engine-3a-3aSound-3a-3aid)
- [`engine::SoundData`](@/reference/sound-data.md#api-engine-3a-3aSoundData): [encoded](@/reference/sound-data.md#api-engine-3a-3aSoundData-3a-3aencoded), [field::payload](@/reference/sound-data.md#api-engine-3a-3aSoundData-3a-3afield-3a-3apayload), [pcm](@/reference/sound-data.md#api-engine-3a-3aSoundData-3a-3apcm)
- [`engine::SoundPayload`](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload)

  <details>
  <summary>engine::SoundPayload · 7 members</summary>

  [Encoded](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aEncoded), [Encoded::field::bytes](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aEncoded-3a-3afield-3a-3abytes), [Encoded::field::mime](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aEncoded-3a-3afield-3a-3amime), [Pcm](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aPcm), [Pcm::field::0](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aPcm-3a-3afield-3a-3a0), [PcmStream](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aPcmStream), [PcmStream::field::0](@/reference/sound-payload.md#api-engine-3a-3aSoundPayload-3a-3aPcmStream-3a-3afield-3a-3a0)

  </details>

- [`engine::SpriteInit`](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit)

  <details>
  <summary>engine::SpriteInit · 31 members</summary>

  [blend](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3ablend), [clear_clip](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aclear-5fclip), [clear_color_transform](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aclear-5fcolor-5ftransform), [clip](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aclip), [color_mod](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3acolor-5fmod), [color_transform](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3acolor-5ftransform), [field::blend](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3ablend), [field::clip](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aclip), [field::color_mod](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3acolor-5fmod), [field::color_transform](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3acolor-5ftransform), [field::flip_h](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aflip-5fh), [field::flip_v](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aflip-5fv), [field::layer](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3alayer), [field::local_transform](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3alocal-5ftransform), [field::origin](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aorigin), [field::position](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aposition), [field::rotation](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3arotation), [field::scale](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3ascale), [field::visible](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3avisible), [field::z](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3afield-3a-3az), [flip_h](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aflip-5fh), [flip_v](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aflip-5fv), [local_transform](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3alocal-5ftransform), [new](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3anew), [origin](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aorigin), [position](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3aposition), [rotation](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3arotation), [scale](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3ascale), [scale_uniform](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3ascale-5funiform), [visible](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3avisible), [z](@/reference/sprite-init.md#api-engine-3a-3aSpriteInit-3a-3az)

  </details>

- [`engine::SpriteMutation`](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation)

  <details>
  <summary>engine::SpriteMutation · 18 members</summary>

  [blend](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3ablend), [clear_clip](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aclear-5fclip), [clear_color_transform](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aclear-5fcolor-5ftransform), [clip](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aclip), [color_mod](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3acolor-5fmod), [color_transform](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3acolor-5ftransform), [flip_h](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aflip-5fh), [flip_v](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aflip-5fv), [local_transform](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3alocal-5ftransform), [new](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3anew), [origin](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aorigin), [position](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3aposition), [rotation](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3arotation), [scale](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3ascale), [scale_uniform](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3ascale-5funiform), [source](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3asource), [visible](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3avisible), [z](@/reference/sprite-mutation.md#api-engine-3a-3aSpriteMutation-3a-3az)

  </details>

- [`engine::SpriteRegion`](@/reference/sprite-region.md#api-engine-3a-3aSpriteRegion): [debug_id](@/reference/sprite-region.md#api-engine-3a-3aSpriteRegion-3a-3adebug-5fid)
- [`engine::SpriteRegionRect`](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect): [field::height](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect-3a-3afield-3a-3aheight), [field::width](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect-3a-3afield-3a-3awidth), [field::x](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect-3a-3afield-3a-3ax), [field::y](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect-3a-3afield-3a-3ay), [new](@/reference/sprite-region-rect.md#api-engine-3a-3aSpriteRegionRect-3a-3anew)
- [`engine::SpriteSheet`](@/reference/sprite-sheet.md#api-engine-3a-3aSpriteSheet): [debug_id](@/reference/sprite-sheet.md#api-engine-3a-3aSpriteSheet-3a-3adebug-5fid)
- [`engine::SpriteSource`](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource)

  <details>
  <summary>engine::SpriteSource · 6 members</summary>

  [Image](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource-3a-3aImage), [Image::field::0](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource-3a-3aImage-3a-3afield-3a-3a0), [PaletteVariant](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource-3a-3aPaletteVariant), [PaletteVariant::field::0](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource-3a-3aPaletteVariant-3a-3afield-3a-3a0), [SpriteRegion](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource-3a-3aSpriteRegion), [SpriteRegion::field::0](@/reference/sprite-source.md#api-engine-3a-3aSpriteSource-3a-3aSpriteRegion-3a-3afield-3a-3a0)

  </details>

- [`engine::StaleHandle`](@/reference/stale-handle.md#api-engine-3a-3aStaleHandle): [field::id](@/reference/stale-handle.md#api-engine-3a-3aStaleHandle-3a-3afield-3a-3aid), [field::kind](@/reference/stale-handle.md#api-engine-3a-3aStaleHandle-3a-3afield-3a-3akind)
- [`engine::Storage`](@/reference/storage.md#api-engine-3a-3aStorage)

  <details>
  <summary>engine::Storage · 9 members</summary>

  [contains_key](@/reference/storage.md#api-engine-3a-3aStorage-3a-3acontains-5fkey), [flush](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aflush), [flush_status](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aflush-5fstatus), [get](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aget), [is_enabled](@/reference/storage.md#api-engine-3a-3aStorage-3a-3ais-5fenabled), [keys](@/reference/storage.md#api-engine-3a-3aStorage-3a-3akeys), [remove](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aremove), [set](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aset), [status](@/reference/storage.md#api-engine-3a-3aStorage-3a-3astatus)

  </details>

- [`engine::StorageBackend`](@/reference/storage-backend.md#api-engine-3a-3aStorageBackend): [poll_load](@/reference/storage-backend.md#api-engine-3a-3aStorageBackend-3a-3apoll-5fload), [poll_write](@/reference/storage-backend.md#api-engine-3a-3aStorageBackend-3a-3apoll-5fwrite), [start_load](@/reference/storage-backend.md#api-engine-3a-3aStorageBackend-3a-3astart-5fload), [start_write](@/reference/storage-backend.md#api-engine-3a-3aStorageBackend-3a-3astart-5fwrite)
- [`engine::StorageChange`](@/reference/storage-backend.md#api-engine-3a-3aStorageChange)

  <details>
  <summary>engine::StorageChange · 6 members</summary>

  [Remove](@/reference/storage-backend.md#api-engine-3a-3aStorageChange-3a-3aRemove), [Remove::field::key](@/reference/storage-backend.md#api-engine-3a-3aStorageChange-3a-3aRemove-3a-3afield-3a-3akey), [Set](@/reference/storage-backend.md#api-engine-3a-3aStorageChange-3a-3aSet), [Set::field::key](@/reference/storage-backend.md#api-engine-3a-3aStorageChange-3a-3aSet-3a-3afield-3a-3akey), [Set::field::value](@/reference/storage-backend.md#api-engine-3a-3aStorageChange-3a-3aSet-3a-3afield-3a-3avalue), [key](@/reference/storage-backend.md#api-engine-3a-3aStorageChange-3a-3akey)

  </details>

- [`engine::StorageChanges`](@/reference/storage-backend.md#api-engine-3a-3aStorageChanges): [is_empty](@/reference/storage-backend.md#api-engine-3a-3aStorageChanges-3a-3ais-5fempty), [iter](@/reference/storage-backend.md#api-engine-3a-3aStorageChanges-3a-3aiter), [len](@/reference/storage-backend.md#api-engine-3a-3aStorageChanges-3a-3alen)
- [`engine::StorageError`](@/reference/storage.md#api-engine-3a-3aStorageError)

  <details>
  <summary>engine::StorageError · 11 members</summary>

  [Disabled](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aDisabled), [InvalidId](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aInvalidId), [InvalidId::field::id](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aInvalidId-3a-3afield-3a-3aid), [InvalidKey](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aInvalidKey), [InvalidKey::field::key](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aInvalidKey-3a-3afield-3a-3akey), [StorageFull](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aStorageFull), [StorageFull::field::key](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aStorageFull-3a-3afield-3a-3akey), [StorageFull::field::total](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aStorageFull-3a-3afield-3a-3atotal), [ValueTooLarge](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aValueTooLarge), [ValueTooLarge::field::key](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aValueTooLarge-3a-3afield-3a-3akey), [ValueTooLarge::field::len](@/reference/storage.md#api-engine-3a-3aStorageError-3a-3aValueTooLarge-3a-3afield-3a-3alen)

  </details>

- [`engine::StorageFlush`](@/reference/storage.md#api-engine-3a-3aStorageFlush)
- [`engine::StorageFlushStatus`](@/reference/storage.md#api-engine-3a-3aStorageFlushStatus): [Failed](@/reference/storage.md#api-engine-3a-3aStorageFlushStatus-3a-3aFailed), [Saved](@/reference/storage.md#api-engine-3a-3aStorageFlushStatus-3a-3aSaved), [Saving](@/reference/storage.md#api-engine-3a-3aStorageFlushStatus-3a-3aSaving)
- [`engine::StorageId`](@/reference/storage-id.md#api-engine-3a-3aStorageId): [as_str](@/reference/storage-id.md#api-engine-3a-3aStorageId-3a-3aas-5fstr), [new](@/reference/storage-id.md#api-engine-3a-3aStorageId-3a-3anew), [unset](@/reference/storage-id.md#api-engine-3a-3aStorageId-3a-3aunset)
- [`engine::StorageStatus`](@/reference/storage.md#api-engine-3a-3aStorageStatus): [Failed](@/reference/storage.md#api-engine-3a-3aStorageStatus-3a-3aFailed), [Failed::field::0](@/reference/storage.md#api-engine-3a-3aStorageStatus-3a-3aFailed-3a-3afield-3a-3a0), [Saved](@/reference/storage.md#api-engine-3a-3aStorageStatus-3a-3aSaved), [Saving](@/reference/storage.md#api-engine-3a-3aStorageStatus-3a-3aSaving)
- [`engine::StoredEntries`](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries): [is_empty](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries-3a-3ais-5fempty), [iter](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries-3a-3aiter), [len](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries-3a-3alen), [new](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries-3a-3anew), [push](@/reference/storage-backend.md#api-engine-3a-3aStoredEntries-3a-3apush)
- [`engine::StreamPayload`](@/reference/stream-payload.md#api-engine-3a-3aStreamPayload)
- [`engine::SystemButton`](@/reference/system-button.md#api-engine-3a-3aSystemButton): [ALL](@/reference/system-button.md#api-engine-3a-3aSystemButton-3a-3aALL), [Back](@/reference/system-button.md#api-engine-3a-3aSystemButton-3a-3aBack), [Menu](@/reference/system-button.md#api-engine-3a-3aSystemButton-3a-3aMenu), [index](@/reference/system-button.md#api-engine-3a-3aSystemButton-3a-3aindex)
- [`engine::SystemInputSnapshot`](@/reference/system-input-snapshot.md#api-engine-3a-3aSystemInputSnapshot): [back](@/reference/system-input-snapshot.md#api-engine-3a-3aSystemInputSnapshot-3a-3aback), [button](@/reference/system-input-snapshot.md#api-engine-3a-3aSystemInputSnapshot-3a-3abutton), [menu](@/reference/system-input-snapshot.md#api-engine-3a-3aSystemInputSnapshot-3a-3amenu)
- [`engine::TextAlign`](@/reference/text-align.md#api-engine-3a-3aTextAlign): [Center](@/reference/text-align.md#api-engine-3a-3aTextAlign-3a-3aCenter), [Left](@/reference/text-align.md#api-engine-3a-3aTextAlign-3a-3aLeft), [Right](@/reference/text-align.md#api-engine-3a-3aTextAlign-3a-3aRight)
- [`engine::TextInit`](@/reference/text-init.md#api-engine-3a-3aTextInit)

  <details>
  <summary>engine::TextInit · 30 members</summary>

  [blend](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3ablend), [clear_clip](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3aclear-5fclip), [clear_color_transform](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3aclear-5fcolor-5ftransform), [clip](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3aclip), [color](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3acolor), [color_transform](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3acolor-5ftransform), [field::blend](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3ablend), [field::clip](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3aclip), [field::color](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3acolor), [field::color_transform](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3acolor-5ftransform), [field::font](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3afont), [field::font_size](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3afont-5fsize), [field::layer](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3alayer), [field::options](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3aoptions), [field::palette](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3apalette), [field::position](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3aposition), [field::scale](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3ascale), [field::text](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3atext), [field::visible](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3avisible), [field::z](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afield-3a-3az), [font_size_px](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3afont-5fsize-5fpx), [new](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3anew), [options](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3aoptions), [palette](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3apalette), [position](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3aposition), [scale](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3ascale), [scale_uniform](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3ascale-5funiform), [text](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3atext), [visible](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3avisible), [z](@/reference/text-init.md#api-engine-3a-3aTextInit-3a-3az)

  </details>

- [`engine::TextMutation`](@/reference/text-mutation.md#api-engine-3a-3aTextMutation)

  <details>
  <summary>engine::TextMutation · 18 members</summary>

  [blend](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3ablend), [clear_clip](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3aclear-5fclip), [clear_color_transform](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3aclear-5fcolor-5ftransform), [clear_palette](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3aclear-5fpalette), [clip](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3aclip), [color](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3acolor), [color_transform](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3acolor-5ftransform), [font](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3afont), [font_size_px](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3afont-5fsize-5fpx), [new](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3anew), [options](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3aoptions), [palette](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3apalette), [position](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3aposition), [scale](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3ascale), [scale_uniform](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3ascale-5funiform), [text](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3atext), [visible](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3avisible), [z](@/reference/text-mutation.md#api-engine-3a-3aTextMutation-3a-3az)

  </details>

- [`engine::TextOptions`](@/reference/text-options.md#api-engine-3a-3aTextOptions)

  <details>
  <summary>engine::TextOptions · 11 members</summary>

  [align](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3aalign), [field::align](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3afield-3a-3aalign), [field::filter](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3afield-3a-3afilter), [field::max_width](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3afield-3a-3amax-5fwidth), [field::palette_lookup_offset](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3afield-3a-3apalette-5flookup-5foffset), [field::snap](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3afield-3a-3asnap), [filter](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3afilter), [max_width](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3amax-5fwidth), [no_max_width](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3ano-5fmax-5fwidth), [palette_lookup_offset](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3apalette-5flookup-5foffset), [snap](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3asnap)

  </details>

- [`engine::TextSnap`](@/reference/text-snap.md#api-engine-3a-3aTextSnap): [Always](@/reference/text-snap.md#api-engine-3a-3aTextSnap-3a-3aAlways), [Auto](@/reference/text-snap.md#api-engine-3a-3aTextSnap-3a-3aAuto), [Never](@/reference/text-snap.md#api-engine-3a-3aTextSnap-3a-3aNever), [WhenMinified](@/reference/text-snap.md#api-engine-3a-3aTextSnap-3a-3aWhenMinified)
- [`engine::TextureBudget`](@/reference/texture-budget.md#api-engine-3a-3aTextureBudget): [DEFAULT_RESIDENT_BYTES](@/reference/texture-budget.md#api-engine-3a-3aTextureBudget-3a-3aDEFAULT-5fRESIDENT-5fBYTES), [DEFAULT_UPLOAD_BYTES_PER_FRAME](@/reference/texture-budget.md#api-engine-3a-3aTextureBudget-3a-3aDEFAULT-5fUPLOAD-5fBYTES-5fPER-5fFRAME), [field::resident_bytes](@/reference/texture-budget.md#api-engine-3a-3aTextureBudget-3a-3afield-3a-3aresident-5fbytes), [field::upload_bytes_per_frame](@/reference/texture-budget.md#api-engine-3a-3aTextureBudget-3a-3afield-3a-3aupload-5fbytes-5fper-5fframe)
- [`engine::TextureFilter`](@/reference/texture-filter.md#api-engine-3a-3aTextureFilter): [Linear](@/reference/texture-filter.md#api-engine-3a-3aTextureFilter-3a-3aLinear), [Nearest](@/reference/texture-filter.md#api-engine-3a-3aTextureFilter-3a-3aNearest)
- [`engine::TextureWrap`](@/reference/texture-wrap.md#api-engine-3a-3aTextureWrap): [ClampToEdge](@/reference/texture-wrap.md#api-engine-3a-3aTextureWrap-3a-3aClampToEdge), [Repeat](@/reference/texture-wrap.md#api-engine-3a-3aTextureWrap-3a-3aRepeat)
- [`engine::Transform2D`](@/reference/transform2-d.md#api-engine-3a-3aTransform2D)

  <details>
  <summary>engine::Transform2D · 13 members</summary>

  [field::m11](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3afield-3a-3am11), [field::m12](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3afield-3a-3am12), [field::m21](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3afield-3a-3am21), [field::m22](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3afield-3a-3am22), [field::tx](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3afield-3a-3atx), [field::ty](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3afield-3a-3aty), [identity](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3aidentity), [rotation](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3arotation), [scale](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3ascale), [scale_uniform](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3ascale-5funiform), [skew](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3askew), [transform_point](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3atransform-5fpoint), [translation](@/reference/transform2-d.md#api-engine-3a-3aTransform2D-3a-3atranslation)

  </details>

- [`engine::TtfFontData`](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData)

  <details>
  <summary>engine::TtfFontData · 7 members</summary>

  [font_smoothing](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3afont-5fsmoothing), [from_bytes](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3afrom-5fbytes), [from_collection](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3afrom-5fcollection), [from_static](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3afrom-5fstatic), [has_glyph](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3ahas-5fglyph), [smoothing](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3asmoothing), [with_fallback](@/reference/ttf-font-data.md#api-engine-3a-3aTtfFontData-3a-3awith-5ffallback)

  </details>

- [`engine::UserContentImport`](@/reference/host-effect.md#api-engine-3a-3aUserContentImport): [Files](@/reference/host-effect.md#api-engine-3a-3aUserContentImport-3a-3aFiles), [Folder](@/reference/host-effect.md#api-engine-3a-3aUserContentImport-3a-3aFolder)
- [`engine::ViewportConfig`](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig)

  <details>
  <summary>engine::ViewportConfig · 8 members</summary>

  [field::projection](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3afield-3a-3aprojection), [field::size](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3afield-3a-3asize), [integer_scale](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3ainteger-5fscale), [letterbox](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3aletterbox), [offscreen_fit](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3aoffscreen-5ffit), [stretch](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3astretch), [with_projection](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3awith-5fprojection), [with_size](@/reference/viewport-config.md#api-engine-3a-3aViewportConfig-3a-3awith-5fsize)

  </details>

- [`engine::WORKER_MAILBOX_CAPACITY`](@/reference/worker-limits.md#api-engine-3a-3aWORKER-5fMAILBOX-5fCAPACITY)
- [`engine::WebHeap`](@/reference/game-config.md#api-engine-3a-3aWebHeap): [GROWS_AS_NEEDED](@/reference/game-config.md#api-engine-3a-3aWebHeap-3a-3aGROWS-5fAS-5fNEEDED), [reserve_mebibytes](@/reference/game-config.md#api-engine-3a-3aWebHeap-3a-3areserve-5fmebibytes), [reserved_bytes](@/reference/game-config.md#api-engine-3a-3aWebHeap-3a-3areserved-5fbytes)
- [`engine::WindowIcon`](@/reference/game-config.md#api-engine-3a-3aWindowIcon): [decode](@/reference/game-config.md#api-engine-3a-3aWindowIcon-3a-3adecode), [png](@/reference/game-config.md#api-engine-3a-3aWindowIcon-3a-3apng)
- [`engine::Worker`](@/reference/worker.md#api-engine-3a-3aWorker)

  <details>
  <summary>engine::Worker · 6 members</summary>

  [In](@/reference/worker.md#api-engine-3a-3aWorker-3a-3aIn), [NAME](@/reference/worker.md#api-engine-3a-3aWorker-3a-3aNAME), [Out](@/reference/worker.md#api-engine-3a-3aWorker-3a-3aOut), [Start](@/reference/worker.md#api-engine-3a-3aWorker-3a-3aStart), [receive](@/reference/worker.md#api-engine-3a-3aWorker-3a-3areceive), [start](@/reference/worker.md#api-engine-3a-3aWorker-3a-3astart)

  </details>

- [`engine::WorkerError`](@/reference/worker-handle.md#api-engine-3a-3aWorkerError)

  <details>
  <summary>engine::WorkerError · 16 members</summary>

  [Encode](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aEncode), [Encode::field::name](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aEncode-3a-3afield-3a-3aname), [Encode::field::reason](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aEncode-3a-3afield-3a-3areason), [Failed](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aFailed), [Failed::field::name](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aFailed-3a-3afield-3a-3aname), [Failed::field::reason](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aFailed-3a-3afield-3a-3areason), [InvalidRegistration](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aInvalidRegistration), [InvalidRegistration::field::0](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aInvalidRegistration-3a-3afield-3a-3a0), [MailboxFull](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aMailboxFull), [MailboxFull::field::name](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aMailboxFull-3a-3afield-3a-3aname), [NotRegistered](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aNotRegistered), [NotRegistered::field::name](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aNotRegistered-3a-3afield-3a-3aname), [SpawnFailed](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aSpawnFailed), [SpawnFailed::field::name](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aSpawnFailed-3a-3afield-3a-3aname), [SpawnFailed::field::reason](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aSpawnFailed-3a-3afield-3a-3areason), [TooManyWorkers](@/reference/worker-handle.md#api-engine-3a-3aWorkerError-3a-3aTooManyWorkers)

  </details>

- [`engine::WorkerHandle`](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle)

  <details>
  <summary>engine::WorkerHandle · 7 members</summary>

  [can_send](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3acan-5fsend), [latest](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3alatest), [messages](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3amessages), [next_message](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3anext-5fmessage), [pending](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3apending), [send](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3asend), [status](@/reference/worker-handle.md#api-engine-3a-3aWorkerHandle-3a-3astatus)

  </details>

- [`engine::WorkerMessage`](@/reference/worker.md#api-engine-3a-3aWorkerMessage)
- [`engine::WorkerRegistry`](@/reference/workers.md#api-engine-3a-3aWorkerRegistry): [add](@/reference/workers.md#api-engine-3a-3aWorkerRegistry-3a-3aadd), [add_job](@/reference/workers.md#api-engine-3a-3aWorkerRegistry-3a-3aadd-5fjob), [new](@/reference/workers.md#api-engine-3a-3aWorkerRegistry-3a-3anew)
- [`engine::WorkerStatus`](@/reference/worker-handle.md#api-engine-3a-3aWorkerStatus): [Failed](@/reference/worker-handle.md#api-engine-3a-3aWorkerStatus-3a-3aFailed), [Failed::field::0](@/reference/worker-handle.md#api-engine-3a-3aWorkerStatus-3a-3aFailed-3a-3afield-3a-3a0), [Running](@/reference/worker-handle.md#api-engine-3a-3aWorkerStatus-3a-3aRunning), [Starting](@/reference/worker-handle.md#api-engine-3a-3aWorkerStatus-3a-3aStarting)
- [`engine::Workers`](@/reference/workers.md#api-engine-3a-3aWorkers)

  <details>
  <summary>engine::Workers · 6 members</summary>

  [inline](@/reference/workers.md#api-engine-3a-3aWorkers-3a-3ainline), [pool](@/reference/workers.md#api-engine-3a-3aWorkers-3a-3apool), [pump](@/reference/workers.md#api-engine-3a-3aWorkers-3a-3apump), [run_in_background](@/reference/workers.md#api-engine-3a-3aWorkers-3a-3arun-5fin-5fbackground), [running](@/reference/workers.md#api-engine-3a-3aWorkers-3a-3arunning), [spawn](@/reference/workers.md#api-engine-3a-3aWorkers-3a-3aspawn)

  </details>

- [`engine::run`](@/reference/run.md#api-engine-3a-3arun)

## Other exports

### Types from dependencies

- [`engine::UVec2`](https://docs.rs/glam/0.30.10/glam/struct.UVec2.html) — Dependency-owned math API; engine coordinate conventions are taught with Transform2D and ViewportConfig.
- [`engine::Vec2`](https://docs.rs/glam/0.30.10/glam/struct.Vec2.html) — Dependency-owned math API; engine coordinate conventions are taught with Transform2D and ViewportConfig.
- [`engine::log`](https://docs.rs/log/0.4/log/) — Dependency-owned logging facade; the engine only installs a per-host sink, described on the HostEffect page.
- [`engine::uvec2`](https://docs.rs/glam/0.30.10/glam/fn.uvec2.html) — Dependency-owned math API; engine coordinate conventions are taught with Transform2D and ViewportConfig.
- [`engine::vec2`](https://docs.rs/glam/0.30.10/glam/fn.vec2.html) — Dependency-owned math API; engine coordinate conventions are taught with Transform2D and ViewportConfig.

### Host interfaces

- [`engine::AssetKind`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::AudioBackend`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendInstall`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendPlay`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendPlayDeferredReason`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendPlaybackEvent`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendPlaybackId`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendResume`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendSoundId`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BackendStartGate`](@/advanced/host-integration.md) — Host audio backend protocol; games use Audio and Sound.
- [`engine::BitmapFontPageTexture`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::CompletedLoad`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::CompletedLoadTx`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::DecoderRegistry`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::GlyphAtlasTexture`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::GpuCompletion`](@/advanced/host-integration.md) — Host GPU submission and fence reports; game callbacks never see them (ADR 0071).
- [`engine::GpuSubmission`](@/advanced/host-integration.md) — Host GPU submission and fence reports; game callbacks never see them (ADR 0071).
- [`engine::ImageSnapshot`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::IndexTextureSnapshot`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::InputResolver`](@/advanced/host-integration.md) — Host input sampling/validation seam; games read snapshots and declare InputConfig.
- [`engine::LoadChannels`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::LoadOperation`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::LoadRequest`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::LoadRequestRx`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::LoadedAsset`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::LoaderRoute`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::PALETTE_PAGE_SIZE`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::PalettePageTexture`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::PhysicalScissorRect`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::PixelSource`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::PointerProjectionInput`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::PresentationRect`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::ProjectionFit`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::ReadPixels`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderClipRect`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderMesh`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderPrimitive`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderPrimitiveState`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderQuad`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderSprite`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderTexture`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RenderVertex`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::RendererBackendCaps`](@/advanced/host-integration.md) — Host startup/ownership seam; see /advanced/host-integration/.
- [`engine::RendererConfig`](@/advanced/host-integration.md) — Host startup/ownership seam; see /advanced/host-integration/.
- [`engine::RequestSource`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::ScissorProjectionInput`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::SolidPaletteRows`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::TextureChanges`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::TexturePixels`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::UvRect`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::ValidatedInputConfig`](@/advanced/host-integration.md) — Host input sampling/validation seam; games read snapshots and declare InputConfig.
- [`engine::decode_font_data`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::decode_image_data`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::decode_load_request`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::decode_load_request_with_deps`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::decode_sound_data`](@/advanced/host-integration.md) — Host loading/transport protocol; games use Assets or implement Loader.
- [`engine::host`](@/advanced/host-integration.md) — Host startup/ownership seam; see /advanced/host-integration/.
- [`engine::host::MAX_FRAME_DT`](@/advanced/host-integration.md) — Host frame-timing policy: every host caps ctx.dt at this value. Games read the rule on FrameContext and FrameTime.
- [`engine::host::RuntimeBuilder`](@/advanced/host-integration.md) — Host RuntimeBuilder ownership and initialization seam; see /advanced/host-integration/.
- [`engine::host::RuntimePart`](@/advanced/host-integration.md) — Host RuntimeBuilder ownership and initialization seam; see /advanced/host-integration/.
- [`engine::host::RuntimePartAlreadyTaken`](@/advanced/host-integration.md) — Host RuntimeBuilder ownership and initialization seam; see /advanced/host-integration/.
- [`engine::project_logical_clip_to_physical_scissor`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.
- [`engine::project_presentation_pointer`](@/advanced/host-integration.md) — Host rendering extraction/presentation data; game callbacks use retained Renderer operations.

### Internal symbols

- [`engine::GenericHandleKey`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::HeldFile`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::ImageInstallStats`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::LoadDependencyRequester`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::MappedFile`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::StreamedAudioSource`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::__anyhow`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::__engine_libretro`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::__engine_native`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::__engine_wasm`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::encoded_audio_sample_rate`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::APP_SOURCE`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::DecodedImage`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::GameAdapter`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::HostAdapter`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::ImageDecodeJob`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::InlineExecutor`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::LinkEvent`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::Payload`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::PayloadKind`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::PrimitiveSink`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::QuadDraw`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::RenderPrimitiveScratch`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::RenderRun`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::RendererOutputContext`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::RunExtraction`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::RunKey`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::RunList`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::RunStamp`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::ServedSources`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::StorageDriver`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::ThreadExecutor`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::USER_SOURCE`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::WorkerExecutor`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::WorkerInstance`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::WorkerLink`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::begin_render_frame`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::check_range_start`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::complete_query`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::controller`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::controller::HostControllerFrame`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::controller::LEFT_STICK_DEADZONE`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::extract_prewarm_into`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::extract_render_primitives_into`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::extract_run_into`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::finish_storage_blocking`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::input`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::input::HostInput`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::load_storage_blocking`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::load_workers`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::load_workers::HostSources`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::load_workers::LOAD_WORKERS`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::load_workers::LoadWorkerPool`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::logging`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::logging::DEFAULT_LOG_LEVEL`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::logging::format_record`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::logging::install_logger`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::map_or_read`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::record_gpu_completion`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::record_gpu_submission`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::refresh_renderer_backend_caps_for_reset`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::render_primitives_for_host`](@/advanced/host-integration.md) — Explicitly doc(hidden) framework transport, diagnostic or host/test implementation seam; not a game-author reference construct.
- [`engine::host::repeated_part`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::HeldRumble`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::MotorLevels`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::RumbleRequest`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::amplitude_255`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::motor_level`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::take_requests`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::rumble::whole_millis`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::serve_request`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::sources`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::sources::ASSET_INDEX_FILE`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::sources::AssetIndex`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::sources::DirectorySource`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::sources::MapFile`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::sources::SubfolderSource`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::split_source`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::take_released_textures`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::take_repeat_request`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::texture_page_placements`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::thread_workers`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::threads`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::threads::end_all`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::threads::ending`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::threads::receive_within`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::host::threads::spawn`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe::PROBES_COMPILED_IN`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe::PROBE_PARTS`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe::ProbePart`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe::ProbeTotals`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe::measure`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
- [`engine::planning_probe::take_totals`](@/advanced/host-integration.md) — Explicit compiler doc(hidden) export.
