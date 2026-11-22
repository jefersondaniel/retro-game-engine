//! The planning a GL host runs each frame, with no GL and each stage timed.
//!
//! `PlanningHost` keeps what `engine-wasm`'s `BrowserGl` and `engine-glow`'s
//! renderer keep between frames, and `render` runs their `render` on the
//! path a cleared frame takes, in their order, stopping only where they call
//! GL: it applies no buffer or texture action and submits no draw, then
//! commits the frame as if every action had applied, which is what a frame
//! that ran whole commits. The GPU's fence is taken as passed at once.
//!
//! The offscreen image (logical render resolutions, `ClearMode::Never`) and
//! repeated frames take other branches of the same calls and are not covered.
//! Neither is anything the hosts do on the GPU side: uploading geometry and
//! textures, the command walk in their `submit_commands`, presenting.

use std::time::Instant;

use anyhow::{Context, Result};
use engine_core::host::{self, RendererOutputContext, RunList};
use engine_core::planning_probe::{self, ProbeTotals};
use engine_core::{GpuCompletion, GpuSubmission, RenderStats, Renderer, UVec2};
use engine_gl::{
    Batch, BatchPlanner, DrawCommand, DrawableFrameIndex, FramebufferIntent, GlCapabilities,
    GlClearColor, GlFrameTarget, GlLimits, GlLogicalResolution, LayerRunCache, RendererRunSource,
    ScissorOrigin, ShaderVariant, SubmissionPlanner, SubmissionScratch, TextureResidency,
    TextureResidencyPolicy, TextureResidencyScratch, FLOATS_PER_VERTEX,
};

use crate::allocations::allocations_so_far;

/// The stages of a frame's planning, in the order they run.
#[derive(Debug, Clone, Copy)]
pub enum Stage {
    /// Texture budget and frame target, freed textures, and
    /// `begin_render_frame`: draw order, text preparation, the run list.
    Begin,
    /// `LayerRunCache::build_frame`: run reuse checks, then extraction and
    /// batching of the runs that changed.
    Runs,
    /// `SubmissionPlanner::plan_frame_into`: state and draw commands.
    Submission,
    /// `TextureResidency::plan_submission_drawable_batches_into`.
    Residency,
    /// What hosts do after submitting: commit the geometry and the texture
    /// actions, report the submission and its fence, clear frame scratch.
    Commit,
}

pub const STAGES: [Stage; 5] = [
    Stage::Begin,
    Stage::Runs,
    Stage::Submission,
    Stage::Residency,
    Stage::Commit,
];

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Begin => "begin",
            Stage::Runs => "runs",
            Stage::Submission => "submission",
            Stage::Residency => "residency",
            Stage::Commit => "commit",
        }
    }
}

/// One frame's time and allocations, per stage.
#[derive(Debug, Clone, Copy, Default)]
pub struct StageSample {
    pub nanoseconds: [u64; STAGES.len()],
    pub allocations: [u64; STAGES.len()],
    /// The parts of `runs`, with the `probes` feature.
    pub run_parts: ProbeTotals,
}

/// What a frame drew and did, to put the scene's shape on record.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameShape {
    pub runs: usize,
    pub batches: u32,
    pub draw_commands: u32,
    pub state_commands: u32,
    pub quads: u32,
    pub resident_textures: usize,
    pub runs_reused: u32,
    pub runs_rebuilt: u32,
    pub planned_texture_uploads: u32,
    pub texture_actions: usize,
    /// Program changes the submission asks for, and how many there would be
    /// with no untinted programs (ADR 0086): the same batches, each drawing
    /// with its general twin.
    pub program_switches: u32,
    pub general_program_switches: u32,
    /// Draws with an untinted program.
    pub untinted_draws: u32,
    /// Quads whose vertices were written this frame: those of rebuilt runs.
    pub quads_written: u32,
    /// Textures the frame's draws sample.
    pub texture_uses: usize,
}

/// Reads the clock and the allocation count at each stage boundary.
struct StageClock {
    last_time: Instant,
    last_allocations: u64,
}

