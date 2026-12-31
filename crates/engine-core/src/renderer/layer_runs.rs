//! Layer runs: the parts of the draw order hosts extract once and reuse while
//! nothing in them changes (ADR 0044).
//!
//! A **run** is a span of a layer's items that draw with no other layer between
//! them (`draw_order.rs`). A layer with a priority of its own is exactly one
//! run; layers that share a priority interleave by `z` and split into several.
//! Each run comes with a
//! `RunStamp` that changes exactly when the run's extracted primitives would:
//! - the layer's contents changed (an item created, destroyed, or set to a
//!   different value, a new layer clip; `items.rs`);
//! - the layer moved, for runs that bake the layer transform into positions
//!   (layer-space clips and snapped text need the final position);
//! - the layer's run boundaries moved: another layer sharing its priority now
//!   draws between different items of this one;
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
//! 0046); when a layer that dropped something moves far enough that its view
//! leaves that area, `begin_render_frame` marks it changed so it is
//! extracted again for the new view. The layer color (ADR 0051) is never part
//! of what is extracted, so it needs no stamp: every run carries the current
//! one. This module keeps no
//! geometry and no texture snapshots: hosts own what they cache, keyed by
//! `RunKey`, and an empty host cache just extracts every run again.
//!
//! Every change above marks its layer (`changed_layers.rs`), so a frame
//! visits only the layers that changed: the run list rewrites their runs
//! alone (`run_list.rs`), and only their culling areas are checked against
//! where they moved (ADR 0087).

use std::collections::HashSet;
use std::hash::BuildHasherDefault;

use glam::UVec2;

use crate::planning_probe::{measure, ProbePart};
use crate::Transform2D;

use super::changed_layers::{ChangeMarks, ChangedLayers};
use super::run_list::{ListedFrom, RunList};

use super::extract::{
    append_prewarm_primitives, extract_item, extraction_transform, layer_cull_area, layer_view,
    prepare_text_for_rendering, Cull, CullArea, CullingSink, LayerSpace, SourceTextures,
};
use super::item_store::IdHasher;
use super::output_scale::QuantizedOutputScale;
use super::{
    ItemClip, LayerClip, LayerColor, LayerId, OrderedItemKind, PrimitiveSink, RenderPrimitive,
    RenderTexture, Renderer, RendererOutputContext,
};

/// Identifies a run across frames: its layer, and which of the layer's runs
/// it is in draw order.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunKey {
    layer: LayerId,
    ordinal: u32,
}

impl RunKey {
    pub(super) fn new(layer: LayerId, ordinal: u32) -> Self {
        Self { layer, ordinal }
    }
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

impl RunStamp {
    /// The stamp of a run of the layer with `changes`, this frame.
    pub(super) fn new(state: &RunState, changes: &LayerChanges) -> Self {
        Self {
            content: changes.content_revision,
            transform: if changes.baked {
                changes.transform_revision
            } else {
                0
            },
            order: changes.order_revision,
            resources: state.resource_epoch,
            output: state.output_epoch,
            volatile: if changes.volatile { state.frame } else { 0 },
        }
    }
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
#[derive(Debug, Clone)]
pub(super) struct LayerChanges {
    /// The layer these are the changes of, to mark it changed.
    layer: LayerId,
    /// Which of `ChangedLayers`' lists it is in.
    marks: ChangeMarks,
    content_revision: u64,
    transform_revision: u64,
    /// Moves when the layer's run boundaries do (`draw_order.rs`).
    order_revision: u64,
    /// The last extraction baked the layer transform into positions.
    baked: bool,
    /// The last extraction was incomplete.
    volatile: bool,
    /// The layer-space area the layer's runs culled against, if any dropped
    /// anything, a whole item or part of one; the layer is extracted again
    /// once its view leaves it.
    cull_area: Option<CullArea>,
    /// What the layer's runs' primitives refer to.
    uses: UseRecorder,
    /// What `uses` and `cull_area` were found for.
    found_for: Option<FindingsKey>,
    /// What this layer's text glyphs were last completely prepared for. While
    /// it matches, preparing them again would find them all in the cache.
    glyphs_prepared: Option<GlyphStamp>,
    /// The glyph cache's `flushes` then: another number means they may be gone.
    prepared_after_flushes: u64,
    /// This frame's preparation includes this layer.
    preparing_glyphs: bool,
}

/// What the findings of a layer's runs (`LayerChanges::uses`, `cull_area`)
/// hold for: the layer's items and run boundaries, its transform when it is
/// baked, and the renderer's resources and output: the fields of every run's
/// stamp but `volatile`. A host may extract one run of a layer alone, as when
/// only that run's textures went, so a run extracted while the key holds adds
/// to what the layer's other runs found. When it moves, every run's stamp
/// does, hosts extract them all again, and the first one starts the findings
/// over. A baked layer that moved culls against the screen at its new place,
/// so it finds what is on screen now, not what was. A layer in layer space
/// leaves its transform out, as its stamp does, and keeps the area its runs'
/// views share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FindingsKey {
    content: u64,
    transform: u64,
    order: u64,
    resources: u64,
    output: u64,
}

impl FindingsKey {
    fn new(state: &RunState, changes: &LayerChanges, baked: bool) -> Self {
        Self {
            content: changes.content_revision,
            transform: if baked { changes.transform_revision } else { 0 },
            order: changes.order_revision,
            resources: state.resource_epoch,
            output: state.output_epoch,
        }
    }
}

/// What decides which glyphs a layer's text needs and whether they are cached:
/// the layer's contents, its transform where that decides what is clipped away,
/// the output, and the raster scale. Other layers' changes do not matter, and
/// glyph pages dropped from under it mark the layer changed
/// (`Renderer::apply_dropped_glyph_pages`), or move `flushes` where extraction
/// does not record what a layer drew from.
#[derive(Debug, Clone, Copy, PartialEq)]
struct GlyphStamp {
    content: u64,
    transform: u64,
    cache: GlyphCacheKey,
}

/// The renderer-wide part of a `GlyphStamp`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GlyphCacheKey {
    resources: u64,
    output: u64,
    scale: QuantizedOutputScale,
    flushes: u64,
}

