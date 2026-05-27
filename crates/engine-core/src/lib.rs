//! Public framework surface for the portable engine core.
//!
//! This root stays as the compatibility import surface for game code and host
//! runners. Implementation lives in private modules split by subsystem so the
//! public API can remain easy to find without growing one monolithic file.

pub mod host;

mod assets;
mod audio;
mod audio_decode;
mod effects;
mod font;
mod game;
mod image;
mod input;
mod loading;
mod renderer;
mod resources;
mod text;
mod transform;

pub use assets::Assets;
pub use audio::{
    Audio, AudioBackend, AudioConfig, AudioGroupId, BackendInstall, BackendPlay, BackendPlaybackId,
    BackendSoundId, DecodedPcm, PlayParams, PlaybackHandle, Sound, SoundData, SoundPayload,
    StreamedAudioSource,
};
pub use effects::HostEffect;
pub use font::{Font, FontData, TtfFontData};
pub use game::{FrameContext, Game, GameConfig, Result};
pub use glam::{uvec2, vec2, UVec2, Vec2};
pub use image::{Image, ImageData, ImageSnapshot};
pub use input::{
    ActionInputSnapshot, ButtonState, InputBinding, InputConfig, InputResolver, PlayerButton,
    PlayerInputSet, PlayerInputSnapshot, PointerButton, PointerInputSnapshot, PortableControl,
    SampledInputs, SystemButton, SystemInputSnapshot, TextInputSnapshot, PLAYER_SLOTS,
};
pub use loading::{
    decode_font_data, decode_image_data, decode_load_request, decode_sound_data, AssetKind,
    BoxedLoader, CompletedLoad, CompletedLoadTx, LoadChannels, LoadDeps, LoadRequest,
    LoadRequestRx, LoadedAsset, Loader, ReadSeek, StreamPayload,
};
pub use renderer::{
    Atlas, AtlasRegion, AtlasRegionRect, BlendMode, ClipRect, Color, GlyphAtlasTexture, HandleKind,
    IndexedImage, IndexedImageData, ItemClip, ItemId, LayerClip, LayerConfig, LayerId, MaskPolicy,
    MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex, Palette, PaletteVariant,
    RenderClipRect, RenderMesh, RenderPath, RenderPrimitive, RenderPrimitiveState, RenderQuad,
    RenderSprite, RenderStats, RenderTexture, RenderVertex, Renderer, RendererBackendCaps,
    RendererConfig, ResourceStatus, SpriteInit, SpriteMutation, SpriteSource, StaleHandle,
    TextureFilter, TextureWrap, ViewportConfig,
};
pub use text::{TextAlign, TextInit, TextMutation, TextOptions, TextSnap};
pub use transform::Transform2D;

#[cfg(test)]
mod audio_decode_tests;
#[cfg(test)]
mod tests;
