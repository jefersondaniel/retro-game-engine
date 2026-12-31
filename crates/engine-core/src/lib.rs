//! Public framework surface for the portable engine core.
//!
//! This root stays as the compatibility import surface for game code and host
//! runners. Implementation lives in private modules split by subsystem so the
//! public API can remain easy to find without growing one monolithic file.

pub mod host;
/// Time spent rebuilding layer runs, for measuring tools. Not an API.
#[doc(hidden)]
pub mod planning_probe;

mod assets;
mod audio;
mod audio_decode;
mod audio_probe;
mod effects;
mod font;
mod game;
mod generic_assets;
mod grey_texels;
mod image;
mod input;
mod loading;
mod renderer;
mod resources;
mod storage;
mod text;
mod texture_pixels;
mod time;
mod transform;
mod web_heap;
mod window_icon;
mod worker;

pub use assets::Assets;
pub use audio::{
    Audio, AudioBackend, AudioConfig, AudioGroupId, BackendInstall, BackendPlay,
    BackendPlayDeferredReason, BackendPlaybackEvent, BackendPlaybackId, BackendResume,
    BackendSoundId, BackendStartGate, DecodedPcm, LoopRegion, PcmStreamConfig, PlayParams,
    PlaybackHandle, PlaybackStatus, Sound, SoundData, SoundPayload, StreamedAudioSource,
};
#[doc(hidden)]
pub use audio_probe::encoded_audio_sample_rate;
pub use effects::{FrameStageSampling, FullscreenPolicy, HostEffect, UserContentImport};
pub(crate) use font::FontPayload;
pub use font::{
    BitmapFontColorMode, BitmapFontData, BitmapFontDataBuilder, BitmapFontMetrics,
    BitmapFontPageData, BitmapFontPageId, BitmapGlyph, BitmapGlyphRect, DuplicateGlyphPolicy, Font,
    FontSmoothing, PaletteTextModulation, TtfFontData,
};
pub use game::{FrameContext, Game, GameConfig, Result};
#[doc(hidden)]
pub use generic_assets::GenericHandleKey;
#[doc(hidden)]
pub use generic_assets::HeldFile;
pub use generic_assets::{
    Asset, AssetRead, AssetReadiness, BinaryAsset, BinaryAssetData, BinaryAssetMapped,
    BinaryAssetTaken, Handle,
};
pub use glam::{uvec2, vec2, UVec2, Vec2};
pub use image::{AlphaMode, Image, ImageData, ImageSnapshot, ShrinkFilter};
pub use input::{
    ActionBinding, ActionInputSnapshot, ButtonState, ControlEvent, ControlEventKind,
    ControllerAxis, ControllerButton, ControllerSet, ControllerSlot, ControllerSnapshot,
    DeviceEvent, DeviceEventKind, InputBindings, InputCapabilities, InputConfig, InputResolver,
    KeyboardBinding, KeyboardKey, KeyboardSnapshot, PlayerButton, PlayerId, PlayerInputSet,
    PlayerInputSnapshot, PointerButton, PointerInputSnapshot, PortableControl, Rumble,
    RumbleEffect, SampledInputs, SystemButton, SystemInputSnapshot, ValidatedInputConfig,
    MAX_ACTIONS, MAX_ACTION_BINDINGS, MAX_CONTROLLERS, MAX_INPUT_EVENTS, MAX_KEYBOARD_BINDINGS,
    MAX_PLAYERS, MAX_RUMBLE_DURATION,
};
#[doc(hidden)]
pub use loading::MappedFile;
pub use loading::{
    decode_font_data, decode_image_data, decode_load_request, decode_load_request_with_deps,
    decode_sound_data, AssetEntry, AssetEntryKind, AssetKind, AssetListing, AssetLoadFailed,
    AssetNotFound, AssetPath, AssetPathCase, AssetProbe, AssetRangePastEnd, AssetSource,
    AssetSourceUnavailable, BinaryRange, BoxedLoader, CompletedLoad, CompletedLoadTx,
    DecoderRegistry, DuplicateLoaderRegistration, FileBytes, InvalidAssetPath, LoadChannels,
    LoadDependencyRequester, LoadDeps, LoadOperation, LoadRequest, LoadRequestRx, LoadedAsset,
    Loader, LoaderRoute, MissingLoader, ReadSeek, RequestSource, StreamPayload,
};
/// The `log` facade: log with `engine::log::warn!(...)` and the host shows it
/// where its platform keeps logs.
pub use log;
pub use renderer::{
    project_logical_clip_to_physical_scissor, project_presentation_pointer, Atlas, AtlasAdmission,
    AtlasConfig, AtlasMemory, AtlasPageId, AtlasPageMemory, BitmapFontPageTexture, BlendMode,
    BlendWeight, ClearMode, ClipRect, Color, ColorTransform, FontMetrics, FrameImage,
    GlyphAtlasTexture, GpuCompletion, GpuSubmission, GrayscaleWeights, HandleKind,
    ImageInstallStats, IndexTextureSnapshot, IndexedImage, IndexedImageData, IndexedImageView,
    InvalidLogicalViewport, ItemClip, ItemId, LayerClip, LayerColor, LayerConfig, LayerId,
    MaskPolicy, MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex, MeshWrap, Palette,
    PaletteMemory, PalettePageTexture, PaletteVariant, PhysicalScissorRect, PointerProjectionInput,
    PresentColor, PresentFilter, PresentationRect, Projection, ProjectionFit, RenderClipRect,
    RenderMesh, RenderPrimitive, RenderPrimitiveState, RenderPrimitiveStats, RenderQuad,
    RenderResolution, RenderSprite, RenderStats, RenderTexture, RenderVertex, Renderer,
    RendererBackendCaps, RendererConfig, ResourceStatus, ScissorProjectionInput, SolidPaletteRows,
    SpriteInit, SpriteMutation, SpriteRegion, SpriteRegionRect, SpriteSheet, SpriteSource,
    StaleHandle, TextureBudget, TextureChanges, TextureFilter, TextureWrap, UvRect, ViewportConfig,
    PALETTE_PAGE_SIZE,
};
#[cfg(not(target_arch = "wasm32"))]
pub use storage::FileStorage;
pub use storage::{
    MemoryStorage, Storage, StorageBackend, StorageChange, StorageChanges, StorageError,
    StorageFlush, StorageFlushStatus, StorageId, StorageStatus, StoredEntries, MAX_STORAGE_KEY_LEN,
    MAX_STORAGE_TOTAL_BYTES, MAX_STORAGE_VALUE_BYTES,
};
pub use text::{TextAlign, TextInit, TextMutation, TextOptions, TextSnap};
pub use texture_pixels::{PixelSource, ReadPixels, TexturePixels};
pub use time::{FramePacing, FrameTime};
pub use transform::Transform2D;
pub use web_heap::WebHeap;
pub use window_icon::WindowIcon;

