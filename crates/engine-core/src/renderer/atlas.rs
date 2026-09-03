//! Atlas handles, region rectangles, and region readiness helpers.
//!
//! This module contains renderer-created atlas resource handles and the small
//! validation hooks that let regions start pending while their source image is
//! still loading. It does not parse atlas file formats or own named sheet data;
//! examples and helper crates translate format-specific metadata into
//! `AtlasRegionRect` values before calling `Renderer`.

use std::fmt;

use crate::resources::{AtlasRegionReadiness, OwnedIndex, ResourceOwnerId, StoreHandle};
use crate::{HandleKind, Image, Result, StaleHandle};

use super::{install, MeshSource, Renderer, SpriteSource};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Atlas {
    owned: OwnedIndex,
}

impl Atlas {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for Atlas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Atlas")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Atlas {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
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
    owned: OwnedIndex,
}

impl AtlasRegion {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl Renderer {
    pub fn create_atlas(&mut self, image: Image) -> Result<Atlas> {
        self.ensure_image_owner(image)?;
        if self
            .owner
            .with_store(|stores| stores.image(image).is_none())
        {
            return Err(StaleHandle {
                kind: HandleKind::Image,
                id: image.debug_id(),
            }
            .into());
        }
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_atlas(image)))
    }

    pub fn atlas_region(&mut self, atlas: &Atlas, rect: AtlasRegionRect) -> Result<AtlasRegion> {
        self.ensure_atlas_owner(*atlas)?;
        if self
            .owner
            .with_store(|stores| stores.atlas(*atlas).is_none())
        {
            return Err(StaleHandle {
                kind: HandleKind::Atlas,
                id: atlas.debug_id(),
            }
            .into());
        }
        if rect.width == 0 || rect.height == 0 {
            anyhow::bail!("atlas region width and height must be non-zero");
        }
        let image = self.atlas_image(*atlas)?;
        if matches!(self.image_status(image)?, crate::ResourceStatus::Ready) {
            install::validate_atlas_rect(rect, self.image_dimensions(image)?)?;
        }

        let readiness = install::atlas_region_initial_readiness(self, *atlas, rect);
        let region = self
            .owner
            .with_store_mut(|stores| stores.insert_atlas_region(*atlas, rect, readiness));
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
        self.ensure_atlas_owner(*atlas)?;
        let source_image = self
            .owner
            .with_store(|stores| stores.atlas(*atlas).map(|atlas| atlas.image))
            .ok_or(StaleHandle {
                kind: HandleKind::Atlas,
                id: atlas.debug_id(),
            })?;

        let readiness = if let Some(error) = self.image_error(source_image)? {
            BatchAtlasReadiness::Failed(format!("atlas source image failed: {error}"))
        } else if matches!(
            self.image_status(source_image)?,
            crate::ResourceStatus::Ready
        ) {
            BatchAtlasReadiness::Ready(self.image_dimensions(source_image)?)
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
        self.owner.with_store_mut(|stores| {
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
        if atlas.owner() != self.owner.id() {
            return Ok(());
        }
        if self
            .owner
            .with_store_mut(|stores| stores.remove_atlas(atlas))
            .is_some()
        {
            let regions = self.regions_for_atlas(atlas);
            for region in regions {
                self.destroy_atlas_region(region)?;
            }
        }
        Ok(())
    }

    pub fn destroy_atlas_region(&mut self, region: AtlasRegion) -> Result<()> {
        if region.owner() != self.owner.id() {
            return Ok(());
        }
        if self
            .owner
            .with_store_mut(|stores| stores.remove_atlas_region(region))
            .is_some()
        {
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
        self.owner
            .with_store(|stores| stores.atlas_regions_for_atlas(atlas))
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
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for AtlasRegion {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}
