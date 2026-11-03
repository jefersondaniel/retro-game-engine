//! Layer runs: the parts of the draw order hosts extract once and reuse while
//! nothing in them changes (ADR 0044).
//!
//! A **run** is a span of consecutive draw-order entries on one layer. A
//! layer with a priority of its own is exactly one run; layers that share a
//! priority interleave by `z` and split into several. Each run comes with a
//! `RunStamp` that changes exactly when the run's extracted primitives would:
//! - the layer's contents changed (an item created, destroyed, or set to a
//!   different value, a new layer clip; `items.rs`);
//! - the layer moved, for runs that bake the layer transform into positions
//!   (layer-space clips and snapped text need the final position);
//! - the draw order was rebuilt, for layers that share their priority;
//! - something the layer drew from changed in a way that moves what it
//!   extracted (`Dependency`): an atlas page grew, a palette variant moved
//!   to another row, glyph pages were dropped;
//! - the output size or scale changed: `output_epoch`; a graphics reset
//!   (`rebuild_all_layers`);
//! - the last extraction was incomplete (an item waiting for its file, text
//!   waiting for glyphs), which keeps the run volatile until it is complete.
//!
//! Resource changes rebuild only the layers that depend on them, the way
//! Godot's canvas items track the resources they use (`DependencyTracker`
//! in `servers/rendering/renderer_canvas_cull.cpp`). Each extraction records
//! the textures and palette rows a layer's primitives use. Most changes need
//! no rebuild at all: textures only gain texels (an atlas page gaining an
//! image, a palette page a row, a glyph page letters), so what was extracted
//! from them stays valid, and hosts reuse it while the resident texture is
//! the same size and at least as new (`engine_gl::TextureResidency`). A
//! finished load only matters to items waiting for it, whose layers are
//! volatile already. Freeing a resource removes the items showing it, which
//! marks their layers (`Renderer::remove_items_where`).
//!
//! Runs that do not bake are extracted in layer space, and hosts apply the
//! layer transform on the GPU, so moving such a layer (a camera, parallax,
//! screen shake) changes one uniform and nothing else. Such runs are culled
//! against the view plus half a view on every side (`extract/cull.rs`, ADR
//! 0046); when a layer that culled something moves far enough that its view
//! leaves that area, `begin_render_frame` marks it changed so it is
//! extracted again for the new view. The layer color (ADR 0051) is never part
//! of what is extracted, so it needs no stamp: every run carries the current
//! one. This module keeps no
//! geometry and no texture snapshots: hosts own what they cache, keyed by
//! `RunKey`, and an empty host cache just extracts every run again.

use std::collections::HashSet;

use crate::text::TextSnap;
use crate::Transform2D;

use super::extract::{
    append_prewarm_primitives, extract_item, layer_cull_area, layer_view,
    prepare_text_for_rendering, Cull, CullArea, LayerSpace,
};
use super::{
    ItemClip, LayerClip, LayerColor, LayerId, OrderedItemKind, RenderPrimitive, RenderTexture,
    Renderer, RendererOutputContext,
};

/// Identifies a run across frames: its layer, and which of the layer's runs
/// it is in draw order.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunKey {
    layer: LayerId,
    ordinal: u32,
}

/// Changes whenever a run's extracted primitives would change.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunStamp {
    content: u64,
    transform: u64,
    order: u64,
    resources: u64,
    output: u64,
    volatile: u64,
}

/// What extracting a run produced besides its primitives.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunExtraction {
    /// The transform hosts apply on the GPU to the run's positions.
    pub transform: Transform2D,
    /// Items of the run culled because they cannot show (ADR 0046).
    pub culled_items: u32,
}

/// One run of this frame's draw order, in order.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderRun {
    pub key: RunKey,
    pub stamp: RunStamp,
    /// The transform hosts apply on the GPU to the run's positions: the
    /// layer transform for runs extracted in layer space, identity for runs
    /// that bake it.
    pub transform: Transform2D,
    /// The layer color hosts apply on the GPU to the run's colors. Runs that
    /// bake their transform still take this one as a uniform.
    pub color: LayerColor,
}

/// Something extracted primitives refer to, whose change can make them
/// stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Dependency {
    /// A texture by id: an image's own texture, an atlas page, a glyph page.
    Texture(u64),
    /// One row of a palette page; draws of a palette variant carry it.
    PaletteRow { page: u64, row: u32 },
}

/// Per-layer revisions and what the last extraction found.
#[derive(Debug, Clone, Default)]
pub(super) struct LayerChanges {
    content_revision: u64,
    transform_revision: u64,
    /// The last extraction baked the layer transform into positions.
    baked: bool,
    /// The last extraction was incomplete.
    volatile: bool,
    /// The layer-space area the last extraction culled against, if it
    /// culled anything; the layer is extracted again once its view leaves
    /// it.
    cull_area: Option<CullArea>,
    /// What the last extraction's primitives refer to.
    uses: HashSet<Dependency>,
}

impl LayerChanges {
    pub(super) fn content_changed(&mut self) {
        self.content_revision += 1;
    }

