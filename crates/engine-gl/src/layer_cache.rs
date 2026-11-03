//! Batches of layer runs kept across frames (ADR 0044).
//!
//! `LayerRunCache` owns the frame's vertices, indices and batches between
//! frames. Each frame the host lists engine-core's runs
//! (`engine_core::host::begin_render_frame`); a run whose key and stamp match
//! what the cache holds, and whose textures are still resident at the same
//! revision, keeps its geometry as is. From the first run that changed, the
//! cache rebuilds the rest of the frame: it copies the geometry of unchanged
//! runs and extracts and batches the others. The geometry before that point
//! is already in the GPU buffer, so hosts upload only the changed tail
//! (`BatchFrame::upload_from`), and nothing at all on a frame where no run
//! changed. Moving or recoloring a layer only changes its batches'
//! `LayerTransform` and `LayerColor`, which hosts send as uniforms.
//!
//! Batches never span runs, so each run keeps its own transform and color. Between
//! frames, cached batches drop their CPU pixel snapshots
//! (`release_snapshots`): holding them would make atlas and palette pages
//! copy themselves when written. A cached run is reused only while its
//! textures are resident, so nothing has to upload from a dropped snapshot.

use std::ops::Range;

use engine_core::host::{RenderRun, RunExtraction, RunKey, RunStamp};
use engine_core::{LayerColor, RenderPrimitive};

use crate::batch::{BatchFrame, BatchPlanner, BatchScratch, PrimitiveStats};
use crate::residency::TextureResidency;
use crate::state::LayerTransform;
use crate::vertex::FLOATS_PER_VERTEX;
use crate::Batch;

/// What a host's frame extraction produced, for `LayerRunCache::build_frame`.
pub trait RunSource {
    /// Append run `index` of the frame's run list to `primitives` and return
    /// the transform to apply to it on the GPU and how many items it culled.
    fn extract_run(&mut self, index: usize, primitives: &mut Vec<RenderPrimitive>)
        -> RunExtraction;

    /// Append this frame's upload-only prewarm primitives.
    fn extract_prewarm(&mut self, primitives: &mut Vec<RenderPrimitive>);
}

/// The renderer's runs for one frame, as hosts hand them to `build_frame`
/// after `engine_core::host::begin_render_frame`.
pub struct RendererRunSource<'a> {
    renderer: &'a mut engine_core::Renderer,
    context: engine_core::host::RendererOutputContext,
}

impl<'a> RendererRunSource<'a> {
    pub fn new(
        renderer: &'a mut engine_core::Renderer,
        context: engine_core::host::RendererOutputContext,
    ) -> Self {
        Self { renderer, context }
    }
}

impl RunSource for RendererRunSource<'_> {
    fn extract_run(
        &mut self,
        index: usize,
        primitives: &mut Vec<RenderPrimitive>,
    ) -> RunExtraction {
        engine_core::host::extract_run_into(self.renderer, index, self.context, primitives)
    }

    fn extract_prewarm(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        engine_core::host::extract_prewarm_into(self.renderer, primitives);
    }
}

#[derive(Debug, Clone)]
struct CachedRun {
    key: RunKey,
    stamp: RunStamp,
    vertices: Range<usize>,
    indices: Range<usize>,
    batches: Range<usize>,
    primitives: PrimitiveStats,
    culled_items: u32,
}

/// Run counts of the last `build_frame`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayerRunStats {
    /// Runs whose geometry was kept from an earlier frame.
    pub reused: u32,
    /// Runs extracted and batched again this frame.
    pub rebuilt: u32,
    /// Items culled in this frame's runs, reused or rebuilt (ADR 0046).
    pub culled_items: u32,
}

#[derive(Debug, Default)]
pub struct LayerRunCache {
    frame: BatchFrame,
    runs: Vec<CachedRun>,
    /// Where the prewarm tail starts in `frame`, which is rebuilt every
    /// frame: (vertex floats, indices, batches).
    prewarm_start: (usize, usize, usize),
    /// The GPU buffers hold `frame`'s geometry up to the prewarm tail.
    gpu_current: bool,
    // Reused storage for the rebuild of a frame's tail.
    previous_runs: Vec<CachedRun>,
    previous_vertices: Vec<f32>,
    previous_indices: Vec<u16>,
    previous_batches: Vec<Batch>,
    primitives: Vec<RenderPrimitive>,
    run_scratch: BatchScratch,
    stats: LayerRunStats,
}

