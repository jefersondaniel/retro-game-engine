//! Host-runner seams shared by the framework and platform crates.
//!
//! Host runners use this namespace to drive game frames, refresh backend
//! capabilities, sample input, and share platform-neutral helpers that should
//! not be root/prelude API. Individual seams are doc-hidden from ordinary
//! game-facing examples.

use crate::resources::ResourceOwner;
use crate::{
    Assets, Audio, AudioBackend, AudioConfig, FrameContext, Game, GpuCompletion, GpuSubmission,
    RenderPrimitive, Renderer, RendererBackendCaps, RendererConfig, Result,
};

#[doc(hidden)]
pub use crate::loading::{
    check_range_start, complete_query, map_or_read, serve_request, split_source, DecodedImage,
    ImageDecodeJob, ServedSources, APP_SOURCE, USER_SOURCE,
};
#[doc(hidden)]
pub use crate::renderer::{
    PrimitiveSink, QuadDraw, RenderRun, RendererOutputContext, RunExtraction, RunKey, RunList,
    RunStamp,
};
#[doc(hidden)]
pub use crate::storage::StorageDriver;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use crate::storage::{finish_storage_blocking, load_storage_blocking};

#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use crate::worker::ThreadExecutor;
#[doc(hidden)]
pub use crate::worker::{
    InlineExecutor, LinkEvent, Payload, PayloadKind, WorkerExecutor, WorkerInstance, WorkerLink,
};

/// Longest `dt` any host delivers. A longer stall (a breakpoint, a slow
/// load, a busy main thread) reaches the game as this much time, so a
/// fixed-step game catches up a bounded number of steps.
pub const MAX_FRAME_DT: std::time::Duration = std::time::Duration::from_millis(250);

#[doc(hidden)]
pub mod controller;
#[doc(hidden)]
pub mod input;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub mod load_workers;
#[doc(hidden)]
pub mod logging;
#[doc(hidden)]
pub mod rumble;
#[doc(hidden)]
pub mod sources;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub mod threads;

/// `ctx.workers` on hosts with OS threads (native desktop, Android, iOS, and libretro):
/// `Game::workers` validated, one thread per worker.
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub fn thread_workers<G: Game>() -> Result<crate::Workers> {
    let registry = crate::WorkerRegistry::for_game::<G>()?;
    let executor = ThreadExecutor::new(std::sync::Arc::clone(&registry));
    Ok(crate::Workers::new(registry, Box::new(executor)))
}

/// One-shot host composition for the three runtime facades.
///
/// A builder gives `Assets`, `Renderer`, and `Audio` one shared resource owner,
/// so built-in handles can move between those facades without becoming foreign.
/// Each part can be taken once; failed construction leaves that slot available.
/// Ordinary game code receives the parts through [`FrameContext`] and does not
/// construct them.
///
/// The facades are deliberately game-thread-only:
///
/// ```compile_fail
/// use engine_core::{host::RuntimeBuilder, RendererConfig};
/// fn assert_send<T: Send>() {}
/// let mut runtime = RuntimeBuilder::new().unwrap();
/// let _renderer = runtime.take_renderer(RendererConfig::default()).unwrap();
/// assert_send::<engine_core::Renderer>();
/// ```
///
/// ```compile_fail
/// use engine_core::host::RuntimeBuilder;
/// fn assert_send<T: Send>() {}
/// let mut runtime = RuntimeBuilder::new().unwrap();
/// let _assets = runtime.take_assets().unwrap();
/// assert_send::<engine_core::Assets>();
/// ```
///
/// ```compile_fail
/// use engine_core::{host::RuntimeBuilder, AudioConfig};
/// fn assert_send<T: Send>() {}
/// let mut runtime = RuntimeBuilder::new().unwrap();
/// let _audio = runtime.take_audio(AudioConfig::default()).unwrap();
/// assert_send::<engine_core::Audio>();
/// ```
pub struct RuntimeBuilder {
    owner: Option<ResourceOwner>,
    assets_taken: bool,
    renderer_taken: bool,
    audio_taken: bool,
}

/// A one-shot facade slot owned by [`RuntimeBuilder`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimePart {
    /// The runtime's asset loading facade.
    Assets,
    /// The runtime's retained renderer facade.
    Renderer,
    /// The runtime's audio facade, regardless of backend selection.
    Audio,
}

/// Returned when a host tries to take the same runtime facade twice.
#[derive(Debug, thiserror::Error)]
#[error("runtime {part:?} part was already taken")]
pub struct RuntimePartAlreadyTaken {
    /// The facade slot that was already consumed.
    pub part: RuntimePart,
}

impl RuntimeBuilder {
    /// Allocates a fresh, process-unique runtime resource owner.
    pub fn new() -> Result<Self> {
        Ok(Self {
            owner: Some(ResourceOwner::new()?),
            assets_taken: false,
            renderer_taken: false,
            audio_taken: false,
        })
    }

