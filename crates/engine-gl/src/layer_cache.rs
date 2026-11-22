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
//!
//! A steady frame costs what changed in it, not what the scene holds (ADR
//! 0087). When the host's `RunList` is the one the cache built from last
//! frame, updated in place, it names the runs that may have changed; every
//! other run has the same key, stamp, transform and color, so its batches
//! are already right and the cache does not look at it. Nor does it check
//! such a run's textures again while `TextureResidency::epoch` stays where
//! it was when they were last found resident: only the runs written last
//! frame, whose textures were uploaded since, are checked. Any other list,
//! or a list of another length, compares every run as before.

use std::ops::Range;

use engine_core::host::{PrimitiveSink, RenderRun, RunExtraction, RunKey, RunList, RunStamp};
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

impl CachedRun {
    /// Bytes of geometry the run keeps on the GPU.
    fn geometry_bytes(&self) -> u64 {
        (self.vertex_floats * std::mem::size_of::<f32>()
            + std::mem::size_of_val(self.indices.as_slice())) as u64
    }
}

/// What the frame's stats sum over every cached run, kept up to date as runs
/// are written, so a frame that writes few runs does not walk them all.
#[derive(Debug, Clone, Copy, Default)]
struct RunTotals {
    primitives: PrimitiveStats,
    culled_items: u32,
    geometry_bytes: u64,
}

impl RunTotals {
    fn of(runs: &[CachedRun]) -> Self {
        let mut totals = Self::default();
        for run in runs {
            totals.add(run);
        }
        totals
    }

    fn add(&mut self, run: &CachedRun) {
        self.primitives.quads += run.primitives.quads;
        self.primitives.meshes += run.primitives.meshes;
        self.primitives.total += run.primitives.total;
        self.culled_items += run.culled_items;
        self.geometry_bytes += run.geometry_bytes();
    }

    fn remove(&mut self, run: &CachedRun) {
        self.primitives.quads -= run.primitives.quads;
        self.primitives.meshes -= run.primitives.meshes;
        self.primitives.total -= run.primitives.total;
        self.culled_items -= run.culled_items;
        self.geometry_bytes -= run.geometry_bytes();
    }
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
    totals: RunTotals,
    /// The `RunList` fill `runs` were built from, once a frame built whole.
    built_from: Option<u64>,
    /// The residency epoch at which every run not in `written` was last
    /// found with its textures resident (`reusable`).
    checked_epoch: Option<u64>,
    /// The runs written this frame, ascending: their batches hold pixel
    /// snapshots until `release_snapshots`, and next frame they are checked
    /// against residency, which their uploads changed.
    written: Vec<u32>,
    /// `written` has runs whose snapshots `release_snapshots` has not
    /// dropped yet.
    snapshots_held: bool,
    /// Reused: last frame's `written`, then the runs a frame looks at.
    unchecked: Vec<u32>,
    visits: Vec<u32>,
    /// How many runs the last frame looked at.
    #[cfg(test)]
    visited: usize,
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
        runs: &RunList,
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
        list: &RunList,
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<()> {
        if self.awaiting_upload {
            // The host stopped between building the frame and applying it.
            self.forget();
        }
        if self.snapshots_held {
            // The host did not release last frame's snapshots.
            self.drop_written_snapshots();
        }
        self.awaiting_upload = true;
        self.stats = LayerRunStats::default();
        self.frame.vertices.clear();
        self.frame.indices.clear();
        self.frame.uploads.runs.clear();
        self.frame.uploads.releases.clear();
        self.frame.uploads.releases.append(&mut self.released);
        self.frame.batches.truncate(self.prewarm_start);
        std::mem::swap(&mut self.unchecked, &mut self.written);
        self.written.clear();

        let runs = list.runs();
        let epoch = residency.epoch();
        let changed = self
            .built_from
            .take()
            .and_then(|serial| list.changed_since(serial))
            .filter(|_| self.runs.len() == runs.len());
        match changed {
            Some(changed) => {
                self.update_changed_runs(runs, changed, epoch, source, planner, residency)?
            }
            None => self.update_every_run(runs, source, planner, residency)?,
        }
        self.built_from = Some(list.serial());
        self.checked_epoch = Some(epoch);
        self.snapshots_held = !self.written.is_empty();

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

        let prewarm_bytes = (self.prewarm_vertex_floats * std::mem::size_of::<f32>()
            + std::mem::size_of_val(self.prewarm_indices.as_slice()))
            as u64;
        self.stats.culled_items = self.totals.culled_items;
        self.frame.finish(
            self.totals.primitives,
            self.totals.geometry_bytes + prewarm_bytes,
            self.stats,
        );
        Ok(())
    }

