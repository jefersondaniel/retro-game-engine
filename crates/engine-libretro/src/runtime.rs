//! One thread-affine game session driven by frontend callbacks.
//!
//! The core proxy owns negotiation; this module owns engine state and frame
//! ordering. GPU objects are optional across loss/reset and never deleted by Drop.
use crate::{
    audio::{AudioPump, FPS},
    input::Input,
    loader::LoadPump,
};
use engine_core::{
    host::{refresh_renderer_backend_caps_for_reset, GameAdapter, HostAdapter, RuntimeBuilder},
    *,
};
use engine_glow::{ContextOwnership, GlowRenderer};
use glow::HasContext;
use libretro::{ControllerDevice, Runtime};
use std::{path::PathBuf, time::Duration};

pub(crate) const MAX_GEOMETRY: u32 = 2048;
pub(crate) struct Session<G: Game> {
    adapter: GameAdapter<G>,
    assets: Assets,
    loader: LoadPump,
    renderer: Renderer,
    audio: Audio,
    audio_pump: AudioPump,
    input_source: Input,
    resolver: InputResolver,
    raw: SampledInputs,
    input: SampledInputs,
    effects: Vec<HostEffect>,
    frame: u64,
    stats: RenderStats,
    gl: Option<GlowRenderer>,
    geometry: UVec2,
}
impl<G: Game> Session<G> {
    pub fn new(config: GameConfig, root: PathBuf, gl: GlowRenderer) -> anyhow::Result<Self> {
        let result = (|| {
            let input_config = config.input.validate()?;
            let audio_pump = AudioPump::new(config.audio)?;
            let mut builder = RuntimeBuilder::new()?;
            let mut assets = builder.take_assets()?;
            for loader in G::loaders() {
                assets.register_boxed(loader)?;
            }
            let channels = assets
                .load_channels()
                .ok_or_else(|| anyhow::anyhow!("load channels already taken"))?;
            let deps = assets.dependency_requester();
            let mut renderer = builder.take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: config.internal_resolution,
                    projection: config.projection,
                },
                backend_caps: gl.backend_caps(),
                ..Default::default()
            })?;
            let mut audio = builder.take_audio_with_backend(
                config.audio,
                Box::new(engine_audio::SoftwareAudioBackend::new(config.audio)?),
            )?;
            let input = SampledInputs::empty_for_host_config(&input_config);
            let mut effects = Vec::new();
            let adapter = GameAdapter::<G>::new(&mut FrameContext {
                frame: 0,
                dt: Duration::ZERO,
                input: &input,
                render_stats: RenderStats::default(),
                assets: &mut assets,
                renderer: &mut renderer,
                audio: &mut audio,
                host_effects: &mut effects,
            })?;
            // Construction effects are unsupported; startup uses GameConfig.
            effects.clear();
            Ok(Self {
                adapter,
                assets,
                loader: LoadPump::new(root, channels, deps),
                renderer,
                audio,
                audio_pump,
                input_source: Input::new(&input_config),
                resolver: InputResolver::new(&input_config),
                raw: SampledInputs::empty_for_host_config(&input_config),
                input,
                effects,
                frame: 0,
                stats: RenderStats::default(),
                gl: None,
                geometry: config.internal_resolution,
            })
        })();
        match result {
            Ok(mut session) => {
                session.gl = Some(gl);
                Ok(session)
            }
            Err(error) => {
                unsafe {
                    gl.delete_with_current_context();
                }
                Err(error)
            }
        }
    }
    pub fn has_graphics(&self) -> bool {
        self.gl.is_some()
    }
    pub fn abandon_graphics(&mut self) {
        if let Some(gl) = self.gl.take() {
            gl.abandon_after_context_loss();
        }
    }
    pub fn destroy_graphics(&mut self) {
        if let Some(gl) = self.gl.take() {
            unsafe {
                gl.delete_with_current_context();
            }
        }
    }
    pub fn reset_graphics(&mut self, gl: GlowRenderer) -> anyhow::Result<()> {
        self.abandon_graphics();
        if let Err(error) =
            refresh_renderer_backend_caps_for_reset(&mut self.renderer, gl.backend_caps())
        {
            unsafe {
                gl.delete_with_current_context();
            }
            return Err(error);
        }
        self.gl = Some(gl);
        self.effects.clear();
        self.adapter.on_graphics_reset(&mut FrameContext {
            frame: self.frame,
            dt: Duration::ZERO,
            input: &self.input,
            render_stats: self.stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            host_effects: &mut self.effects,
        })?;
        Ok(())
    }
    pub fn tick(
        &mut self,
        rt: &mut Runtime<'_>,
        devices: &[ControllerDevice],
    ) -> anyhow::Result<()> {
        if self.gl.is_none() {
            return Ok(());
        }
        self.input_source
            .sample(rt, devices, self.renderer.viewport().size, &mut self.raw);
        self.resolver.resolve_into(&self.raw, &mut self.input);
        self.loader.advance();
        self.assets.prepare()?;
        self.assets.prepare_renderer(&mut self.renderer)?;
        self.assets.prepare_audio(&mut self.audio)?;
        self.renderer.prepare()?;
        self.audio.prepare()?;
        self.adapter.frame(&mut FrameContext {
            frame: self.frame,
            dt: Duration::from_secs_f64(1.0 / FPS as f64),
            input: &self.input,
            render_stats: self.stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            host_effects: &mut self.effects,
        })?;
        self.audio_pump.fill(&mut self.audio);
        self.audio_pump
            .submit(|samples| rt.audio_sample_batch(samples));
        let size = self.renderer.viewport().size;
        if size != self.geometry {
            anyhow::ensure!(
                rt.set_geometry(crate::geometry(size)),
                "frontend rejected logical geometry change"
            );
            self.geometry = size;
        }
        let fbo = rt
            .current_framebuffer()
            .ok_or_else(|| anyhow::anyhow!("frontend current framebuffer callback unavailable"))?;
        self.stats = unsafe {
            self.gl
                .as_mut()
                .unwrap()
                .render(&mut self.renderer, size, Some(fbo))?
        };
        rt.video_refresh_hw(size.x, size.y, 0);
        let mut reset = false;
        for effect in self.effects.drain(..) {
            match effect {
                HostEffect::RequestQuit => {
                    rt.environment().shutdown();
                }
                HostEffect::ReportError(message) => {
                    rt.logger().error(&message);
                    rt.set_message(message, 180);
                }
                HostEffect::RequestGraphicsReset => reset = true,
                HostEffect::RequestOutputSize { .. } | HostEffect::SetWindowTitle(_) => {}
            }
        }
        if reset {
            self.destroy_graphics();
            let gl = create_graphics(rt)?;
            self.reset_graphics(gl)?;
        }
        if self.audio_pump.dropped > 0 && self.frame % 600 == 0 {
            rt.logger().warn(format!(
                "libretro audio frontend backlog dropped {} samples",
                self.audio_pump.dropped
            ));
        }
        self.frame = self.frame.saturating_add(1);
        Ok(())
    }
}
pub(crate) fn create_graphics(rt: &mut Runtime<'_>) -> anyhow::Result<GlowRenderer> {
    let mut gl = unsafe {
        glow::Context::from_loader_function(|name| {
            rt.hw_proc_address(name).unwrap_or(std::ptr::null())
        })
    };
    let version = gl.version();
    if let Some(alias) = divisor_alias(
        version.major,
        version.minor,
        version.is_embedded,
        |extension| gl.supported_extensions().contains(extension),
    ) {
        // EGL may return a non-null unsupported core symbol. Select the
        // advertised extension explicitly, rather than falling back on null.
        let address = rt.hw_proc_address(alias).map_err(anyhow::Error::msg)?;
        anyhow::ensure!(!address.is_null(), "advertised GL extension lacks {alias}");
        gl = unsafe {
            glow::Context::from_loader_function(|name| {
                if name == "glVertexAttribDivisor" {
                    address
                } else {
                    rt.hw_proc_address(name).unwrap_or(std::ptr::null())
                }
            })
        };
    }
    let version = gl.version();
    let context = if version.is_embedded {
        if version.major >= 3 {
            engine_gl::LibretroGlContext::OpenGlEs3
        } else {
            engine_gl::LibretroGlContext::OpenGlEs2
        }
    } else {
        engine_gl::LibretroGlContext::OpenGL
    };
    rt.logger()
        .info(format!("retro-game-engine GL context: {version:?}"));
    unsafe {
        GlowRenderer::new(
            gl,
            context,
            ContextOwnership::Shared,
            UVec2::splat(MAX_GEOMETRY),
        )
    }
}

