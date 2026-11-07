//! Shared vertex layout descriptors for OpenGL-family hosts.
//!
//! Host renderers use these descriptors when binding vertex attributes. The
//! descriptors are the canonical source for shader attribute names, component
//! counts, byte offsets, and stride; WebGL/native/libretro code should
//! not duplicate offset math once they migrate to the shared contract.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexSemantic {
    Position,
    TexCoord,
    Color,
    ColorAdd,
    ColorFx,
    /// Palette row coordinate of indexed draws.
    Palette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexComponentType {
    F32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VertexAttribute {
    pub semantic: VertexSemantic,
    pub name: &'static str,
    pub component_type: VertexComponentType,
    pub components: u8,
    pub normalized: bool,
    pub offset_bytes: usize,
}

impl VertexAttribute {
    pub const fn byte_offset(self) -> usize {
        self.offset_bytes
    }

    pub const fn byte_offset_for_base_vertex(
        self,
        base_vertex: usize,
        stride_bytes: usize,
    ) -> usize {
        base_vertex * stride_bytes + self.offset_bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VertexLayout {
    stride_bytes: usize,
    attributes: &'static [VertexAttribute],
}

impl VertexLayout {
    pub const fn new(stride_bytes: usize, attributes: &'static [VertexAttribute]) -> Self {
        Self {
            stride_bytes,
            attributes,
        }
    }

    pub const fn stride_bytes(self) -> usize {
        self.stride_bytes
    }

    pub const fn attributes(self) -> &'static [VertexAttribute] {
        self.attributes
    }

    pub fn attribute(self, semantic: VertexSemantic) -> Option<&'static VertexAttribute> {
        self.attributes
            .iter()
            .find(|attribute| attribute.semantic == semantic)
    }

    pub fn validate_standard(self) -> anyhow::Result<()> {
        if self.stride_bytes != crate::FLOATS_PER_VERTEX * std::mem::size_of::<f32>() {
            return Err(crate::GlPlanError::InvalidLayout("unexpected vertex stride").into());
        }
        let expected = [
            // x, y and the homogeneous weight w (ADR 0058).
            (VertexSemantic::Position, "a_position", 3, 0),
            (VertexSemantic::TexCoord, "a_tex_coord", 2, 12),
            (VertexSemantic::Color, "a_color", 4, 20),
            (VertexSemantic::ColorAdd, "a_color_add", 3, 36),
            (VertexSemantic::ColorFx, "a_color_fx", 4, 48),
            (VertexSemantic::Palette, "a_palette", 1, 64),
        ];
        if self.attributes.len() != expected.len() {
            return Err(crate::GlPlanError::InvalidLayout("unexpected attribute count").into());
        }
        for (attribute, (semantic, name, components, offset_bytes)) in
            self.attributes.iter().zip(expected)
        {
            if attribute.semantic != semantic
                || attribute.name != name
                || attribute.component_type != VertexComponentType::F32
                || attribute.components != components
                || attribute.normalized
                || attribute.offset_bytes != offset_bytes
            {
                return Err(
                    crate::GlPlanError::InvalidLayout("unexpected attribute descriptor").into(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
