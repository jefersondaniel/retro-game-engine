//! A window drawn on the CPU: the engine's CPU renderer, and `softbuffer` to
//! put its picture on a plain winit window (ADR 0095). Desktop only.
//!
//! No OpenGL is touched, which is what lets this start where OpenGL cannot.
//! The picture is kept in an `engine_soft::Image` at the size the game's
//! render resolution asks for, and every frame it is copied to the window's
//! buffer: scaled to the window, with the bars and the present colour, as the
//! GL host's present step does. Texture and present filtering are nearest.
//!
//! Pacing. `softbuffer` has no vsync. On Wayland the compositor's frame
//! callback paces frames, which winit ties to redraws once it is told a
//! frame is about to be shown (`pre_present_notify`). Everywhere else, and
//! while a Wayland window has no size and so nothing is shown, the runtime's
//! frame limiter holds frames to the display's refresh rate.
//!
//! What belongs elsewhere: choosing this over OpenGL (`graphics.rs`), and
//! drawing (`engine-soft`).

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Duration;

use anyhow::Context as _;
use engine_core::{
    Color, PhysicalScissorRect, PresentColor, RenderStats, Renderer, RendererBackendCaps, UVec2,
};
use engine_soft::{Image, PixelOrder, Presenter, SoftRenderer};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes, WindowId};

use super::frame_pacing::refresh_interval;

/// Where the last frame drawn goes on the window, for `present`.
#[derive(Clone, Copy)]
struct Shown {
    output: UVec2,
    content: PhysicalScissorRect,
    bars: Color,
    colour: PresentColor,
}

pub(crate) struct SoftWindow {
    renderer: SoftRenderer,
    image: Image,
    presenter: Presenter,
    shown: Option<Shown>,
    /// The size the surface's buffers have; zero until the first frame.
    surface_size: UVec2,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    _context: softbuffer::Context<Rc<Window>>,
    window: Rc<Window>,
    wayland: bool,
    /// The display's frame interval, for the frame limiter.
    refresh: Duration,
    /// The last frame was committed to a Wayland compositor, whose frame
    /// callback brings the next redraw: the limiter stands aside.
    paced_by_compositor: bool,
}

fn presentation_error(action: &str, error: softbuffer::SoftBufferError) -> anyhow::Error {
    // Not `?`: the error holds a boxed error that is not `Send`.
    anyhow::anyhow!("native CPU-rendered window {action} failed: {error}")
}

impl SoftWindow {
    /// Open a window of `size` logical points, as the OpenGL path does.
    pub(crate) fn new(
        event_loop: &ActiveEventLoop,
        title: &str,
        size: UVec2,
    ) -> anyhow::Result<Self> {
        let attributes = WindowAttributes::default()
            .with_title(title)
            .with_inner_size(LogicalSize::new(size.x.max(1), size.y.max(1)));
        let window = event_loop
            .create_window(attributes)
            .context("native window creation failed")?;
        let window = Rc::new(window);
        let context = softbuffer::Context::new(Rc::clone(&window))
            .map_err(|error| presentation_error("display connection", error))?;
        let surface = softbuffer::Surface::new(&context, Rc::clone(&window))
            .map_err(|error| presentation_error("surface creation", error))?;
        let wayland = window
            .display_handle()
            .is_ok_and(|handle| matches!(handle.as_raw(), RawDisplayHandle::Wayland(_)));
        let mut renderer = SoftRenderer::new();
        // Share drawing with a second thread where there is a second core.
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
        renderer.set_threads(cores.min(2) as u32);
        let mut this = Self {
            renderer,
            // The window's own order, so the copy to it moves whole words.
            image: Image::new(PixelOrder::Bgra),
            presenter: Presenter::new(),
            shown: None,
            surface_size: UVec2::ZERO,
            surface,
            _context: context,
            window,
            wayland,
            refresh: refresh_interval(None),
            paced_by_compositor: false,
        };
        this.read_refresh_rate();
        Ok(this)
    }

