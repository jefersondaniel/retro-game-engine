//! Batches of layer runs kept across frames (ADR 0044).
//!
//! `LayerRunCache` owns the frame's batches between frames, and each run's
//! geometry lives on the GPU in a slot of its own (`buffer.rs`, ADR 0052). Each
//! frame the host lists engine-core's runs
//! (`engine_core::host::begin_render_frame`); a run whose key and stamp match
//! what the cache holds, and whose textures are still resident at the same
//! revision, keeps its slot untouched. A run that changed is extracted and
//! batched again, and replaces only its own slot, whatever its size, so what
//! one layer costs does not depend on what is drawn around it. A frame where no
//! run changed sends nothing. Moving or recoloring a layer only changes its
//! batches' `LayerTransform` and `LayerColor`, which hosts send as uniforms.
//!
//! The CPU keeps no vertices: `BatchFrame::vertices` holds only what this frame
//! sends. If the GPU loses geometry, `forget` extracts every run again. A run
//! is rebuilt in one pass: extraction hands each quad to a `BatchWriter`
//! (`batch/writer.rs`), which writes its vertices straight into the frame's,
//! where the host uploads them from, with no primitive in between.
//!
//! Batches never span runs, so each run keeps its own transform and color. Between
//! frames, cached batches drop their CPU pixel snapshots
//! (`release_snapshots`): holding them would make atlas and palette pages
//! copy themselves when written. A cached run is reused only while its
//! textures are resident, so nothing has to upload from a dropped snapshot.

use std::ops::Range;

use engine_core::host::{PrimitiveSink, RenderRun, RunExtraction, RunKey, RunStamp};
use engine_core::planning_probe::{measure, ProbePart};
use engine_core::{LayerColor, RenderPrimitive};

use crate::batch::{BatchFrame, BatchPlanner, BatchWriter, GeometryUpload, PrimitiveStats};
use crate::buffer::GeometrySlot;
use crate::residency::TextureResidency;
use crate::state::LayerTransform;
use crate::Batch;

/// What a host's frame extraction produced, for `LayerRunCache::build_frame`.
pub trait RunSource {
    /// Hand run `index` of the frame's run list to `sink` in draw order and
    /// return the transform to apply to it on the GPU and how many items it
    /// culled.
    fn extract_run(&mut self, index: usize, sink: &mut dyn PrimitiveSink) -> RunExtraction;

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
    fn extract_run(&mut self, index: usize, sink: &mut dyn PrimitiveSink) -> RunExtraction {
        engine_core::host::extract_run_into(self.renderer, index, self.context, sink)
    }

    fn extract_prewarm(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        engine_core::host::extract_prewarm_into(self.renderer, primitives);
    }
}

#[derive(Debug, Clone)]
struct CachedRun {
    key: RunKey,
    stamp: RunStamp,
    slot: GeometrySlot,
    /// Vertex floats in the slot.
    vertex_floats: usize,
    /// What the slot's index buffer holds, so a run that keeps its indices,
    /// as a run of quads does, sends only vertices. Changing an index buffer
    /// also makes drivers scan it again.
    indices: Vec<u16>,
    /// This run's part of the frame's batches.
    batches: Range<usize>,
    primitives: PrimitiveStats,
    culled_items: u32,
    /// Its batches were written this frame and still hold their texture's
    /// CPU pixel snapshots, which `release_snapshots` drops; kept batches
    /// dropped theirs in the frame that wrote them.
    holds_snapshots: bool,
}

/// Bytes of a cached run, which `build_frame` walks every frame, for
/// measuring tools (`tools/frame-planning-bench`). Not an API.
#[doc(hidden)]
pub const CACHED_RUN_BYTES: usize = std::mem::size_of::<CachedRun>();

/// Hands out slots, reusing those of runs that are gone.
#[derive(Debug, Default)]
struct SlotAllocator {
    free: Vec<GeometrySlot>,
    next: u32,
}

