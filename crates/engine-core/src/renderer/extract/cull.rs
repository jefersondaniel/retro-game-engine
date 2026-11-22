//! Culling: dropping primitives that cannot show on screen (ADR 0046).
//!
//! Extraction emits an item's primitives through `CullingSink`, which drops
//! those whose bounds miss the area that can show. Testing what was emitted keeps
//! the bounds exact for every kind, with no estimate of text ink or mesh
//! extents to get wrong: a sprite's four corners, each tile of a tiled
//! sprite, each glyph of a text, and a mesh's vertex bounds under its
//! transform. Rotated and skewed items are tested by the axis-aligned box of
//! their corners, which contains them, so nothing visible is ever dropped. A
//! bound with a NaN coordinate fails every comparison and is kept.
//!
//! What can show depends on where positions are:
//! - in screen space (`Cull::Screen`, the baked path), it is the item's clip
//!   when it has one, already limited to the viewport, else the viewport.
//!   Baked runs are extracted again whenever their layer moves, so this is
//!   exact.
//! - in layer space (`Cull::Layer`, runs whose layer transform hosts apply
//!   on the GPU), it is the viewport mapped into the layer, grown by half a
//!   viewport on every side (`layer_cull_area`). Hosts reuse such a run while
//!   its layer moves, so the margin lets a camera scroll that far before
//!   `layer_runs.rs` extracts the layer again for its new view.
//!
//! An item counts as culled when it emitted primitives and none were kept,
//! or when its clips leave nothing of the screen. Prewarm primitives are
//! appended outside extraction and are never culled.

use glam::{vec2, Vec2};

use crate::Transform2D;

use super::super::layer_runs::UseRecorder;
use super::super::{
    Layer, OrderedItemKind, PrimitiveSink, QuadDraw, RenderClipRect, RenderPrimitive,
    RenderPrimitiveState, Renderer,
};
use super::state;

/// An axis-aligned area in extraction space; edges are half-open like clips.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::renderer) struct CullArea {
    min: Vec2,
    max: Vec2,
}

impl CullArea {
    fn of_points(points: impl IntoIterator<Item = Vec2>) -> Self {
        let mut area = Self {
            min: Vec2::splat(f32::INFINITY),
            max: Vec2::splat(f32::NEG_INFINITY),
        };
        for point in points {
            // `min`/`max` skip NaN, so a NaN corner is caught below instead.
            if point.is_nan() {
                return Self {
                    min: Vec2::splat(f32::NAN),
                    max: Vec2::splat(f32::NAN),
                };
            }
            area.min = area.min.min(point);
            area.max = area.max.max(point);
        }
        area
    }

    fn of_clip(clip: RenderClipRect) -> Self {
        Self {
            min: vec2(clip.x as f32, clip.y as f32),
            max: vec2(clip.right() as f32, clip.bottom() as f32),
        }
    }

    fn corners(self) -> [Vec2; 4] {
        [
            self.min,
            vec2(self.max.x, self.min.y),
            vec2(self.min.x, self.max.y),
            self.max,
        ]
    }

    /// Whether `self` lies wholly outside `area`. Comparisons with NaN are
    /// false, so NaN bounds never miss.
    fn misses(self, area: CullArea) -> bool {
        self.max.x <= area.min.x
            || self.min.x >= area.max.x
            || self.max.y <= area.min.y
            || self.min.y >= area.max.y
    }

    /// Whether `self` contains all of `other`.
    pub(in crate::renderer) fn contains(self, other: CullArea) -> bool {
        self.min.x <= other.min.x
            && self.min.y <= other.min.y
            && self.max.x >= other.max.x
            && self.max.y >= other.max.y
    }

    /// The part of `self` that `other` covers too: an area contains a view
    /// only if both do. Areas that do not meet give one that contains
    /// nothing.
    pub(in crate::renderer) fn intersection(self, other: CullArea) -> CullArea {
        CullArea {
            min: self.min.max(other.min),
            max: self.max.min(other.max),
        }
    }
}

/// What extraction culls against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::renderer) enum Cull {
    /// Screen-space positions: each primitive's clip, else the viewport.
    Screen(CullArea),
    /// Layer-space positions, against an area in layer space.
    Layer(CullArea),
    /// Keep everything (a layer transform with no inverse).
    Off,
}

impl Cull {
    pub(in crate::renderer) fn screen(viewport: glam::UVec2) -> Self {
        Self::Screen(viewport_area(viewport))
    }
}