    /// A monitor is not always known when the window is created (Wayland
    /// names none before the first configure), and a window can move to
    /// another: read again whenever the window's size or scale changes.
    fn read_refresh_rate(&mut self) {
        let rate = self
            .window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz());
        self.refresh = refresh_interval(rate);
    }

    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        self.renderer.backend_caps()
    }

    pub(crate) fn window_id(&self) -> WindowId {
        self.window.id()
    }

    /// The window's size in pixels, never zero: the frame loop draws a
    /// picture even while a minimised window has no pixels to show it on.
    pub(crate) fn physical_size(&self) -> UVec2 {
        let size = self.window.inner_size();
        UVec2::new(size.width.max(1), size.height.max(1))
    }

    /// The window's size or scale changed. The surface is resized when the
    /// next frame is shown; a picture of the last size is not kept.
    pub(crate) fn resize(&mut self) {
        self.read_refresh_rate();
    }

    pub(crate) fn frame_limit(&self) -> Option<Duration> {
        (!self.paced_by_compositor).then_some(self.refresh)
    }

    pub(crate) fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub(crate) fn request_inner_size(&self, size: UVec2) -> Option<UVec2> {
        self.window
            .request_inner_size(PhysicalSize::new(size.x.max(1), size.y.max(1)))
            .map(|size| UVec2::new(size.width.max(1), size.height.max(1)))
    }

    pub(crate) fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    pub(crate) fn set_fullscreen(&self, fullscreen: bool) {
        self.window
            .set_fullscreen(fullscreen.then_some(winit::window::Fullscreen::Borderless(None)));
    }

    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        self.window.set_cursor_visible(visible);
    }

    /// The game asked for a graphics reset: nothing is held outside the
    /// program's own memory, so only the picture is drawn whole again.
    pub(crate) fn reset(&mut self) {
        self.image.forget();
    }

    /// Draw the scene into the kept picture, at the size the game's render
    /// resolution gives for an output of `output` pixels.
    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        output: UVec2,
    ) -> anyhow::Result<RenderStats> {
        let (size, kept) = Image::size_for(renderer, renderer.render_resolution(), output);
        let report = self.image.draw(&mut self.renderer, renderer, size, kept)?;
        self.shown = Some(Shown {
            output,
            content: renderer
                .viewport()
                .fit_to_physical_output(output)
                .content_rect_physical(),
            bars: renderer.clear_color(),
            colour: renderer.present_color(),
        });
        Ok(report.stats)
    }

    /// Put the last frame drawn on the window.
    pub(crate) fn present(&mut self) -> anyhow::Result<()> {
        let Some(shown) = self.shown else {
            return Ok(());
        };
        // A minimised window, or one the compositor has not sized yet, has
        // no buffer to fill. The frame loop goes on (the game and its sound
        // do not stop), paced by the limiter until there is a size again.
        let window = self.window.inner_size();
        let (Some(width), Some(height)) = (
            NonZeroU32::new(window.width),
            NonZeroU32::new(window.height),
        ) else {
            self.paced_by_compositor = false;
            return Ok(());
        };
        // The frame was drawn for the size the window had when it began. A
        // resize in between leaves it for the next frame, a moment away.
        if shown.output != UVec2::new(width.get(), height.get()) {
            self.paced_by_compositor = false;
            return Ok(());
        }
        if self.surface_size != shown.output {
            self.surface
                .resize(width, height)
                .map_err(|error| presentation_error("surface resize", error))?;
            self.surface_size = shown.output;
        }
        let mut buffer = self
            .surface
            .buffer_mut()
            .map_err(|error| presentation_error("buffer acquisition", error))?;
        anyhow::ensure!(
            buffer.len() >= shown.output.x as usize * shown.output.y as usize,
            "native CPU-rendered window buffer holds {} pixels for a {} window",
            buffer.len(),
            shown.output
        );
        self.presenter.show(
            &self.image,
            &mut buffer,
            shown.output,
            shown.content,
            shown.bars,
            shown.colour,
        );
        // Lets winit hold the next redraw until the compositor asks for a
        // frame (Wayland); it does nothing on the other window systems.
        self.window.pre_present_notify();
        buffer
            .present()
            .map_err(|error| presentation_error("presentation", error))?;
        self.paced_by_compositor = self.wayland;
        Ok(())
    }

    /// What `present` puts on the window for the last frame drawn, as RGBA8
    /// rows from the top: the picture as a person sees it, bars and present
    /// colour included.
    pub(crate) fn capture_rgba8(&mut self, size: UVec2) -> anyhow::Result<Vec<u8>> {
        let shown = self
            .shown
            .filter(|shown| shown.output == size)
            .context("no frame was drawn at the size to capture")?;
        let mut pixels = vec![0u32; size.x as usize * size.y as usize];
        self.presenter.show(
            &self.image,
            &mut pixels,
            size,
            shown.content,
            shown.bars,
            shown.colour,
        );
        Ok(engine_soft::rgba8(&pixels))
    }
}