impl SlotAllocator {
    fn take(&mut self) -> GeometrySlot {
        self.free.pop().unwrap_or_else(|| {
            let slot = GeometrySlot::new(self.next);
            self.next += 1;
            slot
        })
    }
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
    /// Where prewarm batches, rebuilt every frame, start in `frame`.
    prewarm_start: usize,
    prewarm_slot: Option<GeometrySlot>,
    prewarm_vertex_floats: usize,
    prewarm_indices: Vec<u16>,
    slots: SlotAllocator,
    /// Slots freed between frames, for the next frame to release.
    released: Vec<GeometrySlot>,
    /// The last frame's geometry has not been reported as applied. Geometry
    /// exists only for the frame that sends it, so until then the slots may
    /// hold neither frame's.
    awaiting_upload: bool,
    // Reused storage for frames whose list of runs changed.
    previous_runs: Vec<CachedRun>,
    /// `previous_runs` before this one are already placed or released.
    previous_cursor: usize,
    previous_batches: Vec<Batch>,
    /// The prewarm primitives, which come as a list.
    primitives: Vec<RenderPrimitive>,
    /// The indices and batches of the run being written, until it is placed;
    /// its vertices go straight into `frame`.
    run_indices: Vec<u16>,
    run_batches: Vec<Batch>,
    stats: LayerRunStats,
}

/// A run just written by `write_run`: its vertices in the frame's, its
/// indices and batches in `run_indices` and `run_batches`.
struct WrittenRun {
    vertices: Range<usize>,
    primitives: PrimitiveStats,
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
        if self.awaiting_upload {
            // The host stopped between building the frame and applying it.
            self.forget();
        }
        self.awaiting_upload = true;
        self.stats = LayerRunStats::default();
        self.frame.vertices.clear();
        self.frame.indices.clear();
        self.frame.uploads.runs.clear();
        self.frame.uploads.releases.clear();
        self.frame.uploads.releases.append(&mut self.released);
        self.frame.batches.truncate(self.prewarm_start);

        // While the list of runs lines up with the cached one, a run either
        // stays as it is or takes new geometry in its own slot.
        let mut next = 0;
        while next < runs.len() && next < self.runs.len() && self.runs[next].key == runs[next].key {
            if self.reusable(&self.runs[next], &runs[next], residency) {
                self.set_uniforms(next, &runs[next]);
                self.stats.reused += 1;
            } else {
                let (extraction, written) = measure(ProbePart::Extraction, || {
                    self.write_run(next, source, planner)
                })?;
                measure(ProbePart::Placement, || {
                    self.replace_run(next, extraction, written, &runs[next])
                });
                self.stats.rebuilt += 1;
            }
            next += 1;
        }
        if next < runs.len() || next < self.runs.len() {
            self.rearrange_runs(runs, next, source, planner, residency)?;
        }

        self.prewarm_start = self.frame.batches.len();
        self.frame.first_prewarm_batch = self.prewarm_start;
        self.primitives.clear();
        source.extract_prewarm(&mut self.primitives);
        if self.primitives.is_empty() {
            if let Some(slot) = self.prewarm_slot.take() {
                self.frame.uploads.releases.push(slot);
                self.slots.free.push(slot);
            }
            self.prewarm_vertex_floats = 0;
            self.prewarm_indices.clear();
        } else {
            let written = measure(ProbePart::Batching, || self.write_prewarm(planner))?;
            let slots = &mut self.slots;
            let slot = *self.prewarm_slot.get_or_insert_with(|| slots.take());
            send_geometry(
                &mut self.frame,
                &written,
                &self.run_indices,
                slot,
                self.prewarm_vertex_floats,
                &mut self.prewarm_indices,
            );
            self.prewarm_vertex_floats = written.vertices.len();
            append_batches(
                &mut self.frame,
                &mut self.run_batches,
                slot,
                LayerTransform::IDENTITY,
                LayerColor::identity(),
            );
        }
        self.primitives.clear();
        self.run_indices.clear();

