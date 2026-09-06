//! Game-facing lifecycle types shared by every host runner.
//!
//! This module defines the root `Game` contract, frame context, and top-level
//! configuration values. It should stay free of host-specific types so one game
//! implementation can compile for native, mobile, wasm, and libretro.

use std::time::Duration;

use glam::UVec2;

use crate::{
    Assets, Audio, AudioConfig, HostEffect, InputConfig, Projection, RenderStats, Renderer,
    SampledInputs,
};

pub type Result<T> = anyhow::Result<T>;

pub trait Game: Sized + 'static {
    fn config() -> GameConfig {
        GameConfig::default()
    }

    fn loaders() -> Vec<crate::BoxedLoader> {
        Vec::new()
    }

    fn new(ctx: &mut FrameContext<'_>) -> Result<Self>;

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;

    fn on_graphics_reset(&mut self, _ctx: &mut FrameContext<'_>) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameConfig {
    pub title: &'static str,
    pub internal_resolution: UVec2,
    pub projection: Projection,
    pub audio: AudioConfig,
    pub input: InputConfig,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            title: "retro-game-engine",
            internal_resolution: UVec2::new(640, 480),
            projection: Projection::Letterbox,
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }
}

#[derive(Debug)]
pub struct FrameContext<'a> {
    pub frame: u64,
    pub dt: Duration,
    pub input: &'a SampledInputs,
    pub render_stats: RenderStats,
    pub assets: &'a mut Assets,
    pub renderer: &'a mut Renderer,
    pub audio: &'a mut Audio,
    /// Requests emitted during `frame` or `on_graphics_reset` for the host to
    /// apply. Requests emitted during `new` are not supported; use `GameConfig`
    /// for initial configuration and return an error to reject startup.
    pub host_effects: &'a mut Vec<HostEffect>,
}
