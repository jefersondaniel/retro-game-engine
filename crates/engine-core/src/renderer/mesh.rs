//! Mesh-facing renderer API and retained mesh state.
//!
//! Meshes are retained 2D triangle items for custom positions and UVs. They use
//! the same layer ordering and transform vocabulary as sprites, while keeping
//! geometry explicit through validated indexed triangles.
//!
//! A vertex's `w` is its homogeneous weight: the GPU interpolates UVs and colors
//! across a triangle weighted by `1 / w`, which draws a flat surface seen in
//! perspective with its texture undistorted (ADR 0058). Positions stay the
//! projected 2D positions, so `w` changes how a triangle is filled, never where
//! it is drawn.
//!
//! `Renderer::update_mesh_vertices` rewrites a mesh's vertices in place
//! (`Mesh::edit_vertices`). The edit goes into a second vertex buffer the mesh
//! keeps, which is validated and then swapped with the current one, so an
//! invalid edit leaves the mesh unchanged. Hosts drop the geometry they
//! extracted after each render, so by the next update the old buffer is
//! unshared again and steady-state edits allocate nothing; while something
//! still holds it (a game's clone of the geometry), a new buffer is made.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use glam::Vec2;

use crate::{Color, ColorTransform, Image, PaletteVariant, SpriteRegion, Transform2D};

use super::{BlendMode, ItemClip, LayerId};

pub const MAX_MESH_VERTICES: usize = 16_384;
pub const MAX_MESH_INDICES: usize = 65_532;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshVertex {
    pub position: Vec2,
    pub uv: Vec2,
    pub color: Color,
    /// Homogeneous weight, greater than 0; 1 for flat drawing. For a surface
    /// seen in perspective, the vertex's depth over the depth at which it is
    /// drawn at its size: UVs and colors are interpolated perspective-correct by
    /// it, as the GPU interpolates by clip-space `w`.
    pub w: f32,
}

impl MeshVertex {
    /// A vertex at `position` sampling `uv`, tinted `color`, drawn flat (`w` 1).
    pub fn new(position: Vec2, uv: Vec2, color: Color) -> Self {
        Self {
            position,
            uv,
            color,
            w: 1.0,
        }
    }

    /// The same vertex with homogeneous weight `w`, for perspective-correct
    /// interpolation; see [`MeshVertex::w`](MeshVertex#structfield.w).
    pub fn w(mut self, w: f32) -> Self {
        self.w = w;
        self
    }
}

#[derive(Debug, Clone)]
pub struct MeshGeometry {
    vertices: Arc<[MeshVertex]>,
    indices: Arc<[u32]>,
    /// A number for what `vertices` and `indices` hold (`Self::revision`).
    revision: u64,
    /// Whether every UV is within 0..=1, kept so extraction need not scan
    /// the vertices each frame.
    uvs_in_unit_range: bool,
    /// The smallest and largest vertex position, for culling.
    bounds: (Vec2, Vec2),
}

/// Two geometries are equal when they hold the same triangles, whenever
/// each was made.
impl PartialEq for MeshGeometry {
    fn eq(&self, other: &Self) -> bool {
        self.vertices == other.vertices && self.indices == other.indices
    }
}