impl StageClock {
    fn start() -> Self {
        Self {
            last_time: Instant::now(),
            last_allocations: allocations_so_far(),
        }
    }

    fn lap(&mut self, stage: Stage, sample: &mut StageSample) {
        let now = Instant::now();
        let allocations = allocations_so_far();
        sample.nanoseconds[stage as usize] = (now - self.last_time).as_nanos() as u64;
        sample.allocations[stage as usize] = allocations - self.last_allocations;
        self.last_time = now;
        self.last_allocations = allocations;
    }

    /// Leave what ran since the last lap out of every stage.
    fn skip(&mut self) {
        self.last_time = Instant::now();
        self.last_allocations = allocations_so_far();
    }
}

/// Bytes of a quad's vertices: four of them.
const QUAD_BYTES: u32 = (4 * FLOATS_PER_VERTEX * std::mem::size_of::<f32>()) as u32;

/// The context number hosts report submissions for; any constant does here,
/// as there is one context and it is never lost.
const GPU_CONTEXT: u64 = 1;

pub struct PlanningHost {
    physical_output_size: UVec2,
    batch_planner: BatchPlanner,
    runs: RunList,
    layer_cache: LayerRunCache,
    submission_planner: SubmissionPlanner,
    submission_scratch: SubmissionScratch,
    texture_residency: TextureResidency,
    released_textures: Vec<u64>,
    texture_policy: TextureResidencyPolicy,
    texture_scratch: TextureResidencyScratch,
    next_drawable_frame: u64,
    submission_serial: u64,
    sampled_textures: Vec<u64>,
}

