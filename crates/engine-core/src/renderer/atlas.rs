//! Atlas handles, region rectangles, and region readiness helpers.
//!
//! This module contains renderer-created atlas resource handles and the small
//! validation hooks that let regions start pending while their source image is
//! still loading. It does not parse atlas file formats or own named sheet data;
//! examples and helper crates translate format-specific metadata into
//! `AtlasRegionRect` values before calling `Renderer`.

use std::fmt;

use thunderdome::Index;

use crate::resources::{with_resources, with_resources_mut, AtlasRegionReadiness, StoreHandle};
use crate::{HandleKind, Image, Result, StaleHandle};

use super::{install, MeshSource, Renderer, SpriteSource};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Atlas {
    index: Index,
}

impl Atlas {
    pub fn image(&self) -> Option<Image> {
        with_resources(|stores| stores.atlas(*self).map(|atlas| atlas.image))
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }
}

impl fmt::Debug for Atlas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Atlas")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Atlas {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasRegionRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl AtlasRegionRect {
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AtlasRegion {
    index: Index,
}

impl AtlasRegion {
    pub(super) fn new(atlas: Atlas, rect: AtlasRegionRect) -> Self {
        let readiness = install::atlas_region_initial_readiness(atlas, rect);
        with_resources_mut(|stores| stores.insert_atlas_region(atlas, rect, readiness))
    }

    pub fn is_ready(&self) -> bool {
        with_resources(|stores| {
            matches!(
                stores.atlas_region(*self).map(|region| &region.readiness),
                Some(AtlasRegionReadiness::Ready)
            )
        })
    }

    pub fn is_failed(&self) -> bool {
        with_resources(|stores| {
            matches!(
                stores.atlas_region(*self).map(|region| &region.readiness),
                Some(AtlasRegionReadiness::Failed(_))
            )
        })
    }

    pub fn error(&self) -> Option<String> {
        with_resources(|stores| match stores.atlas_region(*self) {
            Some(region) => match &region.readiness {
                AtlasRegionReadiness::Failed(error) => Some(error.clone()),
                AtlasRegionReadiness::Pending | AtlasRegionReadiness::Ready => None,
            },
            None => None,
        })
    }

    pub fn rect(&self) -> AtlasRegionRect {
        with_resources(|stores| {
            stores
                .atlas_region(*self)
                .map(|region| region.rect)
                .unwrap_or(AtlasRegionRect {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                })
        })
    }

    pub(super) fn source_image(&self) -> Option<Image> {
        with_resources(|stores| {
            stores
                .atlas_region(*self)
                .and_then(|region| region.source_image)
        })
    }

    pub(super) fn validate_if_possible(&self) {
        install::validate_atlas_region_if_possible(*self);
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }
}

impl Renderer {
    pub fn create_atlas(&mut self, image: Image) -> Result<Atlas> {
        if !image.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Image,
                id: image.debug_id(),
            }
            .into());
        }
        Ok(with_resources_mut(|stores| stores.insert_atlas(image)))
    }

    pub fn atlas_region(&mut self, atlas: &Atlas, rect: AtlasRegionRect) -> Result<AtlasRegion> {
        if with_resources(|stores| stores.atlas(*atlas).is_none()) {
            return Err(StaleHandle {
                kind: HandleKind::Atlas,
                id: atlas.debug_id(),
            }
            .into());
        }
        if rect.width == 0 || rect.height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        if let Some(image) = atlas.image() {
            if image.is_ready_for_render() {
                install::validate_atlas_rect(rect, image.resource_dimensions())?;
            }
        }

        let region = AtlasRegion::new(*atlas, rect);
        Ok(region)
    }

    /// Create multiple atlas regions during loading/setup.
    ///
    /// This is a convenience wrapper for sprite-sheet metadata that already has
    /// a list of rectangles. It keeps the same pending-image semantics as
    /// [`Renderer::atlas_region`]: regions backed by a loading image become
    /// drawable after the host-owned prepare path installs and validates the
    /// image.
    pub fn atlas_regions(
        &mut self,
        atlas: &Atlas,
        rects: impl IntoIterator<Item = AtlasRegionRect>,
    ) -> Result<Vec<AtlasRegion>> {
        let source_image = with_resources(|stores| stores.atlas(*atlas).map(|atlas| atlas.image))
            .ok_or(StaleHandle {
            kind: HandleKind::Atlas,
            id: atlas.debug_id(),
        })?;

        let readiness = if let Some(error) = source_image.resource_error() {
            BatchAtlasReadiness::Failed(format!("atlas source image failed: {error}"))
        } else if source_image.is_ready_for_render() {
            BatchAtlasReadiness::Ready(source_image.resource_dimensions())
        } else {
            BatchAtlasReadiness::Pending
        };

        let rects = rects.into_iter();
        let (lower, _) = rects.size_hint();
        let mut validated = Vec::with_capacity(lower);
        for rect in rects {
            if rect.width == 0 || rect.height == 0 {
                anyhow::bail!("atlas region width and height must be non-zero");
            }
            if let BatchAtlasReadiness::Ready(dimensions) = &readiness {
                install::validate_atlas_rect(rect, *dimensions)?;
            }
            validated.push(rect);
        }

        let mut regions = Vec::with_capacity(validated.len());
        with_resources_mut(|stores| {
            for rect in validated {
                let region_readiness = match &readiness {
                    BatchAtlasReadiness::Ready(_) => AtlasRegionReadiness::Ready,
                    BatchAtlasReadiness::Pending => AtlasRegionReadiness::Pending,
                    BatchAtlasReadiness::Failed(error) => {
                        AtlasRegionReadiness::Failed(error.clone())
                    }
                };
                regions.push(stores.insert_atlas_region_with_source(
                    *atlas,
                    Some(source_image),
                    rect,
                    region_readiness,
                ));
            }
        });
        Ok(regions)
    }

    pub fn destroy_atlas(&mut self, atlas: Atlas) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_atlas(atlas)).is_some() {
            let regions = self.regions_for_atlas(atlas);
            for region in regions {
                self.destroy_atlas_region(region)?;
            }
        }
        Ok(())
    }

    pub fn destroy_atlas_region(&mut self, region: AtlasRegion) -> Result<()> {
        if with_resources_mut(|stores| stores.remove_atlas_region(region)).is_some() {
            let before = self.sprites.len();
            self.sprites.retain(|_, sprite| match sprite.source {
                SpriteSource::AtlasRegion(source) => source != region,
                SpriteSource::Image(_) | SpriteSource::PaletteVariant(_) => true,
            });
            if self.sprites.len() != before {
                self.render_order_dirty = true;
            }
            let before = self.meshes.len();
            self.meshes.retain(|_, mesh| match mesh.source {
                MeshSource::AtlasRegion(source) => source != region,
                MeshSource::Image(_) | MeshSource::PaletteVariant(_) => true,
            });
            if self.meshes.len() != before {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    fn regions_for_atlas(&self, atlas: Atlas) -> Vec<AtlasRegion> {
        with_resources(|stores| stores.atlas_regions_for_atlas(atlas))
    }
}

enum BatchAtlasReadiness {
    Ready(Option<(u32, u32)>),
    Pending,
    Failed(String),
}

impl fmt::Debug for AtlasRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AtlasRegion")
            .field("rect", &self.rect())
            .field("is_ready", &self.is_ready())
            .field("is_failed", &self.is_failed())
            .finish()
    }
}

impl StoreHandle for AtlasRegion {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
    }
}
