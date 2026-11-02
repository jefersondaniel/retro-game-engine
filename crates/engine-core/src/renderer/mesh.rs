//! Mesh-facing renderer API and retained mesh state.
//!
//! Meshes are retained 2D triangle items for custom positions and UVs. They use
//! the same layer ordering and transform vocabulary as sprites, while keeping
//! geometry explicit through validated indexed triangles.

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
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeshGeometry {
    vertices: Arc<[MeshVertex]>,
    indices: Arc<[u32]>,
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
        for vertex in &vertices {
            if !vertex.position.is_finite() || !vertex.uv.is_finite() {
                anyhow::bail!("mesh vertex positions and UVs must be finite");
            }
        }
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

    /// Whether both share the same vertex and index storage, which cloning
    /// keeps; cheap, unlike comparing every vertex.
    pub(crate) fn same_as(&self, other: &MeshGeometry) -> bool {
        Arc::ptr_eq(&self.vertices, &other.vertices) && Arc::ptr_eq(&self.indices, &other.indices)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureWrap {
    ClampToEdge,
    Repeat,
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
    pub wrap: TextureWrap,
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
}

impl MeshInit {
    pub fn new(layer: LayerId, source: MeshSource, geometry: MeshGeometry) -> Self {
        Self {
            layer,
            source,
            geometry,
            wrap: TextureWrap::ClampToEdge,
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
        }
    }

    pub fn wrap(mut self, wrap: TextureWrap) -> Self {
        self.wrap = wrap;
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

    pub fn clear_clip(mut self) -> Self {
        self.clip = None;
        self
    }
}

#[derive(Debug, Default, Clone)]
pub struct MeshMutation {
    pub(super) source: Option<MeshSource>,
    pub(super) geometry: Option<MeshGeometry>,
    pub(super) wrap: Option<TextureWrap>,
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

    pub fn wrap(mut self, wrap: TextureWrap) -> Self {
        self.wrap = Some(wrap);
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

    pub fn clear_clip(mut self) -> Self {
        self.clip = Some(None);
        self
    }
}

#[derive(Debug, Clone)]
pub(super) struct Mesh {
    pub(super) source: MeshSource,
    pub(super) geometry: MeshGeometry,
    pub(super) wrap: TextureWrap,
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
    pub(super) insertion_order: u64,
    /// Set once the "source too large" warning was logged, so a skipped mesh
    /// warns once instead of every frame. A new source clears it.
    pub(super) warned_oversized: bool,
}

impl Mesh {
    pub(super) fn from_init(init: MeshInit, insertion_order: u64) -> Self {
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
            insertion_order,
            warned_oversized: false,
        }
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