/// The next `MeshGeometry::revision`: one sequence for every geometry of the
/// process, so no two with different contents share a number.
fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl MeshGeometry {
    pub fn indexed_triangles(vertices: Vec<MeshVertex>, indices: Vec<u32>) -> crate::Result<Self> {
        if vertices.is_empty() {
            anyhow::bail!("mesh must contain at least one vertex");
        }
        if vertices.len() > MAX_MESH_VERTICES {
            anyhow::bail!(
                "mesh has {} vertices, maximum is {MAX_MESH_VERTICES}",
                vertices.len()
            );
        }
        if indices.is_empty() || indices.len() % 3 != 0 {
            anyhow::bail!("mesh indices must contain one or more triangles");
        }
        if indices.len() > MAX_MESH_INDICES {
            anyhow::bail!(
                "mesh has {} indices, maximum is {MAX_MESH_INDICES}",
                indices.len()
            );
        }
        check_vertices(&vertices)?;
        for &index in &indices {
            let index_usize = index as usize;
            if index_usize >= vertices.len() {
                anyhow::bail!("mesh index {index} references {} vertices", vertices.len());
            }
            if index > u16::MAX as u32 {
                anyhow::bail!("mesh index {index} exceeds portable u16 backend index limit");
            }
        }
        Ok(Self {
            revision: next_revision(),
            uvs_in_unit_range: uvs_in_unit_range(&vertices),
            bounds: position_bounds(&vertices),
            vertices: Arc::from(vertices.into_boxed_slice()),
            indices: Arc::from(indices.into_boxed_slice()),
        })
    }

    pub fn vertices(&self) -> &[MeshVertex] {
        &self.vertices
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// A number that stands for the vertices and indices held: two
    /// geometries with the same revision hold the same ones. A new geometry
    /// gets a new number, an edit of a mesh's vertices that changes them
    /// gets another, and a clone keeps its number.
    ///
    /// For a host that keeps something derived from a mesh from frame to
    /// frame, as textures have revisions for the same use (ADR 0045): it can
    /// tell that a mesh is the one it saw without reading its vertices.
    /// Where the vertices are stored says nothing: a mesh edited in place
    /// swaps between two buffers.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether both share the same vertex and index storage, which cloning
    /// keeps; cheap, unlike comparing every vertex.
    pub(crate) fn same_as(&self, other: &MeshGeometry) -> bool {
        Arc::ptr_eq(&self.vertices, &other.vertices) && Arc::ptr_eq(&self.indices, &other.indices)
    }

    /// Whether every vertex's UV is within 0..=1.
    pub(crate) fn uvs_in_unit_range(&self) -> bool {
        self.uvs_in_unit_range
    }

    /// The smallest and largest local vertex position. Vertices no triangle
    /// uses count too, so the box may be larger than what draws.
    pub(crate) fn bounds(&self) -> (Vec2, Vec2) {
        self.bounds
    }
}

fn position_bounds(vertices: &[MeshVertex]) -> (Vec2, Vec2) {
    vertices.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(min, max), vertex| (min.min(vertex.position), max.max(vertex.position)),
    )
}

fn check_vertices(vertices: &[MeshVertex]) -> crate::Result<()> {
    for vertex in vertices {
        if !vertex.position.is_finite() || !vertex.uv.is_finite() {
            anyhow::bail!("mesh vertex positions and UVs must be finite");
        }
        // The GPU may clip away any part of a triangle with a clip-space w of
        // 0 or less, so such a weight has no portable meaning.
        if !(vertex.w.is_finite() && vertex.w > 0.0) {
            anyhow::bail!("mesh vertex w must be finite and greater than 0");
        }
    }
    Ok(())
}

fn uvs_in_unit_range(vertices: &[MeshVertex]) -> bool {
    vertices.iter().all(|vertex| uv_in_unit_range(vertex.uv))
}

/// What sampling does past a texture's edge along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureWrap {
    ClampToEdge,
    Repeat,
}

/// How a mesh samples past its texture's edges, along each axis: across
/// (`u`) and down (`v`), as GL's `S` and `T` wrap modes and Bevy's
/// `address_mode_u` and `address_mode_v` do. A `TextureWrap` converts into
/// one that wraps both ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshWrap {
    /// Along `u`, across the texture: a floor strip repeats this way.
    pub horizontal: TextureWrap,
    /// Along `v`, down the texture.
    pub vertical: TextureWrap,
}

impl MeshWrap {
    /// Clamped both ways, the default.
    pub const CLAMP_TO_EDGE: Self = Self::both(TextureWrap::ClampToEdge);
    /// Repeating both ways.
    pub const REPEAT: Self = Self::both(TextureWrap::Repeat);

    /// A wrap across (`horizontal`) and one down (`vertical`).
    pub const fn new(horizontal: TextureWrap, vertical: TextureWrap) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }

    /// The same along both axes.
    pub const fn both(wrap: TextureWrap) -> Self {
        Self::new(wrap, wrap)
    }

    /// Whether either axis repeats.
    pub fn repeats(self) -> bool {
        self.horizontal == TextureWrap::Repeat || self.vertical == TextureWrap::Repeat
    }
}