// Glow calls the unsuffixed divisor entry point even on extension-only GL.
// A baseline context without instancing keeps this entry point unused.
fn divisor_alias(
    major: u32,
    minor: u32,
    embedded: bool,
    has_extension: impl Fn(&str) -> bool,
) -> Option<&'static str> {
    if (embedded && major >= 3) || (!embedded && (major, minor) >= (3, 3)) {
        return None;
    }
    [
        ("GL_ARB_instanced_arrays", "glVertexAttribDivisorARB"),
        ("GL_EXT_instanced_arrays", "glVertexAttribDivisorEXT"),
        ("GL_ANGLE_instanced_arrays", "glVertexAttribDivisorANGLE"),
    ]
    .into_iter()
    .find_map(|(extension, symbol)| has_extension(extension).then_some(symbol))
}

#[cfg(test)]
mod graphics_proc_tests {
    use super::divisor_alias;

    #[test]
    fn extension_entry_point_is_selected_by_capability_not_pointer_availability() {
        for (extension, symbol) in [
            ("GL_ARB_instanced_arrays", "glVertexAttribDivisorARB"),
            ("GL_EXT_instanced_arrays", "glVertexAttribDivisorEXT"),
            ("GL_ANGLE_instanced_arrays", "glVertexAttribDivisorANGLE"),
        ] {
            assert_eq!(
                divisor_alias(2, 0, true, |name| name == extension),
                Some(symbol)
            );
            assert_eq!(
                divisor_alias(2, 1, false, |name| name == extension),
                Some(symbol)
            );
            assert_eq!(divisor_alias(3, 0, true, |name| name == extension), None);
            assert_eq!(divisor_alias(3, 3, false, |name| name == extension), None);
        }
        assert_eq!(divisor_alias(2, 0, true, |_| false), None);
    }
}
