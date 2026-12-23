//! Public game API and entry macro for native desktop, Android, iOS, web and
//! libretro. Host-specific runtime composition belongs in the corresponding
//! runner crate.

pub use engine_core::*;

// `run!` expands in the game's crate, which need not depend on anyhow itself.
#[doc(hidden)]
pub use anyhow as __anyhow;

#[cfg(feature = "libretro")]
#[doc(hidden)]
pub use engine_libretro as __engine_libretro;

#[cfg(all(target_arch = "wasm32", not(feature = "libretro")))]
#[doc(hidden)]
pub use engine_wasm as __engine_wasm;

#[cfg(all(
    not(target_arch = "wasm32"),
    not(feature = "libretro"),
    feature = "native"
))]
#[doc(hidden)]
pub use engine_native as __engine_native;

#[macro_export]
macro_rules! run {
    ($game:ty) => {
        #[cfg(feature = "libretro")]
        $crate::__engine_libretro::export_core!($game);

        #[cfg(feature = "libretro")]
        #[allow(dead_code)]
        fn main() {}

        #[cfg(all(target_arch = "wasm32", not(feature = "libretro")))]
        $crate::__engine_wasm::export_start!($game);

        #[cfg(all(target_arch = "wasm32", not(feature = "libretro")))]
        #[allow(dead_code)]
        fn main() {}

        // NativeActivity loads the game's cdylib and calls this symbol on the
        // activity's main thread (ADR 0024).
        #[cfg(all(target_os = "android", not(feature = "libretro"), feature = "native"))]
        #[no_mangle]
        fn android_main(app: $crate::__engine_native::AndroidApp) {
            $crate::__engine_native::run_android::<$game>(app);
        }

        #[cfg(all(target_os = "android", not(feature = "libretro")))]
        #[allow(dead_code)]
        fn main() {}

        #[cfg(all(
            not(target_arch = "wasm32"),
            not(target_os = "android"),
            not(feature = "libretro"),
            feature = "native"
        ))]
        #[allow(dead_code)]
        fn main() -> $crate::Result<()> {
            $crate::__engine_native::run::<$game>()
        }

        #[cfg(all(
            not(target_arch = "wasm32"),
            not(target_os = "android"),
            not(feature = "libretro"),
            not(feature = "native")
        ))]
        #[allow(dead_code)]
        fn main() -> $crate::Result<()> {
            $crate::__anyhow::bail!(
                "desktop launch requires the local `native` Cargo feature, which must enable \
                 the `native` feature of the rge-engine dependency"
            )
        }
    };
}

pub mod prelude {
    pub use crate::{
        run, uvec2, vec2, ActionBinding, AlphaMode, Asset, AssetEntry, AssetEntryKind,
        AssetListing, AssetLoadFailed, AssetNotFound, AssetPath, AssetPathCase, AssetProbe,
        AssetRangePastEnd, AssetReadiness, AssetSource, AssetSourceUnavailable, Assets, Atlas,
        Audio, AudioConfig, AudioGroupId, BinaryAsset, BinaryAssetData, BinaryRange,
        BitmapFontColorMode, BitmapFontData, BitmapFontDataBuilder, BitmapFontMetrics,
        BitmapFontPageData, BitmapFontPageId, BitmapGlyph, BitmapGlyphRect, BlendMode, BoxedLoader,
        ButtonState, ClearMode, ClipRect, Color, ColorTransform, ControlEvent, ControlEventKind,
        ControllerAxis, ControllerButton, ControllerSlot, DecodedPcm, DeviceEvent, DeviceEventKind,
        DuplicateGlyphPolicy, FileBytes, Font, FontMetrics, FontSmoothing, FrameContext,
        FrameImage, FramePacing, FrameTime, FullscreenPolicy, Game, GameConfig, GrayscaleWeights,
        Handle, Image, ImageData, IndexedImage, IndexedImageData, IndexedImageView, InputBindings,
        InputCapabilities, InputConfig, InvalidLogicalViewport, ItemClip, ItemId, Job, JobId,
        JobPool, KeyboardBinding, KeyboardKey, LayerClip, LayerColor, LayerConfig, LayerId,
        LoadDeps, Loader, LoopRegion, MaskPolicy, MeshGeometry, MeshInit, MeshMutation, MeshSource,
        MeshVertex, MeshWrap, Outbox, Palette, PaletteTextModulation, PaletteVariant,
        PcmStreamConfig, PlayParams, PlaybackHandle, PlaybackStatus, PlayerButton, PlayerId,
        PointerButton, PortableControl, PresentColor, PresentFilter, Projection, RenderResolution,
        RendererBackendCaps, ResourceStatus, Rumble, RumbleEffect, ShrinkFilter, Sound,
        SoundPayload, SpriteInit, SpriteMutation, SpriteRegion, SpriteRegionRect, SpriteSheet,
        SpriteSource, Storage, StorageBackend, StorageError, StorageFlush, StorageFlushStatus,
        StorageId, StorageStatus, StreamPayload, SystemButton, TextAlign, TextInit, TextMutation,
        TextOptions, TextSnap, TextureBudget, TextureFilter, TextureWrap, Transform2D, TtfFontData,
        UVec2, Vec2, ViewportConfig, WebHeap, WindowIcon, Worker, WorkerError, WorkerHandle,
        WorkerRegistry, WorkerStatus, Workers, MAX_ACTIONS, MAX_ACTION_BINDINGS, MAX_CONTROLLERS,
        MAX_INPUT_EVENTS, MAX_KEYBOARD_BINDINGS, MAX_PLAYERS, MAX_RUMBLE_DURATION,
    };
}
