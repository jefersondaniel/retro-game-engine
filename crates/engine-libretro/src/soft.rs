//! The CPU renderer's side of a session: drawing a frame in memory and
//! handing it to the frontend (ADR 0095).
//!
//! The picture is kept in an `engine_soft::Image` whose pixels are already
//! the XRGB8888 words the core told the frontend to expect, so a frame goes
//! out as the renderer wrote it. Only a present colour other than the
//! identity costs a pass: the picture is copied through it into a second
//! buffer, and that is sent.
//!
//! A frame whose picture did not change (a still scene, or a repeat the game
//! asked for) is sent as a duplicate, which a frontend shows without a copy,
//! but only when what it last received is still what should be on screen: the
//! same size and the same present colour. What the renderer last drew and
//! what the frontend was last handed are different things, and a fade over a
//! still picture is the case that tells them apart.
//!
//! What belongs elsewhere: choosing this backend (`core.rs`), and the frame's
//! order of input, game, audio and effects (`runtime.rs`), which is the same
//! for both backends.

use engine_core::{
    PhysicalScissorRect, PresentColor, RenderResolution, RenderStats, Renderer,
    RendererBackendCaps, UVec2,
};
use engine_soft::{Image, PixelOrder, Presenter, SoftRenderer};
use libretro::Runtime;

use crate::runtime::MAX_GEOMETRY;

pub(crate) struct SoftOutput {
    renderer: SoftRenderer,
    image: Image,
    presenter: Presenter,
    /// The picture through the present colour, when that is not the identity.
    tinted: Vec<u32>,
    /// What the frontend was last handed, to know a duplicate from a change.
    sent: Option<(UVec2, PresentColor)>,
    /// Whether the frontend takes duplicates; asked once.
    can_duplicate: Option<bool>,
}

impl SoftOutput {
    pub(crate) fn new() -> Self {
        Self {
            renderer: SoftRenderer::new(),
            image: Image::new(PixelOrder::Bgra),
            presenter: Presenter::new(),
            tinted: Vec::new(),
            sent: None,
            can_duplicate: None,
        }
    }

    /// The renderer's limits, with the logical viewport held to the libretro
    /// host's own limit (`MAX_GEOMETRY`), as with OpenGL. The frames handed to
    /// the frontend are sized apart from it (`output_plan.rs`).
    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        RendererBackendCaps {
            max_logical_viewport_size: UVec2::splat(MAX_GEOMETRY),
            ..self.renderer.backend_caps()
        }
    }

    /// Share drawing with a second thread where there is a second core.
    /// Called once the game and its loaders have started, so a load that
    /// fails starts no thread. The thread is joined when this is dropped.
    pub(crate) fn start_threads(&mut self) {
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
        self.renderer.set_threads(cores.min(2) as u32);
    }

    /// The next frame is drawn whole and sent whole: for a graphics reset
    /// the game asked for.
    pub(crate) fn forget(&mut self) {
        self.image.forget();
        self.sent = None;
    }

    /// Draw the scene as a frame of `size` pixels and hand it the frontend.
    pub(crate) fn frame(
        &mut self,
        renderer: &mut Renderer,
        rt: &mut Runtime<'_>,
        size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        // Libretro draws at the size it hands the frontend and the frontend
        // scales, which is `Output` on an output of that size (ADR 0060).
        // The picture is that whole size: `size` has the logical shape
        // already, rounded to whole pixels, and the scene fills it rather
        // than leave a bar of a pixel (ADR 0100), as on OpenGL.
        let (_, kept) = Image::size_for(renderer, RenderResolution::Output, size);
        let report = self.image.draw(&mut self.renderer, renderer, size, kept)?;
        let colour = renderer.present_color();
        let unchanged = self.sent == Some((size, colour));
        let pitch = size.x as usize * 4;
        if report.unchanged() && unchanged && self.duplicates(rt) {
            rt.video_refresh_dupe(size.x, size.y);
        } else if colour.is_identity() {
            rt.video_refresh_frame(self.image.words(), size.x, size.y, pitch);
        } else {
            // Grows when the viewport does; the same size otherwise.
            self.tinted.resize(size.x as usize * size.y as usize, 0);
            let whole = PhysicalScissorRect {
                x: 0,
                y: 0,
                width: size.x,
                height: size.y,
            };
            let bars = renderer.clear_color();
            self.presenter
                .show(&self.image, &mut self.tinted, size, whole, bars, colour);
            rt.video_refresh_frame(&self.tinted, size.x, size.y, pitch);
        }
        self.sent = Some((size, colour));
        Ok(report.stats)
    }

    fn duplicates(&mut self, rt: &mut Runtime<'_>) -> bool {
        *self
            .can_duplicate
            .get_or_insert_with(|| rt.environment().can_dupe_frames() == Some(true))
    }
}