    /// Compare every run with the cache's, as a list the cache did not
    /// build from last frame needs.
    fn update_every_run(
        &mut self,
        runs: &[RenderRun],
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<()> {
        #[cfg(test)]
        {
            self.visited = runs.len();
        }
        // While the list of runs lines up with the cached one, a run either
        // stays as it is or takes new geometry in its own slot.
        let mut next = 0;
        while next < runs.len() && next < self.runs.len() && self.runs[next].key == runs[next].key {
            if self.reusable(&self.runs[next], &runs[next], residency) {
                self.set_uniforms(next, &runs[next]);
                self.stats.reused += 1;
            } else {
                self.rebuild_run(next, &runs[next], source, planner)?;
            }
            next += 1;
        }
        if next < runs.len() || next < self.runs.len() {
            self.rearrange_runs(runs, next, source, planner, residency)?;
        }
        self.totals = RunTotals::of(&self.runs);
        Ok(())
    }

    /// The list is the one the cache built from last frame, updated in
    /// place: only the runs it names as `changed` can differ. Those, and
    /// the runs whose textures need checking again, are looked at, in
    /// order, as `update_every_run` would; every other run is kept as it is.
    fn update_changed_runs(
        &mut self,
        runs: &[RenderRun],
        changed: &[u32],
        epoch: u64,
        source: &mut impl RunSource,
        planner: &BatchPlanner,
        residency: &TextureResidency,
    ) -> anyhow::Result<()> {
        // Runs written last frame were not checked against residency since
        // their textures uploaded; after any other residency change, no run
        // is known to be resident.
        let mut visits = std::mem::take(&mut self.visits);
        visits.clear();
        if self.checked_epoch == Some(epoch) {
            visits.extend_from_slice(changed);
            visits.extend_from_slice(&self.unchecked);
            visits.sort_unstable();
            visits.dedup();
        } else {
            visits.extend(0..runs.len() as u32);
        }
        #[cfg(test)]
        {
            self.visited = visits.len();
        }
        let mut result = Ok(());
        for &index in &visits {
            let index = index as usize;
            let run = &runs[index];
            if self.reusable(&self.runs[index], run, residency) {
                // A run the list did not name has the transform and color
                // its batches already hold.
                if changed.binary_search(&(index as u32)).is_ok() {
                    self.set_uniforms(index, run);
                }
            } else if let Err(error) = self.rebuild_run(index, run, source, planner) {
                result = Err(error);
                break;
            }
        }
        self.visits = visits;
        result?;
        self.stats.reused = runs.len() as u32 - self.stats.rebuilt;
        Ok(())
    }

    /// Extract and batch run `index` again, in place.
    fn rebuild_run(
        &mut self,
        index: usize,
        run: &RenderRun,
        source: &mut impl RunSource,
        planner: &BatchPlanner,
    ) -> anyhow::Result<()> {
        let (extraction, written) = measure(ProbePart::Extraction, || {
            self.write_run(index, source, planner)
        })?;
        measure(ProbePart::Placement, || {
            self.replace_run(index, extraction, written, run)
        });
        self.stats.rebuilt += 1;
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
        self.totals.remove(cached);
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
        self.totals.add(cached);
        self.written.push(index as u32);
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
        self.drop_written_snapshots();
        self.frame.vertices.clear();
        self.frame.indices.clear();
    }

    fn drop_written_snapshots(&mut self) {
        for &index in &self.written {
            let run = &mut self.runs[index as usize];
            if std::mem::take(&mut run.holds_snapshots) {
                for batch in &mut self.frame.batches[run.batches.clone()] {
                    batch.texture.drop_pixels();
                }
            }
        }
        self.snapshots_held = false;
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
        self.totals = RunTotals::default();
        self.built_from = None;
        self.checked_epoch = None;
        self.written.clear();
        self.snapshots_held = false;
        self.unchecked.clear();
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

mod rearrange;

#[cfg(test)]
mod kept_list_tests;
#[cfg(test)]
mod pinned_output_tests;
#[cfg(test)]
mod tests;
