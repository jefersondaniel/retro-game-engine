//! Which layers changed since a frame's planning last looked at them, so
//! that planning visits those and not every layer (ADR 0082).
//!
//! Two passes of `begin_render_frame` need it, and each consumes its own
//! list:
//! - the run list (`run_list.rs`) rewrites the runs of the layers in `runs`
//!   and leaves every other run as the last frame listed it; moving the
//!   culling area (`layer_runs.rs`) walks the same list first;
//! - glyph preparation (`extract/primitives.rs`) looks only at the layers in
//!   `glyphs`, as only their glyph stamp can have moved.
//!
//! A layer joins a list when something its run stamp, transform or color,
//! or its glyph stamp, is made from changes: `LayerChanges` records the
//! change and marks the layer in the same call, so no change can be missed.
//! What changes for every layer at once (the output, a graphics reset, the
//! draw order, the glyph cache key) makes the pass look at every layer
//! instead. A mark keeps a layer from joining a list twice, and a destroyed
//! layer leaves the lists (`ChangedLayers::forget`), so a list never holds
//! more entries than there are layers, however long the host goes without
//! planning a frame. Each pass empties its list every frame it plans, even
//! when it has nothing to do, as glyph preparation with no text.

use super::LayerId;

/// The layers each pass has yet to look at.
#[derive(Debug, Default)]
pub(super) struct ChangedLayers {
    runs: Vec<LayerId>,
    glyphs: Vec<LayerId>,
}

/// Whether a layer is in each of `ChangedLayers`' lists.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ChangeMarks {
    runs: bool,
    glyphs: bool,
}

impl ChangedLayers {
    /// `layer`'s runs list differently from now on.
    pub(super) fn mark_runs(&mut self, layer: LayerId, marks: &mut ChangeMarks) {
        if !marks.runs {
            marks.runs = true;
            self.runs.push(layer);
        }
    }

    /// `layer`'s glyph stamp may have moved.
    pub(super) fn mark_glyphs(&mut self, layer: LayerId, marks: &mut ChangeMarks) {
        if !marks.glyphs {
            marks.glyphs = true;
            self.glyphs.push(layer);
        }
    }

    pub(super) fn mark_all(&mut self, layer: LayerId, marks: &mut ChangeMarks) {
        self.mark_runs(layer, marks);
        self.mark_glyphs(layer, marks);
    }

    /// The layers whose runs changed, in the order they first changed.
    pub(super) fn runs(&self) -> &[LayerId] {
        &self.runs
    }

    /// Take the layers whose runs changed, for the run list to rewrite. The
    /// caller unmarks each with `ChangeMarks::runs_listed` and gives the
    /// emptied list back with `return_runs`, so its storage is reused.
    pub(super) fn take_runs(&mut self) -> Vec<LayerId> {
        std::mem::take(&mut self.runs)
    }

    /// Give back the list `take_runs` lent, emptied, keeping any layer
    /// marked since.
    pub(super) fn return_runs(&mut self, mut taken: Vec<LayerId>) {
        taken.clear();
        taken.append(&mut self.runs);
        self.runs = taken;
    }

    /// Take the layers whose glyph stamp may have moved, as `take_runs`.
    pub(super) fn take_glyphs(&mut self) -> Vec<LayerId> {
        std::mem::take(&mut self.glyphs)
    }

    pub(super) fn return_glyphs(&mut self, mut taken: Vec<LayerId>) {
        taken.clear();
        taken.append(&mut self.glyphs);
        self.glyphs = taken;
    }

    /// `layer` was destroyed with `marks`: take it off the lists it is on.
    pub(super) fn forget(&mut self, layer: LayerId, marks: ChangeMarks) {
        if marks.runs {
            self.runs.retain(|id| *id != layer);
        }
        if marks.glyphs {
            self.glyphs.retain(|id| *id != layer);
        }
    }

    /// How many layers each list holds: runs, then glyphs.
    #[cfg(test)]
    pub(super) fn lengths(&self) -> [usize; 2] {
        [self.runs.len(), self.glyphs.len()]
    }
}

impl ChangeMarks {
    /// The run list has rewritten the layer's runs.
    pub(super) fn runs_listed(&mut self) {
        self.runs = false;
    }

    /// Glyph preparation has looked at the layer.
    pub(super) fn glyphs_checked(&mut self) {
        self.glyphs = false;
    }
}