    /// Takes the sole asset facade for this runtime.
    pub fn take_assets(&mut self) -> Result<Assets> {
        self.ensure_available(self.assets_taken, RuntimePart::Assets)?;
        let assets = Assets::from_owner(self.owner().clone())?;
        self.assets_taken = true;
        self.release_owner_if_complete();
        Ok(assets)
    }

    /// Takes the sole renderer facade for this runtime.
    pub fn take_renderer(&mut self, config: RendererConfig) -> Result<Renderer> {
        self.ensure_available(self.renderer_taken, RuntimePart::Renderer)?;
        let renderer = Renderer::from_owner(self.owner().clone(), config)?;
        self.renderer_taken = true;
        self.release_owner_if_complete();
        Ok(renderer)
    }

    /// Takes the sole audio facade with the framework's silent backend.
    pub fn take_audio(&mut self, config: AudioConfig) -> Result<Audio> {
        self.ensure_available(self.audio_taken, RuntimePart::Audio)?;
        let audio = Audio::from_owner(self.owner().clone(), config)?;
        self.audio_taken = true;
        self.release_owner_if_complete();
        Ok(audio)
    }

    /// Takes the sole audio facade with a host-provided backend.
    pub fn take_audio_with_backend(
        &mut self,
        config: AudioConfig,
        backend: Box<dyn AudioBackend>,
    ) -> Result<Audio> {
        self.ensure_available(self.audio_taken, RuntimePart::Audio)?;
        let audio = Audio::from_owner_with_backend(self.owner().clone(), config, backend)?;
        self.audio_taken = true;
        self.release_owner_if_complete();
        Ok(audio)
    }

    fn ensure_available(&self, taken: bool, part: RuntimePart) -> Result<()> {
        if taken {
            return Err(RuntimePartAlreadyTaken { part }.into());
        }
        Ok(())
    }

    fn owner(&self) -> &ResourceOwner {
        self.owner
            .as_ref()
            .expect("runtime owner remains available until all parts are taken")
    }

    fn release_owner_if_complete(&mut self) {
        if self.assets_taken && self.renderer_taken && self.audio_taken {
            self.owner = None;
        }
    }
}

#[doc(hidden)]
pub fn refresh_renderer_backend_caps_for_reset(
    renderer: &mut Renderer,
    caps: RendererBackendCaps,
) -> Result<()> {
    renderer.refresh_backend_caps_for_reset(caps)
}

/// Host-owned scratch storage for extracted render primitives.
///
/// The scratch owns private primitive storage so host renderers can reuse outer
/// vector capacity across frames. Extraction clears stale elements before
/// filling it, but extracted primitives can hold CPU image/glyph/page snapshots;
/// hosts should call `clear` after backend batch or command planning and on
/// skipped render/reset/destroy paths. Atlas, palette and glyph pages are
/// written in place only when no snapshot of them is alive; a held snapshot
/// makes the next write copy the whole page (ADR 0045).
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct RenderPrimitiveScratch {
    primitives: Vec<RenderPrimitive>,
    culled_items: u32,
    first_prewarm_primitive: usize,
}

impl RenderPrimitiveScratch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops retained primitive contents while keeping allocation capacity.
    ///
    /// Host renderers should call this after backend batch or command planning,
    /// and on skipped render/reset/destroy paths, so previous-frame CPU texture
    /// snapshots are not retained longer than needed.
    pub fn clear(&mut self) {
        self.primitives.clear();
        self.first_prewarm_primitive = 0;
    }

    /// Items the last extraction culled (ADR 0046).
    pub fn culled_items(&self) -> u32 {
        self.culled_items
    }

    pub fn as_slice(&self) -> &[RenderPrimitive] {
        &self.primitives
    }

    /// The primitives that draw: every one before the prewarm ones.
    pub fn drawn(&self) -> &[RenderPrimitive] {
        &self.primitives[..self.first_prewarm_primitive]
    }

    /// The upload-only prewarm primitives, last in the slice (ADR 0033);
    /// keep them apart (`BatchPlanner::build_frame_with_prewarm_into`) so a
    /// repeated frame still uploads them without drawing the rest (ADR 0060).
    pub fn prewarm(&self) -> &[RenderPrimitive] {
        &self.primitives[self.first_prewarm_primitive..]
    }

    pub fn len(&self) -> usize {
        self.primitives.len()
    }

    pub fn is_empty(&self) -> bool {
        self.primitives.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.primitives.capacity()
    }
}

/// Move into `into` the ids of textures the game freed since the last call:
/// unloaded images, destroyed atlases' pages, and their tiles. Hosts delete
/// those GPU textures in their next frame instead of waiting for the resident
/// budget to evict them (ADR 0043).
#[doc(hidden)]
pub fn take_released_textures(renderer: &mut Renderer, into: &mut Vec<u64>) {
    renderer.take_released_textures(into);
}

/// Report a submission the host made, with the ids of every texture its
/// draws may sample, including the draws of a submission that failed part
/// way (ADR 0071). Pages that take new texels avoid those textures until the
/// submission is known finished.
#[doc(hidden)]
pub fn record_gpu_submission(renderer: &mut Renderer, submission: &GpuSubmission<'_>) {
    renderer.record_gpu_submission(submission);
}

