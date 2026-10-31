//! Renderer-owned resource install helpers.
//!
//! This module keeps host-prepare install semantics out of the renderer
//! monolith. It owns framework-side image/font readiness transitions and the
//! atlas-region validation that follows image readiness changes. Backend-native
//! texture objects still belong to host renderers, not engine-core.

use crate::resources::{AtlasRegionReadiness, FontState, ImageState};
use crate::{
    Atlas, AtlasRegion, AtlasRegionRect, BitmapFontData, Font, FontPayload, HandleKind, Image,
    ImageData, RendererBackendCaps, Result, StaleHandle,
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
        data.validate()?;
        let (width, height) = data.dimensions();
        self.validate_texture_dimensions(width, height, "image")
    }

    pub(crate) fn validate_texture_dimensions(
        &self,
        width: u32,
        height: u32,
        label: &str,
    ) -> Result<()> {
        if width > self.backend_caps.max_texture_size.x
            || height > self.backend_caps.max_texture_size.y
        {
            anyhow::bail!(
                "{label} dimensions {width}x{height} exceed backend max texture size {}x{}",
                self.backend_caps.max_texture_size.x,
                self.backend_caps.max_texture_size.y
            );
        }
        Ok(())
    }

    pub(crate) fn validate_bitmap_font_data(&self, data: &crate::BitmapFontData) -> Result<()> {
        Self::validate_bitmap_font_data_against_caps(data, self.backend_caps)
    }

    pub(crate) fn refresh_backend_caps_for_reset(
        &mut self,
        caps: RendererBackendCaps,
    ) -> Result<()> {
        super::viewport::validate_logical_viewport(self.viewport, caps.max_logical_viewport_size)?;
        self.backend_caps = caps;
        self.invalidate_oversized_images_and_variants();
        self.ttf_glyph_cache.begin_frame(
            self.ttf_glyph_cache.current_scale(),
            caps.max_texture_size.x.min(caps.max_texture_size.y),
        );
        let failures = self.owner.with_store(|stores| {
            stores
                .font_handles()
                .into_iter()
                .filter_map(|font| {
                    let payload = match stores.font(font) {
                        Some(FontState::Ready(FontPayload::Bitmap(data)))
                        | Some(FontState::Installing(FontPayload::Bitmap(data))) => data,
                        Some(
                            FontState::Ready(FontPayload::Ttf(_))
                            | FontState::Installing(FontPayload::Ttf(_))
                            | FontState::Loading
                            | FontState::Failed(_),
                        )
                        | None => return None,
                    };
                    Self::validate_bitmap_font_data_against_caps(payload, caps)
                        .err()
                        .map(|error| (font, error.to_string()))
                })
                .collect::<Vec<_>>()
        });
        if failures.is_empty() {
            return Ok(());
        }
        self.owner.with_store_mut(|stores| {
            for (font, error) in failures {
                if let Some(state) = stores.font_mut(font) {
                    *state = FontState::Failed(format!(
                        "bitmap font is not drawable after graphics reset: {error}"
                    ));
                }
            }
        });
        Ok(())
    }

    fn invalidate_oversized_images_and_variants(&self) {
        self.owner.with_store_mut(|stores| {
            for image in stores.image_handles() {
                let dimensions = match stores.image(image) {
                    Some(ImageState::Ready(payload)) => payload.data.dimensions(),
                    Some(ImageState::Installing(data)) => data.dimensions(),
                    _ => continue,
                };
                let Err(error) =
                    self.validate_texture_dimensions(dimensions.0, dimensions.1, "image")
                else {
                    continue;
                };
                let error = format!("image is not drawable after graphics reset: {error}");
                if let Some(state) = stores.image_mut(image) {
                    *state = ImageState::Failed(error.clone());
                }
                // Ready atlas regions must not keep advertising readiness after
                // their image fails. Pending installs must fail consistently too.
                for region in stores.atlas_regions_for_image(image) {
                    if let Some(state) = stores.atlas_region_mut(region) {
                        if !matches!(state.readiness, AtlasRegionReadiness::Failed(_)) {
                            state.readiness =
                                AtlasRegionReadiness::Failed(format!("atlas source {error}"));
                        }
                    }
                }
            }
            for variant in stores.palette_variant_handles() {
                let Some(state) = stores.palette_variant_mut(variant) else {
                    continue;
                };
                if state.failure.is_some() {
                    continue;
                }
                let source = state.source;
                let Some((width, height)) = stores
                    .indexed_image(source)
                    .map(|indexed| (indexed.width, indexed.height))
                else {
                    continue;
                };
                let Some(state) = stores.palette_variant_mut(variant) else {
                    continue;
                };
                if let Err(error) =
                    self.validate_texture_dimensions(width, height, "palette variant")
                {
                    state.failure = Some(format!(
                        "palette variant is not drawable after graphics reset: {error}"
                    ));
                }
            }
        });
    }

    fn validate_bitmap_font_data_against_caps(
        data: &BitmapFontData,
        caps: RendererBackendCaps,
    ) -> Result<()> {
        for page in data.pages() {
            let dimensions = page.dimensions();
            if dimensions.x > caps.max_texture_size.x || dimensions.y > caps.max_texture_size.y {
                anyhow::bail!(
                    "bitmap font page {} dimensions {}x{} exceed backend max texture size {}x{}",
                    page.id().raw(),
                    dimensions.x,
                    dimensions.y,
                    caps.max_texture_size.x,
                    caps.max_texture_size.y
                );
            }
        }
        Ok(())
    }

    pub(crate) fn install_image(&mut self, image: Image, data: ImageData) -> Result<()> {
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
        self.validate_image_data(&data)?;
        self.image_install_stats.installed_images += 1;
        self.image_install_stats.installed_bytes += data.pixels().len() as u64;
        self.set_image_ready(image, data)?;
        Ok(())
    }

    pub(crate) fn install_font(&mut self, font: &Font, payload: FontPayload) -> Result<()> {
        self.ensure_font_owner(*font)?;
        if self.owner.with_store(|stores| stores.font(*font).is_none()) {
            return Err(StaleHandle {
                kind: HandleKind::Font,
                id: font.debug_id(),
            }
            .into());
        }
        if let FontPayload::Bitmap(data) = &payload {
            self.validate_bitmap_font_data(data)?;
        }
        self.set_font_ready(*font, payload);
        Ok(())
    }

    pub(crate) fn validate_atlas_regions_for_image(&mut self, image: Image) {
        for region in self
            .owner
            .with_store(|stores| stores.atlas_regions_for_image(image))
        {
            validate_atlas_region_if_possible(self, region);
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
    renderer: &Renderer,
    atlas: Atlas,
    rect: AtlasRegionRect,
) -> AtlasRegionReadiness {
    let Ok(image) = renderer.atlas_image(atlas) else {
        return AtlasRegionReadiness::Failed("atlas handle is stale".to_string());
    };
    if let Ok(Some(error)) = renderer.image_error(image) {
        AtlasRegionReadiness::Failed(format!("atlas source image failed: {error}"))
    } else if matches!(
        renderer.image_status(image),
        Ok(crate::ResourceStatus::Ready)
    ) {
        match validate_atlas_rect(rect, renderer.image_dimensions(image).ok().flatten()) {
            Ok(()) => AtlasRegionReadiness::Ready,
            Err(error) => AtlasRegionReadiness::Failed(error.to_string()),
        }
    } else {
        AtlasRegionReadiness::Pending
    }
}

pub(super) fn validate_atlas_region_if_possible(renderer: &Renderer, region: AtlasRegion) {
    renderer.owner.with_store_mut(|stores| {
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
