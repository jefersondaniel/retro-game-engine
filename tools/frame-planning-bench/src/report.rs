//! What the benchmark prints: the clock's own cost, the sizes of the structs
//! planning walks, and per scene its shape and a table of its stages.

use std::time::Instant;

use engine_core::host::{RenderRun, RunStamp};
use engine_core::RenderPrimitive;
use engine_gl::{
    Batch, BatchKey, BatchTexture, DrawCommand, DrawableBatch, ResidentTextureKey, StateCommand,
    SubmissionCommand, TextureAction, TextureUploadSource, CACHED_RUN_BYTES, FLOATS_PER_VERTEX,
    RESIDENT_TEXTURE_BYTES, TEXTURE_FRAME_USE_BYTES,
};

use crate::host::{FrameShape, StageSample, STAGES};
use crate::scenes::LayerCount;

/// A scene's measured frames.
pub struct SceneRun {
    pub name: &'static str,
    pub layers: LayerCount,
    pub last_frame: FrameShape,
    /// Counts summed over the measured frames.
    pub totals: FrameShape,
    pub samples: Vec<StageSample>,
    pub update_nanoseconds: Vec<u64>,
    pub update_allocations: u64,
}

/// What reading the clock costs, which every stage's time includes once.
pub fn print_clock_cost() {
    const READINGS: usize = 10_000;
    let mut costs = Vec::with_capacity(READINGS);
    for _ in 0..READINGS {
        let start = Instant::now();
        let end = Instant::now();
        costs.push((end - start).as_nanos() as u64);
    }
    let summary = Summary::of(costs);
    println!(
        "clock: two readings back to back take {} ns (median), {:.0} ns (mean)",
        summary.median, summary.mean
    );
}

pub fn print_struct_sizes() {
    use std::mem::size_of;
    let vertex = FLOATS_PER_VERTEX * size_of::<f32>();
    let sizes: [(&str, usize, &str); 16] = [
        ("Batch", size_of::<Batch>(), "a batch of the frame"),
        ("  BatchKey", size_of::<BatchKey>(), "part of Batch"),
        ("  BatchTexture", size_of::<BatchTexture>(), "part of Batch"),
        ("CachedRun", CACHED_RUN_BYTES, "LayerRunCache's run"),
        ("RenderRun", size_of::<RenderRun>(), "engine-core's run"),
        ("  RunStamp", size_of::<RunStamp>(), "part of RenderRun"),
        (
            "RenderPrimitive",
            size_of::<RenderPrimitive>(),
            "an extracted draw",
        ),
        (
            "ResidentTextureKey",
            size_of::<ResidentTextureKey>(),
            "resident map key",
        ),
        (
            "ResidentTexture",
            RESIDENT_TEXTURE_BYTES,
            "resident map value",
        ),
        (
            "TextureFrameUse",
            TEXTURE_FRAME_USE_BYTES,
            "a texture use of the frame",
        ),
        (
            "TextureUploadSource",
            size_of::<TextureUploadSource>(),
            "part of a use and an action",
        ),
        (
            "TextureAction",
            size_of::<TextureAction>(),
            "a planned texture action",
        ),
        (
            "SubmissionCommand",
            size_of::<SubmissionCommand>(),
            "a planned command",
        ),
        (
            "  StateCommand",
            size_of::<StateCommand>(),
            "also kept in a list of its own",
        ),
        (
            "  DrawCommand",
            size_of::<DrawCommand>(),
            "also kept in a list of its own",
        ),
        ("DrawableBatch", size_of::<DrawableBatch>(), "a drawn batch"),
    ];
    println!("struct sizes in bytes, without what they point to:");
    for (name, bytes, role) in sizes {
        println!("  {name:<22}{bytes:>5}  {role}");
    }
    println!("  {:<22}{vertex:>5}  {FLOATS_PER_VERTEX} floats", "vertex");
}

pub fn print_scene(run: &SceneRun) {
    let shape = run.last_frame;
    let frames = run.samples.len().max(1) as f64;
    println!();
    println!(
        "{}: {} layers ({} hidden), {} runs, {} batches, {} draws, {} state commands, {} quads, {} resident textures",
        run.name,
        run.layers.total,
        run.layers.hidden,
        shape.runs,
        shape.batches,
        shape.draw_commands,
        shape.state_commands,
        shape.quads,
        shape.resident_textures,
    );
    println!(
        "  per frame: {:.2} runs rebuilt, {:.2} reused, {:.2} texture uploads, {:.2} texture actions",
        run.totals.runs_rebuilt as f64 / frames,
        run.totals.runs_reused as f64 / frames,
        run.totals.planned_texture_uploads as f64 / frames,
        run.totals.texture_actions as f64 / frames,
    );
    println!(
        "  {:<12}{:>10}{:>11}{:>11}{:>14}",
        "stage", "mean ns", "median ns", "total ms", "allocs/frame"
    );
    for stage in STAGES {
        let index = stage as usize;
        let times = run.samples.iter().map(|sample| sample.nanoseconds[index]);
        let allocations: u64 = run
            .samples
            .iter()
            .map(|sample| sample.allocations[index])
            .sum();
        print_row(
            stage.name(),
            Summary::of(times.collect()),
            allocations,
            frames,
        );
    }
    let planning = run
        .samples
        .iter()
        .map(|sample| sample.nanoseconds.iter().sum())
        .collect();
    let planning_allocations = run
        .samples
        .iter()
        .flat_map(|sample| sample.allocations)
        .sum();
    print_row(
        "planning",
        Summary::of(planning),
        planning_allocations,
        frames,
    );
    print_row(
        "game update",
        Summary::of(run.update_nanoseconds.clone()),
        run.update_allocations,
        frames,
    );
}

fn print_row(name: &str, summary: Summary, allocations: u64, frames: f64) {
    println!(
        "  {name:<12}{:>10.0}{:>11}{:>11.2}{:>14.2}",
        summary.mean,
        summary.median,
        summary.total as f64 / 1e6,
        allocations as f64 / frames,
    );
}

struct Summary {
    mean: f64,
    median: u64,
    total: u64,
}

impl Summary {
    fn of(mut nanoseconds: Vec<u64>) -> Self {
        nanoseconds.sort_unstable();
        let total: u64 = nanoseconds.iter().sum();
        Self {
            mean: total as f64 / nanoseconds.len().max(1) as f64,
            median: nanoseconds.get(nanoseconds.len() / 2).copied().unwrap_or(0),
            total,
        }
    }
}