/// Report the submissions the host's GPU is known to have finished, from
/// its fences. Hosts without fences never call it (ADR 0071).
#[doc(hidden)]
pub fn record_gpu_completion(renderer: &mut Renderer, completion: GpuCompletion) {
    renderer.record_gpu_completion(completion);
}

/// Placements into atlas, palette and glyph pages so far, a count that only
/// grows. Each chose its page by which textures are busy, so a host that
/// fences only some submissions fences the one after a frame whose count
/// grew (ADR 0088).
#[doc(hidden)]
pub fn texture_page_placements(renderer: &Renderer) -> u64 {
    renderer.texture_page_placements()
}

/// Whether the game asked this render to show the last frame again
/// (`Renderer::repeat_frame`), clearing the request. Hosts honour it while
/// their offscreen image holds the last frame, under either clear mode
/// (ADRs 0060, 0075); every render takes it, so it never outlives one.
#[doc(hidden)]
pub fn take_repeat_request(renderer: &mut Renderer) -> bool {
    renderer.take_repeat_request()
}

/// Start a frame of run-by-run extraction (ADR 0044): rebuild the draw order
/// if needed, prepare text glyphs, and list the frame's runs in draw order.
/// Hosts compare each run's key and stamp with what they cached, call
/// `extract_run_into` for runs that changed, then `extract_prewarm_into`.
///
/// Keep one `RunList` from frame to frame: a list this renderer filled last
/// is rewritten only where layers changed, and says which runs those are
/// (`RunList::changed_since`, ADR 0087), so a host can skip the others.
#[doc(hidden)]
pub fn begin_render_frame(
    renderer: &mut Renderer,
    context: RendererOutputContext,
    runs: &mut RunList,
) {
    renderer.begin_render_frame(context, runs);
}

/// Hand run `index` of the last `begin_render_frame` list to `sink` in draw
/// order, culled (ADR 0046), and return the transform hosts apply to its
/// positions on the GPU and how many items it culled. A
/// `Vec<RenderPrimitive>` sink is appended to, not cleared.
#[doc(hidden)]
pub fn extract_run_into(
    renderer: &mut Renderer,
    index: usize,
    context: RendererOutputContext,
    sink: &mut dyn PrimitiveSink,
) -> RunExtraction {
    renderer.extract_run_into(index, context, sink)
}

/// Append this frame's prewarm requests as upload-only primitives
/// (ADR 0033); call after every run, so real draws get the upload budget
/// first.
#[doc(hidden)]
pub fn extract_prewarm_into(renderer: &mut Renderer, primitives: &mut Vec<RenderPrimitive>) {
    renderer.extract_prewarm_into(primitives);
}

/// The part of texture `id` that meshes repeat, when it is a copy bordered for
/// that (`RenderMesh::repeat_rect`), and `None` for any other. For hosts whose
/// GPU repeats only whole textures: a prewarm request for such a copy means
/// that part of it.
#[doc(hidden)]
pub fn repeated_part(renderer: &Renderer, id: u64) -> Option<crate::UvRect> {
    renderer.repeated_part(id)
}

/// Extracts ordered render primitives into host-owned scratch storage, with
/// every layer transform baked into positions.
///
/// This clears previous scratch elements before filling and retains allocation
/// capacity for reuse. Extraction may perform bounded TTF glyph preparation
/// before primitive emission, so host renderers should treat this as
/// render-phase work and clear scratch contents after consuming the slice.
#[doc(hidden)]
pub fn extract_render_primitives_into(
    renderer: &mut Renderer,
    context: RendererOutputContext,
    scratch: &mut RenderPrimitiveScratch,
) {
    // Extraction may perform bounded TTF glyph preparation before emitting
    // primitives, so host renderers should treat this as render-phase work.
    let extraction = renderer.render_primitives_into_for_context(&mut scratch.primitives, context);
    scratch.culled_items = extraction.culled_items;
    scratch.first_prewarm_primitive = extraction.first_prewarm_primitive;
}

#[doc(hidden)]
/// Allocating convenience wrapper for tests and transitional host code.
///
/// Host render loops should own `RenderPrimitiveScratch` and call
/// `extract_render_primitives_into` instead.
pub fn render_primitives_for_host(
    renderer: &mut Renderer,
    context: RendererOutputContext,
) -> Vec<RenderPrimitive> {
    let mut scratch = RenderPrimitiveScratch::new();
    extract_render_primitives_into(renderer, context, &mut scratch);
    scratch.primitives
}

#[doc(hidden)]
pub trait HostAdapter {
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;
    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;
}

#[doc(hidden)]
pub struct GameAdapter<G: Game> {
    game: G,
}

impl<G: Game> GameAdapter<G> {
    pub fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
        Ok(Self { game: G::new(ctx)? })
    }

    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut G {
        &mut self.game
    }
}

impl<G: Game> HostAdapter for GameAdapter<G> {
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        self.game.frame(ctx)
    }

    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        self.game.on_graphics_reset(ctx)
    }
}

#[cfg(test)]
mod tests;