    pub(super) fn transform_moved(&mut self) {
        self.transform_revision += 1;
    }
}

/// A span of `render_order` on one layer.
#[derive(Debug, Clone, Copy)]
struct RunSpan {
    layer: LayerId,
    ordinal: u32,
    start: usize,
    end: usize,
    shares_priority: bool,
}

#[derive(Debug, Default)]
pub(super) struct RunState {
    spans: Vec<RunSpan>,
    order_revision: u64,
    resource_epoch: u64,
    output: Option<RendererOutputContext>,
    output_epoch: u64,
    frame: u64,
    /// Reused for glyph pages the glyph cache dropped.
    dropped_glyph_pages: Vec<u64>,
}

impl Renderer {
    /// An item on `layer` was created, removed, or changed.
    pub(super) fn mark_layer_changed(&mut self, layer: LayerId) {
        if let Some(state) = self.layers.get_mut(&layer) {
            state.changes.content_changed();
        }
    }

    /// Everything extracted may be stale (a graphics reset changed the
    /// texture limits): every run is extracted again.
    pub(super) fn rebuild_all_layers(&mut self) {
        self.runs.resource_epoch += 1;
    }

    /// `dependency` changed so that what was extracted from it is stale:
    /// rebuild the layers whose last extraction used it.
    pub(super) fn dependency_changed(&mut self, dependency: Dependency) {
        for layer in self.layers.values_mut() {
            if layer.changes.uses.contains(&dependency) {
                layer.changes.content_changed();
            }
        }
    }

    /// Rebuild the layers that drew from glyph pages the glyph cache has
    /// dropped since the last call (a font unloaded, the scale changed).
    pub(super) fn apply_dropped_glyph_pages(&mut self) {
        let mut dropped = std::mem::take(&mut self.runs.dropped_glyph_pages);
        self.ttf_glyph_cache.take_dropped_pages(&mut dropped);
        for page in dropped.drain(..) {
            self.dependency_changed(Dependency::Texture(page));
        }
        self.runs.dropped_glyph_pages = dropped;
    }

    /// Split the freshly sorted draw order into runs.
    pub(super) fn rebuild_runs(&mut self) {
        self.runs.order_revision += 1;
        let spans = &mut self.runs.spans;
        spans.clear();
        let mut start = 0;
        while start < self.render_order.len() {
            let layer = self.render_order[start].layer;
            let mut end = start + 1;
            while end < self.render_order.len() && self.render_order[end].layer == layer {
                end += 1;
            }
            let ordinal = spans.iter().filter(|span| span.layer == layer).count() as u32;
            let priority = self.render_order[start].priority;
            let shares_priority = self
                .layers
                .iter()
                .any(|(id, other)| *id != layer && other.config.priority == priority);
            spans.push(RunSpan {
                layer,
                ordinal,
                start,
                end,
                shares_priority,
            });
            start = end;
        }
    }

    /// Start a frame: rebuild the draw order if needed, prepare text glyphs,
    /// and list this frame's runs in `runs`.
    pub(crate) fn begin_render_frame(
        &mut self,
        output_context: RendererOutputContext,
        runs: &mut Vec<RenderRun>,
    ) {
        runs.clear();
        self.pending.begin_extraction();
        self.rebuild_render_order_if_dirty();
        if self.runs.output != Some(output_context) {
            self.runs.output = Some(output_context);
            self.runs.output_epoch += 1;
        }
        prepare_text_for_rendering(self, output_context);
        self.apply_dropped_glyph_pages();
        self.refresh_moved_cull_areas();
        self.runs.frame += 1;
        let state = &self.runs;
        runs.extend(state.spans.iter().filter_map(|span| {
            let layer = self.layers.get(&span.layer)?;
            let changes = &layer.changes;
            Some(RenderRun {
                key: RunKey {
                    layer: span.layer,
                    ordinal: span.ordinal,
                },
                stamp: RunStamp {
                    content: changes.content_revision,
                    transform: if changes.baked {
                        changes.transform_revision
                    } else {
                        0
                    },
                    order: if span.shares_priority {
                        state.order_revision
                    } else {
                        0
                    },
                    resources: state.resource_epoch,
                    output: state.output_epoch,
                    volatile: if changes.volatile { state.frame } else { 0 },
                },
                transform: if changes.baked {
                    Transform2D::identity()
                } else {
                    layer.transform
                },
                color: layer.color,
            })
        }));
    }

    /// Layers extracted in layer space that culled items and whose view
    /// has since left the area they culled against are extracted again.
    fn refresh_moved_cull_areas(&mut self) {
        let viewport = self.viewport.size;
        for layer in self.layers.values_mut() {
            let changes = &mut layer.changes;
            let Some(area) = changes.cull_area else {
                continue;
            };
            let covered =
                layer_view(viewport, layer.transform).is_some_and(|view| area.contains(view));
            if changes.baked || !covered {
                changes.cull_area = None;
                changes.content_changed();
            }
        }
    }