#[cfg(test)]
mod allocation_counter;

#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: allocation_counter::CountingAllocator =
    allocation_counter::CountingAllocator;

#[cfg(test)]
pub(crate) fn test_assets() -> Assets {
    host::RuntimeBuilder::new()
        .expect("test runtime owner")
        .take_assets()
        .expect("test assets")
}

#[cfg(test)]
pub(crate) fn test_renderer(config: RendererConfig) -> Result<Renderer> {
    host::RuntimeBuilder::new()?.take_renderer(config)
}

#[cfg(test)]
pub(crate) fn test_audio(config: AudioConfig) -> Result<Audio> {
    host::RuntimeBuilder::new()?.take_audio(config)
}

#[cfg(test)]
pub(crate) fn test_audio_with_backend(
    config: AudioConfig,
    backend: Box<dyn AudioBackend>,
) -> Result<Audio> {
    host::RuntimeBuilder::new()?.take_audio_with_backend(config, backend)
}

#[cfg(test)]
mod audio_decode_tests;
#[cfg(test)]
mod audio_tests;
#[cfg(test)]
mod image_readiness_tests;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod loading_tests;
#[cfg(test)]
mod resource_ownership_tests;
#[cfg(test)]
mod tests;
pub use worker::{
    Job, JobId, JobPool, Outbox, Worker, WorkerError, WorkerHandle, WorkerMessage, WorkerRegistry,
    WorkerStatus, Workers, MAX_WORKERS, WORKER_MAILBOX_CAPACITY,
};