impl LayerChanges {
    pub(super) fn new(layer: LayerId) -> Self {
        Self {
            layer,
            marks: ChangeMarks::default(),
            content_revision: 0,
            transform_revision: 0,
            order_revision: 0,
            baked: false,
            volatile: false,
            cull_area: None,
            uses: UseRecorder::default(),
            found_for: None,
            glyphs_prepared: None,
            prepared_after_flushes: 0,
            preparing_glyphs: false,
        }
    }

    pub(super) fn marks(&self) -> ChangeMarks {
        self.marks
    }

    pub(super) fn marks_mut(&mut self) -> &mut ChangeMarks {
        &mut self.marks
    }

    pub(super) fn baked(&self) -> bool {
        self.baked
    }

    /// A flat extraction baked the layer transform into positions.
    pub(super) fn extracted_flat(&mut self) {
        self.baked = true;
    }

    pub(super) fn volatile(&self) -> bool {
        self.volatile
    }

    /// Which items the layer's runs hold changed, though not the items. Only
    /// a draw order rebuild moves this, and it lists every run again.
    pub(super) fn runs_moved(&mut self) {
        self.order_revision += 1;
    }

    /// Decide whether this frame prepares this layer's glyphs. A hidden layer
    /// needs none, and showing it marks it changed. Only a layer marked for
    /// glyphs, or every layer when `cache` changed, needs asking: for any
    /// other, nothing its stamp is made from moved.
    pub(super) fn begin_glyph_preparation(
        &mut self,
        visible: bool,
        cache: GlyphCacheKey,
        flushes: u64,
    ) {
        let stamp = GlyphStamp {
            content: self.content_revision,
            transform: if self.baked {
                self.transform_revision
            } else {
                0
            },
            cache,
        };
        self.preparing_glyphs = visible && self.glyphs_prepared != Some(stamp);
        if self.preparing_glyphs {
            self.glyphs_prepared = Some(stamp);
            self.prepared_after_flushes = flushes;
        }
    }

    pub(super) fn preparing_glyphs(&self) -> bool {
        self.preparing_glyphs
    }

    /// Some text could not be prepared yet, so try again next frame.
    pub(super) fn glyphs_incomplete(&mut self, changed: &mut ChangedLayers) {
        self.glyphs_prepared = None;
        changed.mark_glyphs(self.layer, &mut self.marks);
    }

    /// No longer preparing glyphs this frame.
    pub(super) fn stop_preparing_glyphs(&mut self) {
        self.preparing_glyphs = false;
    }