impl LayerRunCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build this frame's batches from `runs`, reusing the runs that did not
    /// change. The returned frame stays valid until the next call.
    pub fn build_frame(
        &mut self,
        runs: &[RenderRun],
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<&BatchFrame> {
        if let Err(error) = self.build_frame_inner(runs, source, planner, residency) {
            self.forget();
            return Err(error);
        }
        Ok(&self.frame)
    }

    fn build_frame_inner(
        &mut self,
        runs: &[RenderRun],
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<()> {
        self.stats = LayerRunStats::default();
        // Drop last frame's prewarm tail.
        let (vertex_end, index_end, batch_end) = self.prewarm_start;
        self.frame.vertices.truncate(vertex_end);
        self.frame.indices.truncate(index_end);
        self.frame.batches.truncate(batch_end);

        // Runs that match in place keep their geometry where it is.
        let mut kept = 0;
        while kept < runs.len()
            && kept < self.runs.len()
            && self.reusable(&self.runs[kept], &runs[kept], residency)
        {
            self.set_uniforms(kept, &runs[kept]);
            kept += 1;
        }
        self.stats.reused = kept as u32;

        let (vertex_start, index_start, batch_start) = match self.runs.get(kept) {
            Some(run) => (run.vertices.start, run.indices.start, run.batches.start),
            None => (
                self.frame.vertices.len(),
                self.frame.indices.len(),
                self.frame.batches.len(),
            ),
        };
        if kept < runs.len() || kept < self.runs.len() {
            self.rebuild_tail(
                runs,
                kept,
                (vertex_start, index_start, batch_start),
                source,
                planner,
                residency,
            )?;
        }
        let upload_from = if self.gpu_current {
            (vertex_start, index_start)
        } else {
            (0, 0)
        };
        // Until the host reports this frame uploaded, the buffers may hold
        // neither frame.
        self.gpu_current = false;

        self.prewarm_start = (
            self.frame.vertices.len(),
            self.frame.indices.len(),
            self.frame.batches.len(),
        );
        self.primitives.clear();
        source.extract_prewarm(&mut self.primitives);
        if !self.primitives.is_empty() {
            let scratch = planner.build_frame_into(&self.primitives, &mut self.run_scratch)?;
            append_frame(
                &mut self.frame,
                scratch,
                LayerTransform::IDENTITY,
                LayerColor::identity(),
            );
        }
        self.primitives.clear();
        self.run_scratch.clear();

        let mut primitives = PrimitiveStats::default();
        for run in &self.runs {
            primitives.quads += run.primitives.quads;
            primitives.meshes += run.primitives.meshes;
            primitives.total += run.primitives.total;
            self.stats.culled_items += run.culled_items;
        }
        self.frame.finish(primitives, upload_from, self.stats);
        Ok(())
    }

    fn reusable(&self, cached: &CachedRun, run: &RenderRun, residency: &TextureResidency) -> bool {
        cached.key == run.key
            && cached.stamp == run.stamp
            && self.frame.batches[cached.batches.clone()]
                .iter()
                .all(|batch| residency.holds_current(&batch.texture))
    }

    /// Give a kept run this frame's transform and color.
    fn set_uniforms(&mut self, cached: usize, run: &RenderRun) {
        let transform = LayerTransform::from_transform(run.transform);
        let range = self.runs[cached].batches.clone();
        for batch in &mut self.frame.batches[range] {
            batch.transform = transform;
            batch.color = run.color;
        }
    }

    /// Rebuild every run from `first` on: copy the unchanged ones from the
    /// old geometry, extract and batch the rest.
    fn rebuild_tail(
        &mut self,
        runs: &[RenderRun],
        first: usize,
        (vertex_start, index_start, batch_start): (usize, usize, usize),
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<()> {
        // Move the old tail aside.
        self.previous_runs.clear();
        self.previous_runs.extend(self.runs.drain(first..));
        self.previous_vertices.clear();
        self.previous_vertices
            .extend_from_slice(&self.frame.vertices[vertex_start..]);
        self.previous_indices.clear();
        self.previous_indices
            .extend_from_slice(&self.frame.indices[index_start..]);
        self.previous_batches.clear();
        self.previous_batches
            .extend(self.frame.batches.drain(batch_start..));
        self.frame.vertices.truncate(vertex_start);
        self.frame.indices.truncate(index_start);

        let mut cursor = 0;
        for (index, run) in runs.iter().enumerate().skip(first) {
            let reuse = self.previous_runs[cursor..]
                .iter()
                .position(|cached| cached.key == run.key)
                .map(|offset| cursor + offset)
                .filter(|&found| {
                    let cached = &self.previous_runs[found];
                    cached.stamp == run.stamp
                        && self.previous_batches[relative(&cached.batches, batch_start)]
                            .iter()
                            .all(|batch| residency.holds_current(&batch.texture))
                });
            let vertices_before = self.frame.vertices.len();
            let indices_before = self.frame.indices.len();
            let batches_before = self.frame.batches.len();
            let (primitives, culled_items) = match reuse {
                Some(found) => {
                    cursor = found + 1;
                    let cached = self.previous_runs[found].clone();
                    self.copy_previous_run(&cached, (vertex_start, index_start, batch_start));
                    self.stats.reused += 1;
                    (cached.primitives, cached.culled_items)
                }
                None => {
                    self.primitives.clear();
                    let extraction = source.extract_run(index, &mut self.primitives);
                    let scratch =
                        planner.build_frame_into(&self.primitives, &mut self.run_scratch)?;
                    let stats = scratch.stats().extracted_primitives;
                    append_frame(
                        &mut self.frame,
                        scratch,
                        LayerTransform::from_transform(extraction.transform),
                        run.color,
                    );
                    self.stats.rebuilt += 1;
                    (stats, extraction.culled_items)
                }
            };
            self.runs.push(CachedRun {
                key: run.key,
                stamp: run.stamp,
                vertices: vertices_before..self.frame.vertices.len(),
                indices: indices_before..self.frame.indices.len(),
                batches: batches_before..self.frame.batches.len(),
                primitives,
                culled_items,
            });
            if reuse.is_some() {
                self.set_uniforms(self.runs.len() - 1, run);
            }
        }
        self.primitives.clear();
        self.run_scratch.clear();
        self.previous_runs.clear();
        self.previous_batches.clear();
        Ok(())
    }

    /// Append a run kept from the old tail, rebasing its batches.
    fn copy_previous_run(&mut self, cached: &CachedRun, starts: (usize, usize, usize)) {
        let (vertex_start, index_start, batch_start) = starts;
        let vertex_base = self.frame.vertices.len() / FLOATS_PER_VERTEX;
        let index_base = self.frame.indices.len();
        let old_vertex_base = cached.vertices.start / FLOATS_PER_VERTEX;
        self.frame
            .vertices
            .extend_from_slice(&self.previous_vertices[relative(&cached.vertices, vertex_start)]);
        self.frame
            .indices
            .extend_from_slice(&self.previous_indices[relative(&cached.indices, index_start)]);
        for batch in &self.previous_batches[relative(&cached.batches, batch_start)] {
            let mut batch = batch.clone();
            batch.start_vertex = batch.start_vertex - old_vertex_base + vertex_base;
            batch.start_index = batch.start_index - cached.indices.start + index_base;
            self.frame.batches.push(batch);
        }
    }

    /// Drop the CPU pixel snapshots cached batches hold. Call after the
    /// frame's texture uploads were applied.
    pub fn release_snapshots(&mut self) {
        let (_, _, prewarm) = self.prewarm_start;
        self.frame.batches.truncate(prewarm);
        for batch in &mut self.frame.batches {
            batch.texture.drop_pixels();
        }
        let (vertices, indices, _) = self.prewarm_start;
        self.frame.vertices.truncate(vertices);
        self.frame.indices.truncate(indices);
    }

    /// The GPU buffers now hold the whole frame (every buffer action of the
    /// frame was applied).
    pub fn commit_uploaded(&mut self) {
        self.gpu_current = true;
    }

    /// The GPU buffers no longer hold what the cache describes (a failed
    /// upload, a lost or recreated buffer): the next frame uploads all of it.
    pub fn forget_gpu(&mut self) {
        self.gpu_current = false;
    }

    /// Forget everything, for context loss and resets: the next frame
    /// extracts every run and uploads all geometry.
    pub fn forget(&mut self) {
        self.frame.clear();
        self.runs.clear();
        self.prewarm_start = (0, 0, 0);
        self.gpu_current = false;
        self.previous_runs.clear();
        self.previous_vertices.clear();
        self.previous_indices.clear();
        self.previous_batches.clear();
        self.primitives.clear();
        self.run_scratch.clear();
    }

    pub fn stats(&self) -> LayerRunStats {
        self.stats
    }
}

/// `range` of a frame array, relative to an old tail that started at `start`.
fn relative(range: &Range<usize>, start: usize) -> Range<usize> {
    range.start - start..range.end - start
}

/// Append a run's freshly planned batches to the frame, rebasing them.
fn append_frame(
    frame: &mut BatchFrame,
    run: &BatchFrame,
    transform: LayerTransform,
    color: LayerColor,
) {
    let vertex_base = frame.vertices.len() / FLOATS_PER_VERTEX;
    let index_base = frame.indices.len();
    frame.vertices.extend_from_slice(&run.vertices);
    frame.indices.extend_from_slice(&run.indices);
    for batch in &run.batches {
        let mut batch = batch.clone();
        batch.start_vertex += vertex_base;
        batch.start_index += index_base;
        batch.transform = transform;
        batch.color = color;
        frame.batches.push(batch);
    }
}

#[cfg(test)]
mod tests;