    /// Append run `index` of the last `begin_render_frame`'s list, culled,
    /// and return the transform hosts apply to it on the GPU.
    pub(crate) fn extract_run_into(
        &mut self,
        index: usize,
        output_context: RendererOutputContext,
        primitives: &mut Vec<RenderPrimitive>,
    ) -> RunExtraction {
        let nothing = RunExtraction {
            transform: Transform2D::identity(),
            culled_items: 0,
        };
        let Some(span) = self.runs.spans.get(index).copied() else {
            return nothing;
        };
        let Some(layer_transform) = self.layers.get(&span.layer).map(|layer| layer.transform)
        else {
            return nothing;
        };
        let baked = self.layer_needs_baking(span.layer);
        let viewport = self.viewport.size;
        let (space, cull) = if baked {
            (LayerSpace::Baked, Cull::screen(viewport))
        } else {
            let area = layer_view(viewport, layer_transform).map(layer_cull_area);
            (LayerSpace::Local, area.map_or(Cull::Off, Cull::Layer))
        };
        // Note what this run alone leaves incomplete.
        let waiting_before = std::mem::replace(&mut self.pending.waiting_on_loads, false);
        let glyph_gaps_before = self.ttf_glyph_cache.incomplete_items();
        if span.ordinal == 0 {
            if let Some(layer) = self.layers.get_mut(&span.layer) {
                layer.changes.uses.clear();
            }
        }
        let mut culled_items = 0;
        for entry in span.start..span.end {
            let ordered = self.render_order[entry];
            let start = primitives.len();
            if extract_item(self, ordered, space, cull, output_context, primitives) {
                culled_items += 1;
            }
            if let Some(layer) = self.layers.get_mut(&span.layer) {
                record_uses(&mut layer.changes.uses, &primitives[start..]);
            }
        }
        let incomplete = self.pending.waiting_on_loads
            || self.ttf_glyph_cache.incomplete_items() != glyph_gaps_before;
        self.pending.waiting_on_loads |= waiting_before;
        if let Some(layer) = self.layers.get_mut(&span.layer) {
            // A layer's runs share every stamp field, so they are extracted
            // together; the first one resets what the layer reports.
            if span.ordinal == 0 {
                layer.changes.volatile = false;
                layer.changes.cull_area = None;
            }
            layer.changes.baked = baked;
            layer.changes.volatile |= incomplete;
            if let (Cull::Layer(area), true) = (cull, culled_items > 0) {
                layer.changes.cull_area = Some(area);
            }
        }
        RunExtraction {
            transform: if baked {
                Transform2D::identity()
            } else {
                layer_transform
            },
            culled_items,
        }
    }

    pub(crate) fn extract_prewarm_into(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        append_prewarm_primitives(self, primitives);
    }

    /// Whether a layer's positions must include its transform: its clip is
    /// in layer space, or one of its items clips in its own space, or one of
    /// its texts snaps to physical pixels. Scissors and snapping are
    /// computed on the CPU from final positions. Decided for the whole layer,
    /// so all of its runs agree.
    fn layer_needs_baking(&self, layer: LayerId) -> bool {
        let layer_clipped = self
            .layers
            .get(&layer)
            .is_some_and(|state| matches!(state.clip, Some(LayerClip::Layer(_))));
        layer_clipped
            || self
                .runs
                .spans
                .iter()
                .filter(|span| span.layer == layer)
                .flat_map(|span| &self.render_order[span.start..span.end])
                .any(|ordered| match ordered.kind {
                    OrderedItemKind::Sprite(item) => self
                        .sprites
                        .get(&item)
                        .is_some_and(|sprite| matches!(sprite.clip, Some(ItemClip::Local(_)))),
                    OrderedItemKind::Mesh(item) => self
                        .meshes
                        .get(&item)
                        .is_some_and(|mesh| matches!(mesh.clip, Some(ItemClip::Local(_)))),
                    OrderedItemKind::Text(item) => self.texts.get(&item).is_some_and(|text| {
                        matches!(text.clip, Some(ItemClip::Local(_)))
                            || text.options.snap != TextSnap::Never
                    }),
                })
    }
}

/// Note the textures and palette rows `primitives` draw from. Neighbors
/// usually share a texture, so repeats are skipped before hashing.
fn record_uses(uses: &mut HashSet<Dependency>, primitives: &[RenderPrimitive]) {
    let mut last = None;
    for primitive in primitives {
        let texture = match primitive {
            RenderPrimitive::Quad(quad) => &quad.texture,
            RenderPrimitive::Mesh(mesh) => &mesh.texture,
        };
        let (texture, row) = match texture {
            RenderTexture::Image { snapshot, .. } => (snapshot.id, None),
            RenderTexture::Indexed {
                indices,
                palette,
                palette_row,
                ..
            } => (
                indices.id,
                Some(Dependency::PaletteRow {
                    page: palette.id,
                    row: *palette_row,
                }),
            ),
            RenderTexture::GlyphAtlas { page, .. } => (page.id, None),
            // Bitmap font pages never change.
            RenderTexture::BitmapFontPage { .. } => continue,
        };
        if last == Some((texture, row)) {
            continue;
        }
        last = Some((texture, row));
        uses.insert(Dependency::Texture(texture));
        if let Some(row) = row {
            uses.insert(row);
        }
    }
}
