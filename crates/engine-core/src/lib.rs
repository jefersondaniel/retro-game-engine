//! Public framework surface for the portable engine core.
//!
//! This root stays as the compatibility import surface for game code and host
//! runners. Implementation lives in private modules split by subsystem so the
//! public API can remain easy to find without growing one monolithic file.

pub mod host;

mod assets;
mod audio;
mod effects;
mod game;
mod image;
mod input;
mod loading;
mod renderer;

pub use assets::Assets;
pub use audio::{
    Audio, AudioBackend, AudioConfig, AudioGroupId, BackendInstall, BackendPlay, BackendPlaybackId,
    BackendSoundId, DecodedPcm, PlayParams, PlaybackHandle, Sound, SoundData, SoundPayload,
};
pub use effects::HostEffect;
pub use game::{FrameContext, Game, GameConfig, Result};
pub use image::{Image, ImageData};
pub use input::{
    ActionInputSnapshot, ButtonState, InputBinding, InputConfig, InputResolver, PlayerButton,
    PlayerInputSet, PlayerInputSnapshot, PointerButton, PointerInputSnapshot, PortableControl,
    SampledInputs, SystemButton, SystemInputSnapshot, TextInputSnapshot, PLAYER_SLOTS,
};
pub use loading::{
    decode_image_data, decode_load_request, decode_sound_data, AssetKind, BoxedLoader,
    CompletedLoad, CompletedLoadTx, LoadChannels, LoadDeps, LoadRequest, LoadRequestRx,
    LoadedAsset, Loader, ReadSeek, StreamPayload,
};
pub use renderer::{
    Atlas, AtlasRegion, AtlasRegionRect, Color, HandleKind, ItemId, LayerConfig, LayerId,
    RenderSprite, Renderer, RendererConfig, SpriteInit, SpriteMutation, SpriteSource, StaleHandle,
    ViewportConfig,
};

#[cfg(test)]
mod tests;