fn viewport_area(viewport: glam::UVec2) -> CullArea {
    CullArea {
        min: Vec2::ZERO,
        max: viewport.as_vec2(),
    }
}

/// The viewport seen in a layer's space: the box around the viewport's
/// corners mapped through the inverse layer transform, or `None` when the
/// transform has no inverse.
pub(in crate::renderer) fn layer_view(
    viewport: glam::UVec2,
    layer_transform: Transform2D,
) -> Option<CullArea> {
    let inverse = layer_transform.inverse()?;
    let corners = viewport_area(viewport).corners();
    let view = CullArea::of_points(corners.map(|corner| inverse.transform_point(corner)));
    (view.min.is_finite() && view.max.is_finite()).then_some(view)
}

/// The area a layer-space run keeps items in: its view grown by half a view
/// on every side.
pub(in crate::renderer) fn layer_cull_area(view: CullArea) -> CullArea {
    let margin = (view.max - view.min) * 0.5;
    CullArea {
        min: view.min - margin,
        max: view.max + margin,
    }
}

/// What an item's primitives pass through on their way out of extraction:
/// those `cull` says cannot show are dropped, what the kept ones draw from
/// is noted for the layer (`layer_runs::record_use`), and both are counted,
/// so extraction can tell whether the item was culled. Each primitive is
/// tested on its own, so what is kept stays in its order.
pub(in crate::renderer) struct CullingSink<'a> {
    inner: &'a mut dyn PrimitiveSink,
    cull: Cull,
    uses: Option<&'a mut UseRecorder>,
    /// Primitives the current item emitted, and kept.
    emitted: u32,
    kept: u32,
    /// Any primitive was dropped, of any item: even when each item keeps
    /// some (a tiled sprite or a text partly in the area), what is kept
    /// holds only while the view stays where it was.
    dropped_a_primitive: bool,
}

impl<'a> CullingSink<'a> {
    pub(in crate::renderer) fn new(
        inner: &'a mut dyn PrimitiveSink,
        cull: Cull,
        uses: Option<&'a mut UseRecorder>,
    ) -> Self {
        Self {
            inner,
            cull,
            uses,
            emitted: 0,
            kept: 0,
            dropped_a_primitive: false,
        }
    }

    pub(in crate::renderer) fn begin_item(&mut self) {
        self.emitted = 0;
        self.kept = 0;
    }

    /// Whether the current item emitted anything.
    pub(in crate::renderer) fn item_emitted(&self) -> bool {
        self.emitted > 0
    }

    /// Whether the current item emitted primitives and none were kept.
    pub(in crate::renderer) fn item_culled(&self) -> bool {
        self.emitted > 0 && self.kept == 0
    }

    /// Whether any primitive was dropped since the sink was made.
    pub(in crate::renderer) fn dropped_a_primitive(&self) -> bool {
        self.dropped_a_primitive
    }

    fn keeps(&mut self, bounds: CullArea, state: RenderPrimitiveState) -> bool {
        self.emitted += 1;
        // With culling off everything is kept, even bounds at infinity.
        let kept = self.cull == Cull::Off || !bounds.misses(cull_area(self.cull, state));
        self.kept += kept as u32;
        self.dropped_a_primitive |= !kept;
        kept
    }
}

impl PrimitiveSink for CullingSink<'_> {
    fn quad(&mut self, quad: &QuadDraw<'_>) {
        if !self.keeps(CullArea::of_points(quad.positions), quad.state) {
            return;
        }
        if let Some(uses) = self.uses.as_deref_mut() {
            uses.record(quad.texture);
        }
        self.inner.quad(quad);
    }

    fn primitive(&mut self, primitive: RenderPrimitive) {
        let (bounds, state, texture) = match &primitive {
            RenderPrimitive::Quad(quad) => (
                CullArea::of_points(quad.positions),
                quad.state,
                &quad.texture,
            ),
            RenderPrimitive::Mesh(mesh) => {
                let (min, max) = mesh.geometry.bounds();
                let local = CullArea { min, max };
                let corners = local.corners().map(|p| mesh.transform.transform_point(p));
                (CullArea::of_points(corners), mesh.state, &mesh.texture)
            }
        };
        if !self.keeps(bounds, state) {
            return;
        }
        if let Some(uses) = self.uses.as_deref_mut() {
            uses.record(texture);
        }
        self.inner.primitive(primitive);
    }
}

fn cull_area(cull: Cull, state: RenderPrimitiveState) -> CullArea {
    match cull {
        Cull::Screen(viewport) => state.clip.map_or(viewport, CullArea::of_clip),
        Cull::Layer(area) => area,
        Cull::Off => CullArea {
            min: Vec2::splat(f32::NEG_INFINITY),
            max: Vec2::splat(f32::INFINITY),
        },
    }
}