    pub(super) fn content_changed(&mut self, changed: &mut ChangedLayers) {
        self.content_revision += 1;
        changed.mark_all(self.layer, &mut self.marks);
    }

    /// The layer moved: its runs carry the transform, and its glyph stamp
    /// moves only where it bakes the transform.
    pub(super) fn transform_moved(&mut self, changed: &mut ChangedLayers) {
        self.transform_revision += 1;
        changed.mark_runs(self.layer, &mut self.marks);
        if self.baked {
            changed.mark_glyphs(self.layer, &mut self.marks);
        }
    }

    /// The layer color changed: runs carry it, glyphs do not depend on it.
    pub(super) fn color_changed(&mut self, changed: &mut ChangedLayers) {
        changed.mark_runs(self.layer, &mut self.marks);
    }
}

/// A span of one layer's items in draw order (`LayerOrder`).
#[derive(Debug, Clone, Copy)]
pub(super) struct RunSpan {
    pub(super) layer: LayerId,
    pub(super) ordinal: u32,
    pub(super) start: usize,
    pub(super) end: usize,
}

#[derive(Debug, Default)]
pub(super) struct RunState {
    pub(super) resource_epoch: u64,
    output: Option<RendererOutputContext>,
    pub(super) output_epoch: u64,
    frame: u64,
    /// Reused for glyph pages the glyph cache dropped.
    dropped_glyph_pages: Vec<u64>,
    /// The glyph cache's `flushes` when a flat extraction last looked.
    pub(super) unrecorded_flushes: u64,
    /// The layers that changed since each pass last looked.
    pub(super) changed_layers: ChangedLayers,
    /// What the last run list was filled from (`run_list.rs`).
    pub(super) listed_from: Option<ListedFrom>,
    /// The viewport culling areas were last checked against; another one
    /// checks every layer's.
    cull_viewport: Option<UVec2>,
    /// The glyph cache key glyph preparation last ran with; another one
    /// checks every layer's glyph stamp.
    pub(super) glyphs_checked_with: Option<GlyphCacheKey>,
    /// Layers preparing glyphs this frame, to stop at the next.
    pub(super) glyphs_preparing: Vec<LayerId>,
    /// Reused for the runs glyph preparation visits.
    pub(super) glyph_runs: Vec<u32>,
}

#[cfg(test)]
impl Renderer {
    /// Whether the last frame prepared `layer`'s glyphs.
    pub(crate) fn prepared_glyphs_for_tests(&self, layer: LayerId) -> bool {
        self.layers[&layer].changes.preparing_glyphs
    }

    /// How many layers wait to be looked at by the run list, then by glyph
    /// preparation.
    pub(crate) fn changed_layers_for_tests(&self) -> [usize; 2] {
        self.runs.changed_layers.lengths()
    }
}

impl Renderer {
    pub(super) fn glyph_cache_key(&self, scale: QuantizedOutputScale) -> GlyphCacheKey {
        GlyphCacheKey {
            resources: self.runs.resource_epoch,
            output: self.runs.output_epoch,
            scale,
            flushes: self.runs.unrecorded_flushes,
        }
    }

    /// An item on `layer` was created, removed, or changed.
    pub(super) fn mark_layer_changed(&mut self, layer: LayerId) {
        if let Some(state) = self.layers.get_mut(&layer) {
            state.changes.content_changed(&mut self.runs.changed_layers);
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
            if layer.changes.uses.uses.contains(&dependency) {
                layer.changes.content_changed(&mut self.runs.changed_layers);
            }
        }
    }

    /// Rebuild the layers that drew from glyph pages the glyph cache has
    /// dropped since the last call (a font unloaded, the scale changed), and
    /// have hosts delete the textures of those pages: nothing draws them again.
    pub(super) fn apply_dropped_glyph_pages(&mut self) {
        let mut dropped = std::mem::take(&mut self.runs.dropped_glyph_pages);
        self.ttf_glyph_cache.take_dropped_pages(&mut dropped);
        for page in dropped.drain(..) {
            self.dependency_changed(Dependency::Texture(page));
            self.released_textures.push(page);
        }
        self.runs.dropped_glyph_pages = dropped;
    }

