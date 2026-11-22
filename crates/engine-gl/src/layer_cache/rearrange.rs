//! Laying out the frame's batches again when the list of runs changed: runs
//! added, removed or reordered (ADR 0052). A run found further along the old
//! list keeps its slot, so only what changed is sent; one that is gone
//! releases its slot.

use engine_core::host::RenderRun;
use engine_core::planning_probe::{measure, ProbePart};

use super::{append_batches, relative, send_geometry, CachedRun, LayerRunCache, RunSource};
use crate::batch::{BatchPlanner, PrimitiveStats};
use crate::residency::TextureResidency;
use crate::state::LayerTransform;

impl LayerRunCache {
    /// The list of runs changed from run `first` on: runs were added, removed
    /// or reordered. Lay out the rest of the frame's batches again. A run found
    /// further along the old list keeps its slot, so only what changed is sent.
    pub(super) fn rearrange_runs(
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
                self.written.push(self.runs.len() as u32);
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
}