        let mut primitives = PrimitiveStats::default();
        let mut total_bytes = (self.prewarm_vertex_floats * std::mem::size_of::<f32>()
            + std::mem::size_of_val(self.prewarm_indices.as_slice()))
            as u64;
        for run in &self.runs {
            primitives.quads += run.primitives.quads;
            primitives.meshes += run.primitives.meshes;
            primitives.total += run.primitives.total;
            self.stats.culled_items += run.culled_items;
            total_bytes += (run.vertex_floats * std::mem::size_of::<f32>()
                + std::mem::size_of_val(run.indices.as_slice())) as u64;
        }
        self.frame.finish(primitives, total_bytes, self.stats);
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

    /// Extract run `index` and batch it as it comes, its vertices written
    /// straight into the frame's (`WrittenRun`).
    fn write_run(
        &mut self,
        index: usize,
        source: &mut impl RunSource,
        planner: &BatchPlanner,
    ) -> anyhow::Result<(RunExtraction, WrittenRun)> {
        self.run_indices.clear();
        self.run_batches.clear();
        let start = self.frame.vertices.len();
        let mut writer = BatchWriter::new(
            &mut self.frame.vertices,
            start,
            &mut self.run_indices,
            &mut self.run_batches,
            0,
            planner.capabilities(),
        );
        let extraction = source.extract_run(index, &mut writer);
        let (primitives, _) = writer.finish()?;
        let vertices = start..self.frame.vertices.len();
        Ok((
            extraction,
            WrittenRun {
                vertices,
                primitives,
            },
        ))
    }

    /// Batch the prewarm primitives like a run of their own.
    fn write_prewarm(&mut self, planner: &BatchPlanner) -> anyhow::Result<WrittenRun> {
        self.run_indices.clear();
        self.run_batches.clear();
        let start = self.frame.vertices.len();
        let mut writer = BatchWriter::new(
            &mut self.frame.vertices,
            start,
            &mut self.run_indices,
            &mut self.run_batches,
            0,
            planner.capabilities(),
        )
        .for_prewarm();
        for primitive in &self.primitives {
            writer.append(primitive)?;
        }
        let (primitives, _) = writer.finish()?;
        let vertices = start..self.frame.vertices.len();
        Ok(WrittenRun {
            vertices,
            primitives,
        })
    }

    /// Give cached run `index` the run just written. Its batches can change
    /// in number, which moves later runs' batches in the frame but not their
    /// geometry.
    fn replace_run(
        &mut self,
        index: usize,
        extraction: RunExtraction,
        written: WrittenRun,
        run: &RenderRun,
    ) {
        let cached = &mut self.runs[index];
        send_geometry(
            &mut self.frame,
            &written,
            &self.run_indices,
            cached.slot,
            cached.vertex_floats,
            &mut cached.indices,
        );
        cached.vertex_floats = written.vertices.len();
        cached.stamp = run.stamp;
        cached.primitives = written.primitives;
        cached.culled_items = extraction.culled_items;
        cached.holds_snapshots = true;
        let old = cached.batches.clone();
        let (slot, count) = (cached.slot, self.run_batches.len());
        cached.batches = old.start..old.start + count;
        let transform = LayerTransform::from_transform(extraction.transform);
        let placed = self.run_batches.drain(..).map(|batch| Batch {
            geometry: slot,
            transform,
            color: run.color,
            ..batch
        });
        drop(self.frame.batches.splice(old.clone(), placed));
        if count != old.len() {
            for later in &mut self.runs[index + 1..] {
                later.batches.start = later.batches.start - old.len() + count;
                later.batches.end = later.batches.end - old.len() + count;
            }
        }
    }