impl PlanningHost {
    /// A host with the capabilities the web host plans with, the WebGL1 and
    /// GLES2 baseline, drawing into a window of `physical_output_size`.
    pub fn new(physical_output_size: UVec2) -> Result<Self> {
        Ok(Self {
            physical_output_size,
            batch_planner: BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d()))?,
            runs: RunList::new(),
            layer_cache: LayerRunCache::new(),
            submission_planner: SubmissionPlanner::new(),
            submission_scratch: SubmissionScratch::new(),
            texture_residency: TextureResidency::new(),
            released_textures: Vec::new(),
            texture_policy: TextureResidencyPolicy::default(),
            texture_scratch: TextureResidencyScratch::new(),
            next_drawable_frame: 0,
            submission_serial: 0,
            sampled_textures: Vec::new(),
        })
    }

    /// Plan one cleared frame of `renderer`, timing each stage into `sample`.
    pub fn render(
        &mut self,
        renderer: &mut Renderer,
        sample: &mut StageSample,
    ) -> Result<FrameShape> {
        let mut clock = StageClock::start();

        // Every render takes the request, whether or not it can honour it.
        let _repeat = host::take_repeat_request(renderer);
        self.texture_policy = TextureResidencyPolicy::from(renderer.texture_budget());
        let viewport = renderer.viewport();
        let fit = viewport.fit_to_physical_output(self.physical_output_size);
        let clear_color: GlClearColor = renderer.clear_color().into();
        let frame_target = GlFrameTarget::drawable(
            fit,
            GlLogicalResolution::from_uvec2(viewport.size),
            FramebufferIntent::UseCurrentDrawable,
            ScissorOrigin::UpperLeft,
        )
        .context("the window has no drawable area")?;
        host::take_released_textures(renderer, &mut self.released_textures);
        self.texture_residency
            .queue_released_textures(&self.released_textures);
        self.released_textures.clear();
        let context = RendererOutputContext::from_projection_fit(fit);
        host::begin_render_frame(renderer, context, &mut self.runs);
        clock.lap(Stage::Begin, sample);

        let batch_frame = self.layer_cache.build_frame(
            &self.runs,
            &mut RendererRunSource::new(renderer, context),
            &self.batch_planner,
            &self.texture_residency,
        )?;
        let batch_stats = batch_frame.stats();
        clock.lap(Stage::Runs, sample);
        sample.run_parts = planning_probe::take_totals();

        let submission_plan = self.submission_planner.plan_frame_into(
            frame_target,
            Some(clear_color),
            batch_frame,
            &mut self.submission_scratch,
        )?;
        let submission_stats = submission_plan.stats();
        clock.lap(Stage::Submission, sample);
        let programs = count_programs(batch_frame.batches(), submission_plan.draw_commands());
        clock.skip();

        let texture_plan = self
            .texture_residency
            .plan_submission_drawable_batches_into(
                DrawableFrameIndex::new(self.next_drawable_frame),
                batch_frame,
                submission_plan.drawable_batches(),
                &self.texture_policy,
                &mut self.texture_scratch,
            )?;
        let texture_stats = texture_plan.stats();
        let texture_actions = texture_plan.actions().len();
        clock.lap(Stage::Residency, sample);

        // A host applies the buffer and texture actions and submits the
        // draws here. With no GPU every action counts as applied.
        let applied_texture_actions = texture_plan.all_actions_applied();
        self.layer_cache.commit_uploaded();
        self.sampled_textures
            .extend(self.texture_scratch.sampled_texture_ids());
        let texture_uses = self.sampled_textures.len();
        self.texture_residency
            .commit_applied_texture_actions(&self.texture_scratch, applied_texture_actions);
        self.texture_residency
            .commit_planned_frame(&self.texture_scratch);
        self.next_drawable_frame += 1;
        self.texture_residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        self.submission_serial += 1;
        host::record_gpu_submission(
            renderer,
            &GpuSubmission {
                context: GPU_CONTEXT,
                serial: self.submission_serial,
                textures: &self.sampled_textures,
            },
        );
        self.sampled_textures.clear();
        self.texture_scratch.clear();
        self.submission_scratch.clear();
        self.layer_cache.release_snapshots();
        renderer.record_render(&RenderStats {
            batches: batch_stats.batches,
            deferred_texture_uploads: texture_stats.uploads.deferred_uploads,
            ..RenderStats::default()
        });
        // Hosts poll their fences before the game's next frame; this GPU
        // finished as soon as it was given the frame.
        host::record_gpu_completion(
            renderer,
            GpuCompletion {
                context: GPU_CONTEXT,
                finished_through: self.submission_serial,
            },
        );
        clock.lap(Stage::Commit, sample);

        Ok(FrameShape {
            runs: self.runs.runs().len(),
            batches: batch_stats.batches,
            draw_commands: submission_stats.draw_commands,
            state_commands: submission_stats.state_commands,
            quads: batch_stats.extracted_quads,
            resident_textures: self.texture_residency.resident_count(),
            runs_reused: batch_stats.layers_reused,
            runs_rebuilt: batch_stats.layers_rebuilt,
            planned_texture_uploads: texture_stats.uploads.planned_uploads,
            texture_actions,
            program_switches: programs.switches,
            general_program_switches: programs.general_switches,
            untinted_draws: programs.untinted_draws,
            quads_written: batch_stats.uploaded_vertex_bytes / QUAD_BYTES,
            texture_uses,
        })
    }
}

struct ProgramCounts {
    switches: u32,
    general_switches: u32,
    untinted_draws: u32,
}

/// The programs `draws` select, in order, as the submission selects them:
/// one switch wherever a draw's program differs from the last one's.
fn count_programs(batches: &[Batch], draws: &[DrawCommand]) -> ProgramCounts {
    let mut counts = ProgramCounts {
        switches: 0,
        general_switches: 0,
        untinted_draws: 0,
    };
    let mut last: Option<ShaderVariant> = None;
    let mut last_general: Option<ShaderVariant> = None;
    for draw in draws {
        let program = batches[draw.batch_index().get()].program();
        let general = program.with_untinted(false);
        counts.switches += u32::from(last != Some(program));
        counts.general_switches += u32::from(last_general != Some(general));
        counts.untinted_draws += u32::from(program.untinted);
        last = Some(program);
        last_general = Some(general);
    }
    counts
}
