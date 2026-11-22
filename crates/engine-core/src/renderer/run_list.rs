//! The frame's run list, kept by the host between frames and rewritten only
//! where layers changed (ADR 0082).
//!
//! `begin_render_frame` fills a host's `RunList` with one `RenderRun` per run
//! of the draw order (`layer_runs.rs`). When the list is the one this
//! renderer filled last, and nothing that every run is stamped with moved
//! (the draw order, the output, a graphics reset), only the runs of the layers
//! marked in `ChangedLayers` are written again, and the list names them, in
//! order, as `changed`: every other run is as the last fill left it, key,
//! stamp, transform and color. Hosts that kept what they built from that
//! last fill can look at the changed runs alone (`engine_gl::LayerRunCache`).
//! Otherwise the whole list is written and `changed_since` answers `None`, so
//! a host compares every run. A frame of a scene where most layers are hidden,
//! empty or still therefore costs what its changed layers cost, not what all
//! of its layers do.
//!
//! A layer stamped volatile (incomplete) stamps itself with the frame number,
//! so it stays marked for as long as it is volatile.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::Transform2D;

use super::layer_runs::{refresh_cull_area, RenderRun, RunKey, RunStamp};
use super::{Layer, LayerId, Renderer};

/// The runs of a frame in draw order, filled by
/// `engine_core::host::begin_render_frame` into a list the host keeps from
/// frame to frame.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct RunList {
    runs: Vec<RenderRun>,
    /// Indices of the runs written by this fill, ascending, when it updated
    /// the fill `updated` in place.
    changed: Vec<u32>,
    /// Unique to this fill; 0 before the first.
    serial: u64,
    updated: Option<u64>,
}

impl RunList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn runs(&self) -> &[RenderRun] {
        &self.runs
    }

    /// Identifies this fill of the list, for `changed_since`.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The indices of the runs that may differ from what the fill `serial`
    /// listed, ascending, if this fill updated that one in place: every
    /// other run has the same key, stamp, transform and color. `None` when
    /// this fill is not that one updated, so any run may differ.
    pub fn changed_since(&self, serial: u64) -> Option<&[u32]> {
        (self.updated == Some(serial)).then_some(self.changed.as_slice())
    }
}

/// Fill serials are unique in the process, so a list filled by another
/// renderer never passes for one this renderer filled.
fn next_fill_serial() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What the renderer's last fill was made from: when any of it differs, the
/// next fill writes the whole list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ListedFrom {
    serial: u64,
    order_generation: u64,
    resource_epoch: u64,
    output_epoch: u64,
}

impl Renderer {
    /// List this frame's runs into `list`, after everything that can change
    /// them this frame has run.
    pub(super) fn list_runs(&mut self, list: &mut RunList) {
        let mut listed_from = ListedFrom {
            serial: list.serial,
            order_generation: self.draw_order.generation(),
            resource_epoch: self.runs.resource_epoch,
            output_epoch: self.runs.output_epoch,
        };
        let in_place = list.serial != 0 && self.runs.listed_from == Some(listed_from);
        // Listing in place checks each marked layer's culling area as it goes.
        self.refresh_moved_cull_areas(!in_place);
        let serial = next_fill_serial();
        listed_from.serial = serial;
        if in_place {
            self.list_changed_runs(list);
            list.updated = Some(list.serial);
            #[cfg(test)]
            assert_eq!(
                list.runs,
                self.every_run_for_tests(),
                "a list updated in place must equal a whole one"
            );
        } else {
            self.list_every_run(list);
            list.updated = None;
        }
        list.serial = serial;
        self.runs.listed_from = Some(listed_from);
    }

    fn list_every_run(&mut self, list: &mut RunList) {
        list.runs.clear();
        list.changed.clear();
        let Self {
            layers,
            draw_order,
            runs: state,
            ..
        } = self;
        list.runs.extend(draw_order.spans.iter().filter_map(|span| {
            let layer = layers.get(&span.layer)?;
            Some(render_run(state, layer, span.layer, span.ordinal))
        }));
        // Every run is listed now; volatile layers stay marked for the next.
        let taken = state.changed_layers.take_runs();
        for id in &taken {
            if let Some(layer) = layers.get_mut(id) {
                layer.changes.marks_mut().runs_listed();
            }
        }
        for (id, layer) in layers.iter_mut() {
            if layer.changes.volatile() {
                state
                    .changed_layers
                    .mark_runs(*id, layer.changes.marks_mut());
            }
        }
        state.changed_layers.return_runs(taken);
    }

    fn list_changed_runs(&mut self, list: &mut RunList) {
        list.changed.clear();
        let viewport = self.viewport.size;
        let Self {
            layers,
            runs: state,
            ..
        } = self;
        let taken = state.changed_layers.take_runs();
        for id in &taken {
            let Some(layer) = layers.get_mut(id) else {
                continue;
            };
            // While the layer is still marked, a view that left its culling
            // area marks it for glyphs alone.
            refresh_cull_area(layer, viewport, &mut state.changed_layers);
            layer.changes.marks_mut().runs_listed();
            for (ordinal, &index) in layer.order.run_indices().iter().enumerate() {
                list.runs[index as usize] = render_run(state, layer, *id, ordinal as u32);
                list.changed.push(index);
            }
            if layer.changes.volatile() {
                state
                    .changed_layers
                    .mark_runs(*id, layer.changes.marks_mut());
            }
        }
        state.changed_layers.return_runs(taken);
        list.changed.sort_unstable();
    }
}

#[cfg(test)]
impl Renderer {
    fn every_run_for_tests(&self) -> Vec<RenderRun> {
        self.draw_order
            .spans
            .iter()
            .filter_map(|span| {
                let layer = self.layers.get(&span.layer)?;
                Some(render_run(&self.runs, layer, span.layer, span.ordinal))
            })
            .collect()
    }
}

/// Run `ordinal` of `layer` as this frame lists it.
fn render_run(
    state: &super::layer_runs::RunState,
    layer: &Layer,
    id: LayerId,
    ordinal: u32,
) -> RenderRun {
    let changes = &layer.changes;
    RenderRun {
        key: RunKey::new(id, ordinal),
        stamp: RunStamp::new(state, changes),
        transform: if changes.baked() {
            Transform2D::identity()
        } else {
            layer.transform
        },
        color: layer.color,
    }
}