    /// Start a frame: rebuild the draw order if needed, prepare text glyphs,
    /// and list this frame's runs in `runs` (`run_list.rs`).
    pub(crate) fn begin_render_frame(
        &mut self,
        output_context: RendererOutputContext,
        runs: &mut RunList,
    ) {
        self.pending.begin_extraction();
        self.rebuild_draw_order_if_dirty();
        if self.runs.output != Some(output_context) {
            self.runs.output = Some(output_context);
            self.runs.output_epoch += 1;
        }
        prepare_text_for_rendering(self, output_context);
        self.apply_dropped_glyph_pages();
        self.runs.frame += 1;
        self.list_runs(runs);
    }

    /// Layers extracted in layer space that culled items and whose view
    /// has since left the area they culled against are extracted again.
    /// A view moves only with its layer's transform, which marks the layer,
    /// or with the viewport, so while the viewport stays only marked layers
    /// need looking at: here if `marked` is set, else by the caller as it
    /// lists them (`run_list.rs`).
    pub(super) fn refresh_moved_cull_areas(&mut self, marked: bool) {
        let viewport = self.viewport.size;
        let Self {
            layers,
            runs: state,
            ..
        } = self;
        if state.cull_viewport != Some(viewport) {
            state.cull_viewport = Some(viewport);
            for layer in layers.values_mut() {
                refresh_cull_area(layer, viewport, &mut state.changed_layers);
            }
            return;
        }
        if !marked {
            return;
        }
        // Marking again adds nothing to the list walked here.
        for index in 0..state.changed_layers.runs().len() {
            let id = state.changed_layers.runs()[index];
            if let Some(layer) = layers.get_mut(&id) {
                refresh_cull_area(layer, viewport, &mut state.changed_layers);
            }
        }
    }

