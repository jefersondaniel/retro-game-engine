//! Renderer-owned resource install helpers.
//!
//! This module keeps host-prepare install semantics out of the renderer
//! monolith. It owns framework-side image/font readiness transitions and the
//! atlas-region validation that follows image readiness changes. Backend-native
//! texture objects still belong to host renderers, not engine-core.

use crate::resources::{with_resources, with_resources_mut, AtlasRegionReadiness, ImageState};
use crate::{
    Atlas, AtlasRegion, AtlasRegionRect, Font, HandleKind, Image, ImageData, Result, StaleHandle,
    TtfFontData,
};

use super::{ImageInstallStats, Renderer};

impl Renderer {
    pub(crate) fn begin_image_install_batch(&mut self) {
        self.image_install_stats = ImageInstallStats::default();
    }

    #[doc(hidden)]
    /// Prototype diagnostics for the most recent `Assets::prepare_renderer` batch.
    /// Reset every time that hidden host-runner bridge runs.
    pub fn image_install_stats(&self) -> ImageInstallStats {
        self.image_install_stats
    }

    pub(crate) fn validate_image_data(&self, data: &ImageData) -> Result<()> {
        let (width, height) = data.dimensions();
        if width > self.backend_caps.max_texture_size.x
            || height > self.backend_caps.max_texture_size.y
        {
            anyhow::bail!(
                "image dimensions {width}x{height} exceed backend max texture size {}x{}",
                self.backend_caps.max_texture_size.x,
                self.backend_caps.max_texture_size.y
            );
        }
        Ok(())
    }

    pub(crate) fn install_image(&mut self, image: Image, data: ImageData) -> Result<()> {
        if !image.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Image,
                id: image.debug_id(),
            }
            .into());
        }
        self.validate_image_data(&data)?;
        self.image_install_stats.installed_images += 1;
        self.image_install_stats.installed_bytes += data.pixels().len() as u64;
        image.set_ready(data);
        Ok(())
    }

    pub(crate) fn install_font(&mut self, font: &Font, data: TtfFontData) -> Result<()> {
        if !font.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Font,
                id: font.debug_id(),
            }
            .into());
        }
        font.set_ready(data);
        Ok(())
    }

    pub(crate) fn validate_atlas_regions_for_image(&mut self, image: Image) {
        for region in with_resources(|stores| stores.atlas_regions_for_image(image)) {
            region.validate_if_possible();
        }
    }
}

pub(super) fn validate_atlas_rect(
    rect: AtlasRegionRect,
    dimensions: Option<(u32, u32)>,
) -> Result<()> {
    let Some((image_width, image_height)) = dimensions else {
        anyhow::bail!("atlas source image dimensions are unavailable");
    };
    let right = rect
        .x
        .checked_add(rect.width)
        .ok_or_else(|| anyhow::anyhow!("atlas region x + width overflows"))?;
    let bottom = rect
        .y
        .checked_add(rect.height)
        .ok_or_else(|| anyhow::anyhow!("atlas region y + height overflows"))?;
    if right > image_width || bottom > image_height {
        anyhow::bail!(
            "atlas region ({}, {}, {}, {}) exceeds source image bounds {}x{}",
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            image_width,
            image_height
        );
    }
    Ok(())
}

pub(super) fn atlas_region_initial_readiness(
    atlas: Atlas,
    rect: AtlasRegionRect,
) -> AtlasRegionReadiness {
    let Some(image) = atlas.image() else {
        return AtlasRegionReadiness::Failed("atlas handle is stale".to_string());
    };
    if let Some(error) = image.resource_error() {
        AtlasRegionReadiness::Failed(format!("atlas source image failed: {error}"))
    } else if image.is_ready_for_render() {
        match validate_atlas_rect(rect, image.resource_dimensions()) {
            Ok(()) => AtlasRegionReadiness::Ready,
            Err(error) => AtlasRegionReadiness::Failed(error.to_string()),
        }
    } else {
        AtlasRegionReadiness::Pending
    }
}

pub(super) fn validate_atlas_region_if_possible(region: AtlasRegion) {
    with_resources_mut(|stores| {
        let Some(state) = stores.atlas_region(region) else {
            return;
        };
        if !matches!(state.readiness, AtlasRegionReadiness::Pending) {
            return;
        }
        let rect = state.rect;
        let Some(image) = state.source_image else {
            if let Some(state) = stores.atlas_region_mut(region) {
                state.readiness = AtlasRegionReadiness::Failed("atlas handle is stale".to_string());
            }
            return;
        };

        let next = match stores.image(image) {
            Some(ImageState::Failed(error)) => Some(AtlasRegionReadiness::Failed(format!(
                "atlas source image failed: {error}"
            ))),
            Some(ImageState::Ready(payload)) => Some(
                validate_atlas_rect(rect, Some(payload.data.dimensions()))
                    .map(|()| AtlasRegionReadiness::Ready)
                    .unwrap_or_else(|error| AtlasRegionReadiness::Failed(error.to_string())),
            ),
            Some(ImageState::Loading | ImageState::Installing(_)) => None,
            None => Some(AtlasRegionReadiness::Failed(
                "atlas source image handle is stale".to_string(),
            )),
        };
        if let Some(next) = next {
            if let Some(state) = stores.atlas_region_mut(region) {
                state.readiness = next;
            }
        }
    });
}