/// Whether an item's own or its layer's clip leaves nothing of the screen,
/// which makes extraction skip it before emitting anything.
pub(in crate::renderer) fn clipped_away(
    renderer: &Renderer,
    kind: OrderedItemKind,
    layer: &Layer,
) -> bool {
    match kind {
        OrderedItemKind::Sprite(item) => renderer
            .sprites
            .get(&item)
            .is_some_and(|sprite| state::sprite_state(renderer, sprite, layer).is_none()),
        OrderedItemKind::Mesh(item) => renderer
            .meshes
            .get(&item)
            .is_some_and(|mesh| state::mesh_state(renderer, mesh, layer).is_none()),
        OrderedItemKind::Text(item) => renderer
            .texts
            .get(&item)
            .is_some_and(|text| state::text_state(renderer, text, layer).is_none()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, w: f32, h: f32) -> CullArea {
        CullArea {
            min: vec2(x, y),
            max: vec2(x + w, y + h),
        }
    }

    #[test]
    fn touching_an_edge_misses_and_overlapping_by_any_amount_does_not() {
        let view = area(0.0, 0.0, 100.0, 50.0);
        assert!(area(-10.0, 0.0, 10.0, 10.0).misses(view));
        assert!(area(100.0, 0.0, 10.0, 10.0).misses(view));
        assert!(area(0.0, 50.0, 10.0, 10.0).misses(view));
        assert!(!area(-10.0, 0.0, 10.5, 10.0).misses(view));
        assert!(!area(99.5, 49.5, 10.0, 10.0).misses(view));
        assert!(!area(-50.0, -50.0, 500.0, 500.0).misses(view));
    }

    #[test]
    fn nan_bounds_are_kept() {
        let nan = CullArea::of_points([vec2(f32::NAN, 0.0), vec2(1.0, 1.0)]);
        assert!(!nan.misses(area(0.0, 0.0, 10.0, 10.0)));
    }

    #[test]
    fn a_layer_view_inverts_the_layer_transform() {
        let camera = Transform2D::translation(vec2(-300.0, -20.0));
        let view = layer_view(glam::uvec2(640, 360), camera).unwrap();
        assert_eq!(view, area(300.0, 20.0, 640.0, 360.0));
        let zoomed = Transform2D::scale_uniform(2.0);
        let view = layer_view(glam::uvec2(640, 360), zoomed).unwrap();
        assert_eq!(view, area(0.0, 0.0, 320.0, 180.0));
        assert_eq!(layer_cull_area(view), area(-160.0, -90.0, 640.0, 360.0));
        assert!(layer_view(glam::uvec2(640, 360), Transform2D::scale_uniform(0.0)).is_none());
    }

    #[test]
    fn an_intersection_contains_only_views_both_areas_contain() {
        let left = area(0.0, 0.0, 100.0, 100.0);
        let right = area(50.0, 20.0, 100.0, 100.0);
        let both = left.intersection(right);
        assert_eq!(both, area(50.0, 20.0, 50.0, 80.0));
        assert!(both.contains(area(60.0, 30.0, 10.0, 10.0)));
        // Each area alone contains these; the intersection does not.
        assert!(left.contains(area(10.0, 30.0, 10.0, 10.0)));
        assert!(!both.contains(area(10.0, 30.0, 10.0, 10.0)));
        assert!(right.contains(area(110.0, 30.0, 10.0, 10.0)));
        assert!(!both.contains(area(110.0, 30.0, 10.0, 10.0)));
    }

    #[test]
    fn an_area_within_another_is_their_intersection() {
        let outer = area(-50.0, -50.0, 200.0, 200.0);
        let inner = area(10.0, 10.0, 20.0, 20.0);
        assert_eq!(outer.intersection(inner), inner);
        assert_eq!(inner.intersection(outer), inner);
    }

    #[test]
    fn areas_that_do_not_meet_intersect_in_one_that_contains_nothing() {
        let left = area(0.0, 0.0, 100.0, 100.0);
        let right = area(200.0, 0.0, 100.0, 100.0);
        let neither = left.intersection(right);
        for view in [
            left,
            right,
            area(50.0, 10.0, 0.0, 0.0),
            area(150.0, 10.0, 0.0, 0.0),
            area(250.0, 10.0, 1.0, 1.0),
        ] {
            assert!(!neither.contains(view), "{view:?}");
        }
    }
}