    /// Append run `index` of the last `begin_render_frame`'s list, culled,
    /// and return the transform hosts apply to it on the GPU.
    pub(crate) fn extract_run_into(
        &mut self,
        index: usize,
        output_context: RendererOutputContext,
        sink: &mut dyn PrimitiveSink,
    ) -> RunExtraction {
        let nothing = RunExtraction {
            transform: Transform2D::identity(),
            culled_items: 0,
        };
        let Some(span) = self.draw_order.spans.get(index).copied() else {
            return nothing;
        };
        let Some(layer_transform) = self.layers.get(&span.layer).map(|layer| layer.transform)
        else {
            return nothing;
        };
        let baked = measure(ProbePart::LayerScan, || {
            self.layer_needs_baking(span.layer, output_context)
        });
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
        if let Some(layer) = self.layers.get_mut(&span.layer) {
            let key = FindingsKey::new(&self.runs, &layer.changes, baked);
            if layer.changes.found_for != Some(key) {
                layer.changes.found_for = Some(key);
                layer.changes.uses.clear();
                layer.changes.cull_area = None;
            }
        }
        let mut culled_items = 0;
        let mut dropped_a_primitive = false;
        let (items, mut uses) =
            self.layers
                .get_mut(&span.layer)
                .map_or_else(Default::default, |layer| {
                    (
                        layer.order.take_items(),
                        std::mem::take(&mut layer.changes.uses),
                    )
                });
        uses.begin_run();
        if let Some(transform) = extraction_transform(self, span.layer, space) {
            let mut sink = CullingSink::new(sink, cull, Some(&mut uses));
            let mut textures = SourceTextures::default();
            for ordered in &items[span.start..span.end] {
                if extract_item(
                    self,
                    span.layer,
                    ordered,
                    transform,
                    output_context,
                    &mut textures,
                    &mut sink,
                ) {
                    culled_items += 1;
                }
            }
            dropped_a_primitive = sink.dropped_a_primitive();
        }
        if let Some(layer) = self.layers.get_mut(&span.layer) {
            layer.order.return_items(items);
            layer.changes.uses = uses;
        }
        let letters_missing = self.ttf_glyph_cache.incomplete_items() != glyph_gaps_before;
        let incomplete = self.pending.waiting_on_loads || letters_missing;
        self.pending.waiting_on_loads |= waiting_before;
        if let Some(layer) = self.layers.get_mut(&span.layer) {
            let changes = &mut layer.changes;
            let listed = (changes.baked, changes.volatile);
            // An incomplete layer's stamp moves every frame, so its runs are
            // extracted together; the first one resets what they report.
            if span.ordinal == 0 {
                changes.volatile = false;
            }
            changes.baked = baked;
            changes.volatile |= incomplete;
            // Text that was off screen when an unloaded font took its letters is not
            // known to need them until it is extracted. Letters there is no page left
            // for are missing too, and asking again would not bring those.
            if letters_missing && changes.prepared_after_flushes != self.ttf_glyph_cache.flushes() {
                changes.glyphs_incomplete(&mut self.runs.changed_layers);
            }
            // An item partly kept counts as no culled item, but its dropped
            // tiles or glyphs need the layer extracted again when it moves
            // towards them, as much as a culled item does.
            if let (Cull::Layer(area), true) = (cull, culled_items > 0 || dropped_a_primitive) {
                changes.cull_area = Some(
                    changes
                        .cull_area
                        .map_or(area, |found| found.intersection(area)),
                );
            }
            // Its runs list differently next frame, and baking moves its
            // glyph stamp.
            if (changes.baked, changes.volatile) != listed {
                self.runs
                    .changed_layers
                    .mark_all(span.layer, &mut changes.marks);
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

    pub(crate) fn repeated_part(&self, texture_id: u64) -> Option<crate::UvRect> {
        self.tiles.repeated_part(texture_id)
    }

    pub(crate) fn extract_prewarm_into(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        append_prewarm_primitives(self, primitives);
    }

    /// Whether a layer's positions must include its transform: its clip is
    /// in layer space, or one of its items clips in its own space, or one of
    /// its texts snaps to physical pixels through `output`. Scissors and
    /// snapping are computed on the CPU from final positions. Decided for
    /// the whole layer, so all of its runs agree. Text that snaps only
    /// when minified (`TextSnap::WhenMinified`) bakes nothing at the
    /// logical size; a change of output changes every run's stamp
    /// (`output_epoch`), so the decision is made again then.
    fn layer_needs_baking(&self, layer: LayerId, output: RendererOutputContext) -> bool {
        let Some(state) = self.layers.get(&layer) else {
            return false;
        };
        matches!(state.clip, Some(LayerClip::Layer(_)))
            || state
                .order
                .items()
                .iter()
                .any(|ordered| match ordered.kind {
                    OrderedItemKind::Sprite(item) => self
                        .sprites
                        .at(ordered.slot, item)
                        .is_some_and(|sprite| matches!(sprite.clip, Some(ItemClip::Local(_)))),
                    OrderedItemKind::Mesh(item) => self
                        .meshes
                        .at(ordered.slot, item)
                        .is_some_and(|mesh| matches!(mesh.clip, Some(ItemClip::Local(_)))),
                    OrderedItemKind::Text(item) => {
                        self.texts.at(ordered.slot, item).is_some_and(|text| {
                            matches!(text.clip, Some(ItemClip::Local(_)))
                                || text.options.snap.snaps_in(output)
                        })
                    }
                })
    }
}

/// Check `layer`'s culling area against its view in `viewport`, and mark it
/// changed if the view has left it.
pub(super) fn refresh_cull_area(
    layer: &mut super::Layer,
    viewport: UVec2,
    changed: &mut ChangedLayers,
) {
    let changes = &mut layer.changes;
    let Some(area) = changes.cull_area else {
        return;
    };
    let covered = layer_view(viewport, layer.transform).is_some_and(|view| area.contains(view));
    if changes.baked || !covered {
        changes.cull_area = None;
        changes.content_changed(changed);
    }
}

/// Notes the textures and palette rows a run's kept primitives draw from,
/// into the layer's `uses`. Neighbors usually share a texture, so repeats
/// are skipped before hashing.
#[derive(Debug, Clone, Default)]
pub(super) struct UseRecorder {
    /// Keyed by ids the engine makes, so with the cheap hash of
    /// `item_store::IdHasher`: this is written for each texture a rebuilt
    /// run changes to.
    uses: HashSet<Dependency, BuildHasherDefault<IdHasher>>,
    last: Option<(u64, Option<Dependency>)>,
}

impl UseRecorder {
    pub(super) fn clear(&mut self) {
        self.uses.clear();
        self.last = None;
    }

    /// Start noting another run's primitives, which may start with the
    /// texture the last run ended with.
    fn begin_run(&mut self) {
        self.last = None;
    }

    pub(super) fn record(&mut self, texture: &RenderTexture) {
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
            RenderTexture::BitmapFontPage { .. } => return,
        };
        if self.last == Some((texture, row)) {
            return;
        }
        self.last = Some((texture, row));
        self.uses.insert(Dependency::Texture(texture));
        if let Some(row) = row {
            self.uses.insert(row);
        }
    }
}
