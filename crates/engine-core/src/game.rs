//! Game-facing lifecycle types shared by every host runner.
//!
//! This module defines the root `Game` contract, frame context, and top-level
//! configuration values. It should stay free of host-specific types so one game
//! implementation can compile for native desktop, Android, web (wasm), and
//! libretro.

use std::time::Duration;

use glam::UVec2;

use crate::{
    AssetPathCase, Assets, Audio, AudioConfig, FrameTime, FullscreenPolicy, HostEffect,
    InputBindings, InputConfig, PresentFilter, Projection, RenderResolution, RenderStats, Renderer,
    Rumble, SampledInputs, Storage, StorageBackend, StorageId, TextureBudget, WebHeap, WindowIcon,
    WorkerRegistry, Workers,
};

pub type Result<T> = anyhow::Result<T>;

pub trait Game: Sized + 'static {
    fn config() -> GameConfig {
        GameConfig::default()
    }

    fn loaders() -> Vec<crate::BoxedLoader> {
        Vec::new()
    }

    /// Where saved data lives. `None` uses the host default: files in the
    /// user's data directory on desktop, the frontend save directory on
    /// libretro, and IndexedDB in the browser.
    fn storage() -> Option<Box<dyn StorageBackend>> {
        None
    }

    /// Workers and jobs this game can start through `ctx.workers`. Every
    /// host builds workers from this list, including a Web Worker that runs
    /// its own copy of the game, so keep it free of side effects.
    fn workers(_registry: &mut WorkerRegistry) {}

    fn new(ctx: &mut FrameContext<'_>) -> Result<Self>;

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;

    fn on_graphics_reset(&mut self, _ctx: &mut FrameContext<'_>) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameConfig {
    pub title: &'static str,
    /// The window's icon, on Windows and on Linux with X11. An app's icon
    /// comes from its package instead.
    pub icon: Option<WindowIcon>,
    pub internal_resolution: UVec2,
    pub projection: Projection,
    pub audio: AudioConfig,
    pub input: InputConfig,
    /// Identity for saved data; unset disables `ctx.storage` writes. It
    /// also names the game's `user://` directory under libretro.
    pub storage_id: StorageId,
    /// How asset paths match stored names. `Insensitive` suits content
    /// authored on Windows.
    pub asset_path_case: AssetPathCase,
    /// Whether hosts rasterize at the output's resolution or at the
    /// logical size; `Renderer::set_render_resolution` changes it later.
    pub render_resolution: RenderResolution,
    /// How hosts scale the offscreen image onto the output;
    /// `Renderer::set_present_filter` changes it later.
    pub present_filter: PresentFilter,
    /// How much texture data hosts upload per frame and keep on the GPU;
    /// `Renderer::set_texture_budget` changes it later.
    pub texture_budget: TextureBudget,
    /// Whether hosts make the game fullscreen without `HostEffect::SetFullscreen`:
    /// `on_touchscreens()` and `on_televisions()` enter it in those browsers.
    pub fullscreen: FullscreenPolicy,
    /// How much WebAssembly memory the web host reserves at startup, so the
    /// game's loading doesn't grow it in many small steps; other hosts
    /// ignore it.
    pub web_heap: WebHeap,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            title: "retro-game-engine",
            icon: None,
            internal_resolution: UVec2::new(640, 480),
            projection: Projection::Letterbox,
            audio: AudioConfig::default(),
            input: InputConfig::default(),
            storage_id: StorageId::unset(),
            asset_path_case: AssetPathCase::Exact,
            render_resolution: RenderResolution::Output,
            present_filter: PresentFilter::Nearest,
            texture_budget: TextureBudget::default(),
            fullscreen: FullscreenPolicy::WHEN_ASKED,
            web_heap: WebHeap::GROWS_AS_NEEDED,
        }
    }
}

#[derive(Debug)]
pub struct FrameContext<'a> {
    pub frame: u64,
    /// Frame step, capped at `host::MAX_FRAME_DT`. Variable-rate hosts
    /// reset after a hidden or suspended gap. The first game frame can
    /// have a nonzero step in a browser while startup waits for storage.
    /// Fixed-rate hosts supply their fixed step from the first frame.
    pub dt: Duration,
    /// Monotonic and wall-clock time, and how the host paces frames.
    pub time: FrameTime,
    /// True while the game's window or page has focus and is visible.
    /// Libretro is always focused. The engine never pauses on focus loss;
    /// the game decides.
    pub focused: bool,
    /// How many bytes of memory the game could allocate when it was built, on a
    /// host whose memory for that has a fixed size; `None` elsewhere. It is
    /// the same in every call, for planning caches and what to load, and leaves
    /// nothing aside: keep some for what the plan does not count. Images on the
    /// GPU are not part of it.
    pub available_heap_bytes: Option<u64>,
    pub input: &'a SampledInputs,
    /// Keyboard bindings and controller assignment; changes apply from the
    /// next frame's input.
    pub input_bindings: &'a mut InputBindings,
    /// Controller rumble requests, applied after the frame; the last request
    /// for a slot in a frame wins.
    pub rumble: &'a mut Rumble,
    pub render_stats: RenderStats,
    pub assets: &'a mut Assets,
    pub renderer: &'a mut Renderer,
    pub audio: &'a mut Audio,
    /// Saved game data, loaded before `Game::new`.
    pub storage: &'a mut Storage,
    /// Background workers registered in `Game::workers`.
    pub workers: &'a mut Workers,
    /// Requests emitted during `frame` or `on_graphics_reset` for the host to
    /// apply. Requests emitted during `new` are not supported; use `GameConfig`
    /// for initial configuration and return an error to reject startup.
    pub host_effects: &'a mut Vec<HostEffect>,
}
