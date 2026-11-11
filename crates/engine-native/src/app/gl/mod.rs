//! Native renderer ownership wrapper around shared GL execution.
//!
//! The native runtime keeps `WindowedContext` alive and current until after this
//! renderer drops (including construction failures). Libretro uses the shared
//! executor directly and explicitly distinguishes destruction from context loss.
use engine_core::{RenderStats, Renderer, RendererBackendCaps, UVec2};
use engine_gl::LibretroGlContext;
use engine_glow::{ContextOwnership, GlowRenderer};

#[cfg(not(target_os = "ios"))]
mod context;
#[cfg(target_os = "ios")]
#[path = "context_ios.rs"]
mod context;
#[cfg(not(any(target_os = "ios", target_os = "macos")))]
mod egl_fences;
pub(crate) use context::{create_windowed_context, WindowedContext};
pub(crate) use engine_glow::GlDiagnostics as NativeGlDiagnostics;

pub(crate) struct NativeGl(Option<GlowRenderer>);

impl NativeGl {
    /// `host_fences` serve a context without GL sync objects (ADR 0071).
    pub(crate) fn new(
        gl: glow::Context,
        context_kind: LibretroGlContext,
        host_fences: Option<Box<dyn engine_glow::HostFences>>,
    ) -> anyhow::Result<Self> {
        // The only caller has just created and made WindowedContext current.
        let mut renderer = unsafe {
            GlowRenderer::new(
                gl,
                context_kind,
                ContextOwnership::Exclusive,
                UVec2::splat(u32::MAX),
            )?
        };
        if let Some(fences) = host_fences {
            renderer.offer_host_fences(fences);
        }
        Ok(Self(Some(renderer)))
    }
    /// Tell engine-core which frames the GPU finished, before the game's
    /// frame places new images (ADR 0071).
    pub(crate) fn poll_gpu_completion(&mut self, renderer: &mut Renderer) {
        // The runtime keeps the context current while the renderer lives.
        unsafe { self.renderer_mut().poll_gpu_completion(renderer) }
    }
    fn renderer(&self) -> &GlowRenderer {
        self.0.as_ref().expect("live native renderer")
    }
    fn renderer_mut(&mut self) -> &mut GlowRenderer {
        self.0.as_mut().expect("live native renderer")
    }
    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        self.renderer().backend_caps()
    }
    pub(crate) fn diagnostics(&self) -> NativeGlDiagnostics {
        self.renderer().diagnostics()
    }
    /// What the last render spent in each of its stages.
    #[cfg(feature = "frame-stages")]
    pub(crate) fn renderer_stages(&self) -> engine_glow::frame_stages::RendererStages {
        self.renderer().stages()
    }
    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        unsafe { self.renderer_mut().render(renderer, size, None) }
    }
    pub(crate) fn capture_rgba8(&self, size: UVec2) -> anyhow::Result<Vec<u8>> {
        unsafe { self.renderer().capture_rgba8(size) }
    }
    pub(crate) fn reset_cached_gpu_state(&mut self) {
        unsafe { self.renderer_mut().reset_cached_gpu_state() }
    }
}

impl Drop for NativeGl {
    fn drop(&mut self) {
        if let Some(renderer) = self.0.take() {
            // NativeRuntime declares this field before WindowedContext; locals
            // in construction likewise drop the renderer before the window.
            // If Android destroys the activity while paused, no context is
            // current here: the driver ignores these deletes (logging once),
            // and the process exits right after (`run_android`).
            unsafe { renderer.delete_with_current_context() };
        }
    }
}