impl From<TextureWrap> for MeshWrap {
    fn from(wrap: TextureWrap) -> Self {
        Self::both(wrap)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeshSource {
    Image(Image),
    SpriteRegion(SpriteRegion),
    PaletteVariant(PaletteVariant),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeshInit {
    pub layer: LayerId,
    pub source: MeshSource,
    pub geometry: MeshGeometry,
    pub wrap: MeshWrap,
    pub z: i32,
    pub position: Vec2,
    pub scale: Vec2,
    pub rotation: f32,
    pub origin: Vec2,
    pub local_transform: Transform2D,
    pub color_mod: Color,
    pub color_transform: ColorTransform,
    pub blend: BlendMode,
    pub clip: Option<ItemClip>,
    /// Whether the item draws. A hidden item keeps its place in the draw
    /// order and costs nothing to draw; showing it draws it there again.
    pub visible: bool,
}

impl MeshInit {
    pub fn new(layer: LayerId, source: MeshSource, geometry: MeshGeometry) -> Self {
        Self {
            layer,
            source,
            geometry,
            wrap: MeshWrap::CLAMP_TO_EDGE,
            z: 0,
            position: Vec2::ZERO,
            scale: Vec2::ONE,
            rotation: 0.0,
            origin: Vec2::ZERO,
            local_transform: Transform2D::identity(),
            color_mod: Color::WHITE,
            color_transform: ColorTransform::identity(),
            blend: BlendMode::Alpha,
            clip: None,
            visible: true,
        }
    }

    /// How the mesh samples past its texture's edges: a `TextureWrap` for
    /// both axes, or a `MeshWrap` for each.
    pub fn wrap(mut self, wrap: impl Into<MeshWrap>) -> Self {
        self.wrap = wrap.into();
        self
    }

    pub fn z(mut self, z: i32) -> Self {
        self.z = z;
        self
    }

    pub fn position(mut self, position: Vec2) -> Self {
        self.position = position;
        self
    }

    pub fn scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    pub fn scale_uniform(mut self, scale: f32) -> Self {
        self.scale = Vec2::splat(scale);
        self
    }

    pub fn rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }

    pub fn origin(mut self, origin: Vec2) -> Self {
        self.origin = origin;
        self
    }

    /// An extra transform applied to the item's local coordinates after the
    /// origin offset and before scale, flips, rotation, and position: for
    /// example `Transform2D::skew` for a leaning shadow, or a first scale and
    /// flip stage under the item's own. Identity by default.
    pub fn local_transform(mut self, transform: Transform2D) -> Self {
        self.local_transform = transform;
        self
    }

    pub fn color_mod(mut self, color: Color) -> Self {
        self.color_mod = color;
        self
    }

    pub fn color_transform(mut self, color_transform: ColorTransform) -> Self {
        self.color_transform = color_transform;
        self
    }

    pub fn clear_color_transform(mut self) -> Self {
        self.color_transform = ColorTransform::identity();
        self
    }

    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = blend;
        self
    }

    pub fn clip(mut self, clip: ItemClip) -> Self {
        self.clip = Some(clip);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn clear_clip(mut self) -> Self {
        self.clip = None;
        self
    }
}

#[derive(Debug, Default, Clone)]
pub struct MeshMutation {
    pub(super) source: Option<MeshSource>,
    pub(super) geometry: Option<MeshGeometry>,
    pub(super) wrap: Option<MeshWrap>,
    pub(super) z: Option<i32>,
    pub(super) position: Option<Vec2>,
    pub(super) scale: Option<Vec2>,
    pub(super) rotation: Option<f32>,
    pub(super) origin: Option<Vec2>,
    pub(super) local_transform: Option<Transform2D>,
    pub(super) color_mod: Option<Color>,
    pub(super) color_transform: Option<ColorTransform>,
    pub(super) blend: Option<BlendMode>,
    pub(super) clip: Option<Option<ItemClip>>,
    pub(super) visible: Option<bool>,
}

impl MeshMutation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn source(mut self, source: MeshSource) -> Self {
        self.source = Some(source);
        self
    }

    pub fn geometry(mut self, geometry: MeshGeometry) -> Self {
        self.geometry = Some(geometry);
        self
    }

    pub fn wrap(mut self, wrap: impl Into<MeshWrap>) -> Self {
        self.wrap = Some(wrap.into());
        self
    }

    pub fn z(mut self, z: i32) -> Self {
        self.z = Some(z);
        self
    }

    pub fn position(mut self, position: Vec2) -> Self {
        self.position = Some(position);
        self
    }

    pub fn scale(mut self, scale: Vec2) -> Self {
        self.scale = Some(scale);
        self
    }

    pub fn scale_uniform(mut self, scale: f32) -> Self {
        self.scale = Some(Vec2::splat(scale));
        self
    }

    pub fn rotation(mut self, radians: f32) -> Self {
        self.rotation = Some(radians);
        self
    }

    pub fn origin(mut self, origin: Vec2) -> Self {
        self.origin = Some(origin);
        self
    }

    /// An extra transform applied to the item's local coordinates after the
    /// origin offset and before scale, flips, rotation, and position: for
    /// example `Transform2D::skew` for a leaning shadow, or a first scale and
    /// flip stage under the item's own. Identity by default.
    pub fn local_transform(mut self, transform: Transform2D) -> Self {
        self.local_transform = Some(transform);
        self
    }

    pub fn color_mod(mut self, color: Color) -> Self {
        self.color_mod = Some(color);
        self
    }

    pub fn color_transform(mut self, color_transform: ColorTransform) -> Self {
        self.color_transform = Some(color_transform);
        self
    }

    pub fn clear_color_transform(mut self) -> Self {
        self.color_transform = Some(ColorTransform::identity());
        self
    }

    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = Some(blend);
        self
    }

