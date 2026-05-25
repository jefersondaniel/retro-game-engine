use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

pub mod host;

pub type Result<T> = anyhow::Result<T>;

pub trait Game: Sized + 'static {
    fn config() -> GameConfig {
        GameConfig::default()
    }

    fn loaders() -> Vec<BoxedLoader> {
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
    pub internal_resolution: (u32, u32),
    pub audio: AudioConfig,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            title: "retro-game-engine",
            internal_resolution: (640, 480),
            audio: AudioConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
        }
    }
}

#[derive(Debug)]
pub struct FrameContext<'a> {
    pub frame: u64,
    pub dt: Duration,
    pub input: &'a SampledInputs,
    pub assets: &'a mut Assets,
    pub renderer: &'a mut Renderer,
    pub audio: &'a mut Audio,
    pub host_effects: &'a mut Vec<HostEffect>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SampledInputs {
    pub system: SystemInputSnapshot,
    pub players: PlayerInputSet,
    pub pointer: PointerInputSnapshot,
    pub text: TextInputSnapshot,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SystemInputSnapshot {
    start_pressed: bool,
}

impl SystemInputSnapshot {
    pub fn start_pressed(&self) -> bool {
        self.start_pressed
    }

    pub fn set_start_pressed(&mut self, pressed: bool) {
        self.start_pressed = pressed;
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PlayerInputSet;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PointerInputSnapshot;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct TextInputSnapshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEffect {
    RequestQuit,
    RequestOutputSize { width: u32, height: u32 },
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
}

#[derive(Debug, Clone)]
pub struct BoxedLoader;

#[derive(Debug, Default)]
pub struct Assets;

impl Assets {
    pub fn new() -> Self {
        Self
    }

    pub fn register_boxed(&mut self, _loader: BoxedLoader) {}

    pub fn prepare(&mut self) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug)]
pub struct Renderer {
    clear_color: Color,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Renderer {
    pub fn new(config: RendererConfig) -> Result<Self> {
        Ok(Self {
            clear_color: config.clear_color,
            _not_send_sync: PhantomData,
        })
    }

    pub fn clear_color(&self) -> Color {
        self.clear_color
    }

    pub fn set_clear_color(&mut self, color: Color) {
        self.clear_color = color;
    }

    pub fn prepare(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn rebuild_gpu_state_from_cpu_mirrors(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn render(&mut self) -> Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RendererConfig {
    pub viewport: ViewportConfig,
    pub clear_color: Color,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            viewport: ViewportConfig::default(),
            clear_color: Color::rgb(0.05, 0.06, 0.08),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportConfig {
    pub size: (u32, u32),
}

impl Default for ViewportConfig {
    fn default() -> Self {
        Self { size: (640, 480) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }
}

#[derive(Debug)]
pub struct Audio {
    config: AudioConfig,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Audio {
    pub fn new(config: AudioConfig) -> Result<Self> {
        Ok(Self {
            config,
            _not_send_sync: PhantomData,
        })
    }

    pub fn config(&self) -> AudioConfig {
        self.config
    }

    pub fn prepare(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{GameAdapter, HostAdapter};

    struct TestGame {
        frames: u64,
    }

    impl Game for TestGame {
        fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
            ctx.renderer.set_clear_color(Color::rgb(0.1, 0.2, 0.3));
            Ok(Self { frames: 0 })
        }

        fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> Result<()> {
            self.frames += 1;
            Ok(())
        }
    }

    #[test]
    fn adapter_constructs_and_frames_game() -> Result<()> {
        let input = SampledInputs::default();
        let mut assets = Assets::new();
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let mut audio = Audio::new(AudioConfig::default())?;
        let mut effects = Vec::new();
        let mut ctx = FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            input: &input,
            assets: &mut assets,
            renderer: &mut renderer,
            audio: &mut audio,
            host_effects: &mut effects,
        };
        let mut adapter = GameAdapter::<TestGame>::new(&mut ctx)?;
        adapter.frame(&mut ctx)?;
        assert_eq!(ctx.renderer.clear_color(), Color::rgb(0.1, 0.2, 0.3));
        Ok(())
    }
}
