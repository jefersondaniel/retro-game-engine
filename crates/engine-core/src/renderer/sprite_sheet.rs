//! Sprite sheet handles, region rectangles, and region readiness helpers.
//!
//! A sprite sheet is one image that already holds many pictures (an artist's
//! or a packing tool's output); its regions name rectangles in it. This module
//! holds those handles and the small validation hooks that let regions start
//! pending while their source image is still loading. It does not pack images
//! (that is `Atlas`, in `sheet.rs`), parse sheet file formats, or own named
//! sheet data;
//! examples and helper crates translate format-specific metadata into
//! `SpriteRegionRect` values before calling `Renderer`.

use std::fmt;

use crate::resources::{OwnedIndex, ResourceOwnerId, SpriteRegionReadiness, StoreHandle};
use crate::{HandleKind, Image, Result, StaleHandle};

use super::{install, MeshSource, Renderer, SpriteSource};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpriteSheet {
    owned: OwnedIndex,
}

impl SpriteSheet {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for SpriteSheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpriteSheet")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for SpriteSheet {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteRegionRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl SpriteRegionRect {
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            anyhow::bail!("sprite region width and height must be non-zero");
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
pub struct SpriteRegion {
    owned: OwnedIndex,
}

impl SpriteRegion {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl Renderer {
    pub fn create_sprite_sheet(&mut self, image: Image) -> Result<SpriteSheet> {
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
            .with_store_mut(|stores| stores.insert_sprite_sheet(image)))
    }

    pub fn sprite_region(
        &mut self,
        sheet: &SpriteSheet,
        rect: SpriteRegionRect,
    ) -> Result<SpriteRegion> {
        self.ensure_sprite_sheet_owner(*sheet)?;
        if self
            .owner
            .with_store(|stores| stores.sprite_sheet(*sheet).is_none())
        {
            return Err(StaleHandle {
                kind: HandleKind::SpriteSheet,
                id: sheet.debug_id(),
            }
            .into());
        }
        if rect.width == 0 || rect.height == 0 {
            anyhow::bail!("sprite region width and height must be non-zero");
        }
        let image = self.sprite_sheet_image(*sheet)?;
        if matches!(self.image_status(image)?, crate::ResourceStatus::Ready) {
            install::validate_region_rect(rect, self.image_dimensions(image)?)?;
        }

        let readiness = install::sprite_region_initial_readiness(self, *sheet, rect);
        let region = self
            .owner
            .with_store_mut(|stores| stores.insert_sprite_region(*sheet, rect, readiness));
        Ok(region)
    }

    /// Create multiple sprite regions during loading/setup.
    ///
    /// This is a convenience wrapper for sprite-sheet metadata that already has
    /// a list of rectangles. It keeps the same pending-image semantics as
    /// [`Renderer::sprite_region`]: regions backed by a loading image become
    /// drawable after the host-owned prepare path installs and validates the
    /// image.
    pub fn sprite_regions(
        &mut self,
        sheet: &SpriteSheet,
        rects: impl IntoIterator<Item = SpriteRegionRect>,
    ) -> Result<Vec<SpriteRegion>> {
        self.ensure_sprite_sheet_owner(*sheet)?;
        let source_image = self
            .owner
            .with_store(|stores| stores.sprite_sheet(*sheet).map(|state| state.image))
            .ok_or(StaleHandle {
                kind: HandleKind::SpriteSheet,
                id: sheet.debug_id(),
            })?;

        let readiness = if let Some(error) = self.image_error(source_image)? {
            BatchRegionReadiness::Failed(format!("sprite sheet source image failed: {error}"))
        } else if matches!(
            self.image_status(source_image)?,
            crate::ResourceStatus::Ready
        ) {
            BatchRegionReadiness::Ready(self.image_dimensions(source_image)?)
        } else {
            BatchRegionReadiness::Pending
        };

        let rects = rects.into_iter();
        let (lower, _) = rects.size_hint();
        let mut validated = Vec::with_capacity(lower);
        for rect in rects {
            if rect.width == 0 || rect.height == 0 {
                anyhow::bail!("sprite region width and height must be non-zero");
            }
            if let BatchRegionReadiness::Ready(dimensions) = &readiness {
                install::validate_region_rect(rect, *dimensions)?;
            }
            validated.push(rect);
        }

        let mut regions = Vec::with_capacity(validated.len());
        self.owner.with_store_mut(|stores| {
            for rect in validated {
                let region_readiness = match &readiness {
                    BatchRegionReadiness::Ready(_) => SpriteRegionReadiness::Ready,
                    BatchRegionReadiness::Pending => SpriteRegionReadiness::Pending,
                    BatchRegionReadiness::Failed(error) => {
                        SpriteRegionReadiness::Failed(error.clone())
                    }
                };
                regions.push(stores.insert_sprite_region_with_source(
                    *sheet,
                    Some(source_image),
                    rect,
                    region_readiness,
                ));
            }
        });
        Ok(regions)
    }

    pub fn destroy_sprite_sheet(&mut self, sheet: SpriteSheet) -> Result<()> {
        if sheet.owner() != self.owner.id() {
            return Ok(());
        }
        self.resources_changed();
        if self
            .owner
            .with_store_mut(|stores| stores.remove_sprite_sheet(sheet))
            .is_some()
        {
            let regions = self.regions_for_sprite_sheet(sheet);
            for region in regions {
                self.destroy_sprite_region(region)?;
            }
        }
        Ok(())
    }

    pub fn destroy_sprite_region(&mut self, region: SpriteRegion) -> Result<()> {
        if region.owner() != self.owner.id() {
            return Ok(());
        }
        self.resources_changed();
        if self
            .owner
            .with_store_mut(|stores| stores.remove_sprite_region(region))
            .is_some()
        {
            let before = self.sprites.len();
            self.sprites.retain(|_, sprite| match sprite.source {
                SpriteSource::SpriteRegion(source) => source != region,
                SpriteSource::Image(_) | SpriteSource::PaletteVariant(_) => true,
            });
            if self.sprites.len() != before {
                self.render_order_dirty = true;
            }
            let before = self.meshes.len();
            self.meshes.retain(|_, mesh| match mesh.source {
                MeshSource::SpriteRegion(source) => source != region,
                MeshSource::Image(_) | MeshSource::PaletteVariant(_) => true,
            });
            if self.meshes.len() != before {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    fn regions_for_sprite_sheet(&self, sheet: SpriteSheet) -> Vec<SpriteRegion> {
        self.owner
            .with_store(|stores| stores.sprite_regions_for_sheet(sheet))
    }
}

enum BatchRegionReadiness {
    Ready(Option<(u32, u32)>),
    Pending,
    Failed(String),
}

impl fmt::Debug for SpriteRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpriteRegion")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for SpriteRegion {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}