    pub fn clip(mut self, clip: ItemClip) -> Self {
        self.clip = Some(Some(clip));
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = Some(visible);
        self
    }

    pub fn clear_clip(mut self) -> Self {
        self.clip = Some(None);
        self
    }
}

#[derive(Debug, Clone)]
pub(super) struct Mesh {
    pub(super) source: MeshSource,
    pub(super) geometry: MeshGeometry,
    pub(super) wrap: MeshWrap,
    pub(super) layer: LayerId,
    pub(super) z: i32,
    pub(super) position: Vec2,
    pub(super) scale: Vec2,
    pub(super) rotation: f32,
    pub(super) origin: Vec2,
    pub(super) local_transform: Transform2D,
    pub(super) color_mod: Color,
    pub(super) color_transform: ColorTransform,
    pub(super) blend: BlendMode,
    pub(super) clip: Option<ItemClip>,
    pub(super) visible: bool,
    /// Set once the "source too large" warning was logged, so a skipped mesh
    /// warns once instead of every frame. A new source clears it.
    pub(super) warned_oversized: bool,
    /// The vertex buffer `edit_vertices` writes into next: the previous
    /// vertices after an edit, or `None` before the first.
    pub(super) spare_vertices: Option<Arc<[MeshVertex]>>,
}

impl Mesh {
    pub(super) fn from_init(init: MeshInit) -> Self {
        Self {
            source: init.source,
            geometry: init.geometry,
            wrap: init.wrap,
            layer: init.layer,
            z: init.z,
            position: init.position,
            scale: init.scale,
            rotation: init.rotation,
            origin: init.origin,
            local_transform: init.local_transform,
            color_mod: init.color_mod,
            color_transform: init.color_transform,
            blend: init.blend,
            clip: init.clip,
            visible: init.visible,
            warned_oversized: false,
            spare_vertices: None,
        }
    }

    /// Let `edit` rewrite a copy of the vertices, and keep it if it is valid
    /// for this mesh's source. Returns whether the vertices changed.
    pub(super) fn edit_vertices(
        &mut self,
        edit: impl FnOnce(&mut [MeshVertex]),
    ) -> crate::Result<bool> {
        let current = &self.geometry.vertices;
        let mut spare = match self.spare_vertices.take() {
            // Unshared (`strong_count` 1 and no weak references exist).
            Some(spare) if spare.len() == current.len() && Arc::strong_count(&spare) == 1 => spare,
            _ => Arc::from(&current[..]),
        };
        let vertices = Arc::get_mut(&mut spare).expect("the spare vertex buffer is unshared");
        vertices.copy_from_slice(current);
        edit(vertices);
        if vertices[..] == current[..] {
            self.spare_vertices = Some(spare);
            return Ok(false);
        }
        let in_unit_range = uvs_in_unit_range(vertices);
        let checked = check_vertices(vertices).and_then(|()| {
            if matches!(self.source, MeshSource::SpriteRegion(_)) && !in_unit_range {
                anyhow::bail!("sprite-region mesh UVs must be within 0.0..=1.0");
            }
            Ok(())
        });
        if let Err(error) = checked {
            self.spare_vertices = Some(spare);
            return Err(error);
        }
        self.geometry.uvs_in_unit_range = in_unit_range;
        self.geometry.bounds = position_bounds(vertices);
        self.geometry.revision = next_revision();
        self.spare_vertices = Some(std::mem::replace(&mut self.geometry.vertices, spare));
        Ok(true)
    }
}

pub(super) fn mesh_local_transform(mesh: &Mesh) -> Transform2D {
    Transform2D::translation(mesh.position)
        * Transform2D::rotation(mesh.rotation)
        * Transform2D::scale(mesh.scale)
        * mesh.local_transform
        * Transform2D::translation(-mesh.origin)
}

pub(super) fn mesh_transform(mesh: &Mesh, layer_transform: Transform2D) -> Transform2D {
    layer_transform * mesh_local_transform(mesh)
}

pub(super) fn uv_in_unit_range(uv: Vec2) -> bool {
    (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y)
}