    /// The list of runs changed from run `first` on: runs were added, removed
    /// or reordered. Lay out the rest of the frame's batches again. A run found
    /// further along the old list keeps its slot, so only what changed is sent.
    fn rearrange_runs(
        &mut self,
        runs: &[RenderRun],
        first: usize,
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<()> {
        let batch_start = self
            .runs
            .get(first)
            .map_or(self.frame.batches.len(), |run| run.batches.start);
        self.previous_runs.clear();
        self.previous_runs.extend(self.runs.drain(first..));
        self.previous_batches.clear();
        self.previous_batches
            .extend(self.frame.batches.drain(batch_start..));

        self.previous_cursor = 0;
        for (index, run) in runs.iter().enumerate().skip(first) {
            let cursor = self.previous_cursor;
            let found = self.previous_runs[cursor..]
                .iter()
                .position(|cached| cached.key == run.key)
                .map(|offset| cursor + offset);
            if let Some(found) = found {
                // Old runs passed over cannot be found again.
                for skipped in &self.previous_runs[cursor..found] {
                    self.frame.uploads.releases.push(skipped.slot);
                    self.slots.free.push(skipped.slot);
                }
                self.previous_cursor = found + 1;
            }
            let reusable = found.is_some_and(|found| {
                let cached = &self.previous_runs[found];
                cached.stamp == run.stamp
                    && self.previous_batches[relative(&cached.batches, batch_start)]
                        .iter()
                        .all(|batch| residency.holds_current(&batch.texture))
            });
            let batches_before = self.frame.batches.len();
            let mut placed = match found {
                Some(found) => {
                    let cached = &mut self.previous_runs[found];
                    let indices = std::mem::take(&mut cached.indices);
                    CachedRun {
                        indices,
                        ..cached.clone()
                    }
                }
                None => CachedRun {
                    key: run.key,
                    stamp: run.stamp,
                    slot: self.slots.take(),
                    vertex_floats: 0,
                    indices: Vec::new(),
                    batches: 0..0,
                    primitives: PrimitiveStats::default(),
                    culled_items: 0,
                    holds_snapshots: false,
                },
            };
            if reusable {
                let old = relative(&placed.batches, batch_start);
                self.frame
                    .batches
                    .extend_from_slice(&self.previous_batches[old]);
                self.stats.reused += 1;
            } else {
                let written = measure(ProbePart::Extraction, || {
                    self.write_run(index, source, planner)
                });
                let (extraction, written) = match written {
                    Ok(written) => written,
                    Err(error) => {
                        // Placed with the runs, its slot is given back with
                        // theirs when the failed frame is forgotten.
                        self.runs.push(placed);
                        return Err(error);
                    }
                };
                send_geometry(
                    &mut self.frame,
                    &written,
                    &self.run_indices,
                    placed.slot,
                    placed.vertex_floats,
                    &mut placed.indices,
                );
                placed.vertex_floats = written.vertices.len();
                placed.primitives = written.primitives;
                placed.culled_items = extraction.culled_items;
                placed.holds_snapshots = true;
                placed.stamp = run.stamp;
                append_batches(
                    &mut self.frame,
                    &mut self.run_batches,
                    placed.slot,
                    LayerTransform::from_transform(extraction.transform),
                    run.color,
                );
                self.stats.rebuilt += 1;
            }
            placed.batches = batches_before..self.frame.batches.len();
            self.runs.push(placed);
            if reusable {
                self.set_uniforms(self.runs.len() - 1, run);
            }
        }
        for gone in &self.previous_runs[self.previous_cursor..] {
            self.frame.uploads.releases.push(gone.slot);
            self.slots.free.push(gone.slot);
        }
        self.previous_runs.clear();
        self.previous_cursor = 0;
        self.previous_batches.clear();
        Ok(())
    }

    /// The GPU buffers now hold the frame's geometry: every buffer action of
    /// the frame was applied. A frame that never gets here is built again from
    /// nothing, so a host need not handle its failures.
    pub fn commit_uploaded(&mut self) {
        self.awaiting_upload = false;
    }

    /// Drop what only this frame needed, whether or not it was uploaded: the
    /// CPU pixel snapshots of the batches written this frame, the prewarm
    /// batches and the geometry to send. Kept batches dropped their
    /// snapshots in the frame that wrote them, so they are not walked again.
    /// Call after the frame's texture uploads were applied.
    pub fn release_snapshots(&mut self) {
        self.frame.batches.truncate(self.prewarm_start);
        for run in &mut self.runs {
            if std::mem::take(&mut run.holds_snapshots) {
                for batch in &mut self.frame.batches[run.batches.clone()] {
                    batch.texture.drop_pixels();
                }
            }
        }
        self.frame.vertices.clear();
        self.frame.indices.clear();
    }

    /// Forget everything, after a context loss or a reset: the next frame
    /// extracts every run and sends all geometry, and releases the old slots if
    /// the host still has them.
    pub fn forget(&mut self) {
        // A frame never applied never sent its releases: they go with the
        // next one.
        if std::mem::take(&mut self.awaiting_upload) {
            self.released.append(&mut self.frame.uploads.releases);
        }
        for slot in self
            .runs
            .drain(..)
            .map(|run| run.slot)
            .chain(
                self.previous_runs
                    .drain(self.previous_cursor..)
                    .map(|run| run.slot),
            )
            .chain(self.prewarm_slot.take())
        {
            self.released.push(slot);
            self.slots.free.push(slot);
        }
        // A slot released in the unapplied frame and taken again by one of its
        // runs came in twice, and failing frames one after another would keep
        // adding it. Once each, the list holds at most every slot handed out.
        // Sorting in place allocates nothing, and the order does not matter:
        // the host applies every release before any replacement.
        self.released.sort_unstable();
        self.released.dedup();
        self.previous_runs.clear();
        self.previous_cursor = 0;
        self.frame.clear();
        self.prewarm_start = 0;
        self.prewarm_vertex_floats = 0;
        self.prewarm_indices.clear();
        self.previous_batches.clear();
        self.primitives.clear();
        self.run_indices.clear();
        self.run_batches.clear();
    }

    pub fn stats(&self) -> LayerRunStats {
        self.stats
    }
}

/// `range` of the frame's batches, relative to an old tail that started at `start`.
fn relative(range: &Range<usize>, start: usize) -> Range<usize> {
    range.start - start..range.end - start
}

/// Add a written run's geometry to the frame's uploads for `slot`, whose
/// buffers hold `old_vertex_floats` vertex floats and `old_indices`. Its
/// vertices are in the frame's already; its indices go there only if they
/// changed. An empty run replaces a filled store too, so it does not keep
/// the memory.
fn send_geometry(
    frame: &mut BatchFrame,
    written: &WrittenRun,
    indices: &[u16],
    slot: GeometrySlot,
    old_vertex_floats: usize,
    old_indices: &mut Vec<u16>,
) {
    let vertices =
        (old_vertex_floats != 0 || !written.vertices.is_empty()).then(|| written.vertices.clone());
    let indices = (old_indices.as_slice() != indices).then(|| {
        old_indices.clear();
        old_indices.extend_from_slice(indices);
        let start = frame.indices.len();
        frame.indices.extend_from_slice(indices);
        start..frame.indices.len()
    });
    frame.uploads.runs.push(GeometryUpload {
        slot,
        vertices,
        indices,
    });
}

/// Move a run's freshly written batches to the end of the frame's. Their
/// positions already refer to the run's own buffers.
fn append_batches(
    frame: &mut BatchFrame,
    batches: &mut Vec<Batch>,
    slot: GeometrySlot,
    transform: LayerTransform,
    color: LayerColor,
) {
    frame.batches.extend(batches.drain(..).map(|batch| Batch {
        geometry: slot,
        transform,
        color,
        ..batch
    }));
}

#[cfg(test)]
mod pinned_output_tests;
#[cfg(test)]
mod tests;
