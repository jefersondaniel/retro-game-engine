//! Time of each stage of the renderer's per-frame CPU planning, with no GPU
//! or window, so it runs from `adb shell` on any Android device, on a
//! desktop, and under Node as WASI. See the README for how to build and read
//! it.
//!
//! Each scene is built, warmed up until its textures are resident and its
//! runs cached, then planned for a number of frames (the first argument,
//! 3,000 by default) with each stage timed (`host.rs`). The game's own part
//! of each frame (`scenes.rs`) is timed apart and is not part of planning.
//! Half a second of unmeasured busy frames comes first, for the processor to
//! reach its speed.

mod allocations;
mod host;
mod report;
mod scenes;

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use engine_core::uvec2;

use allocations::{allocations_so_far, CountingAllocator};
use host::{FrameShape, PlanningHost, StageSample};
use report::{print_clock_cost, print_scene, print_struct_sizes, SceneRun};
use scenes::{Scene, SceneKind};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

const DEFAULT_FRAMES: usize = 3000;
/// Enough frames for every animated frame to have been drawn, so uploaded,
/// and for the clocks and caches of a cold start to settle.
const WARM_UP_FRAMES: usize = 300;
/// Where the busy-steady scene stops changing, with time left in the warm-up
/// for its last changes to pass.
const SETTLE_FRAME: usize = WARM_UP_FRAMES / 2;
/// The window the frames are planned for: the scenes' 320 x 240 letterboxed
/// into 720p.
const PHYSICAL_WIDTH: u32 = 1280;
const PHYSICAL_HEIGHT: u32 = 720;

fn main() -> Result<()> {
    let frames = match std::env::args().nth(1) {
        Some(argument) => argument
            .parse()
            .with_context(|| format!("the frame count `{argument}` is not a number"))?,
        None => DEFAULT_FRAMES,
    };
    println!(
        "frame-planning-bench: {frames} frames per scene after {WARM_UP_FRAMES} of warm-up, {}-bit {}",
        usize::BITS,
        std::env::consts::ARCH,
    );
    print_clock_cost();
    print_struct_sizes();
    warm_up_processor()?;
    for kind in [
        SceneKind::Static,
        SceneKind::Busy,
        SceneKind::BusySteady,
        SceneKind::Churn,
        SceneKind::ManyLayers,
        SceneKind::ManyLayersX4,
        SceneKind::ManyLayersMixedFilters,
    ] {
        let run = run_scene(kind, frames)?;
        print_scene(&run);
    }
    Ok(())
}

/// Plan busy frames, unmeasured, until the processor has run flat out for a
/// while: a core that starts slow and speeds up, as phones' do, would
/// otherwise make the first scene look slower than it is.
fn warm_up_processor() -> Result<()> {
    const DURATION: Duration = Duration::from_millis(500);
    let mut scene = Scene::build(SceneKind::Busy)?;
    let mut host = PlanningHost::new(uvec2(PHYSICAL_WIDTH, PHYSICAL_HEIGHT))?;
    let mut sample = StageSample::default();
    let start = Instant::now();
    let mut frame = 0;
    while start.elapsed() < DURATION {
        scene.update(frame, false)?;
        host.render(&mut scene.renderer, &mut sample)?;
        frame += 1;
    }
    Ok(())
}

fn run_scene(kind: SceneKind, frames: usize) -> Result<SceneRun> {
    let mut scene = Scene::build(kind)?;
    let mut host = PlanningHost::new(uvec2(PHYSICAL_WIDTH, PHYSICAL_HEIGHT))?;
    let mut samples: Vec<StageSample> = Vec::with_capacity(frames);
    let mut update_nanoseconds: Vec<u64> = Vec::with_capacity(frames);
    let mut update_allocations = 0;
    let mut shape = FrameShape::default();
    let mut totals = FrameShape::default();
    for frame in 0..WARM_UP_FRAMES + frames {
        let measured = frame >= WARM_UP_FRAMES;
        let allocations_before = allocations_so_far();
        let start = Instant::now();
        scene.update(frame as u64, frame >= SETTLE_FRAME)?;
        let elapsed = start.elapsed().as_nanos() as u64;
        let allocations = allocations_so_far() - allocations_before;
        let mut sample = StageSample::default();
        shape = host.render(&mut scene.renderer, &mut sample)?;
        if measured {
            update_nanoseconds.push(elapsed);
            update_allocations += allocations;
            samples.push(sample);
            totals.runs_reused += shape.runs_reused;
            totals.runs_rebuilt += shape.runs_rebuilt;
            totals.planned_texture_uploads += shape.planned_texture_uploads;
            totals.texture_actions += shape.texture_actions;
            totals.runs += shape.runs;
            totals.quads_written += shape.quads_written;
            totals.draw_commands += shape.draw_commands;
            totals.texture_uses += shape.texture_uses;
            totals.resident_textures += shape.resident_textures;
            totals.program_switches += shape.program_switches;
            totals.general_program_switches += shape.general_program_switches;
            totals.untinted_draws += shape.untinted_draws;
        }
    }
    Ok(SceneRun {
        name: kind.name(),
        layers: scene.layers,
        last_frame: shape,
        totals,
        samples,
        update_nanoseconds,
        update_allocations,
    })
}
