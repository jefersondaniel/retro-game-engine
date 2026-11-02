//! Renderer-owned resource install helpers.
//!
//! This module keeps host-prepare install semantics out of the renderer
//! monolith. It owns framework-side image/font readiness transitions and the
//! sprite-region validation that follows image readiness changes. Backend-native
//! texture objects still belong to host renderers, not engine-core.

use crate::resources::{FontState, ImageState, SpriteRegionReadiness};
use crate::{
    BitmapFontData, Font, FontPayload, HandleKind, Image, ImageData, RendererBackendCaps, Result,
    SpriteRegion, SpriteRegionRect, SpriteSheet, StaleHandle,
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

    /// Images may be larger than the maximum texture size: sprites draw them
    /// as tiles (`tiles.rs`, ADR 0030).
    pub(crate) fn validate_image_data(&self, data: &ImageData) -> Result<()> {
        data.validate()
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
        self.rebuild_all_layers();
        // Oversized images stay drawable: their tiles are rebuilt at the new
        // size when next drawn.
        self.tiles.set_tile_size(caps.max_texture_size);
        self.owner.with_store_mut(|stores| {
            for atlas in stores.atlases_mut() {
                atlas.color.set_max_texture_size(caps.max_texture_size);
                atlas.index.set_max_texture_size(caps.max_texture_size);
            }
        });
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

    pub(crate) fn validate_sprite_regions_for_image(&mut self, image: Image) {
        for region in self
            .owner
            .with_store(|stores| stores.sprite_regions_for_image(image))
        {
            validate_sprite_region_if_possible(self, region);
        }
    }
}

pub(super) fn validate_region_rect(
    rect: SpriteRegionRect,
    dimensions: Option<(u32, u32)>,
) -> Result<()> {
    let Some((image_width, image_height)) = dimensions else {
        anyhow::bail!("sprite sheet source image dimensions are unavailable");
    };
    let right = rect
        .x
        .checked_add(rect.width)
        .ok_or_else(|| anyhow::anyhow!("sprite region x + width overflows"))?;
    let bottom = rect
        .y
        .checked_add(rect.height)
        .ok_or_else(|| anyhow::anyhow!("sprite region y + height overflows"))?;
    if right > image_width || bottom > image_height {
        anyhow::bail!(
            "sprite region ({}, {}, {}, {}) exceeds source image bounds {}x{}",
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

pub(super) fn sprite_region_initial_readiness(
    renderer: &Renderer,
    sheet: SpriteSheet,
    rect: SpriteRegionRect,
) -> SpriteRegionReadiness {
    let Ok(image) = renderer.sprite_sheet_image(sheet) else {
        return SpriteRegionReadiness::Failed("sprite sheet handle is stale".to_string());
    };
    if let Ok(Some(error)) = renderer.image_error(image) {
        SpriteRegionReadiness::Failed(format!("sprite sheet source image failed: {error}"))
    } else if matches!(
        renderer.image_status(image),
        Ok(crate::ResourceStatus::Ready)
    ) {
        match validate_region_rect(rect, renderer.image_dimensions(image).ok().flatten()) {
            Ok(()) => SpriteRegionReadiness::Ready,
            Err(error) => SpriteRegionReadiness::Failed(error.to_string()),
        }
    } else {
        SpriteRegionReadiness::Pending
    }
}

pub(super) fn validate_sprite_region_if_possible(renderer: &Renderer, region: SpriteRegion) {
    renderer.owner.with_store_mut(|stores| {
        let Some(state) = stores.sprite_region(region) else {
            return;
        };
        if !matches!(state.readiness, SpriteRegionReadiness::Pending) {
            return;
        }
        let rect = state.rect;
        let Some(image) = state.source_image else {
            if let Some(state) = stores.sprite_region_mut(region) {
                state.readiness =
                    SpriteRegionReadiness::Failed("sprite sheet handle is stale".to_string());
            }
            return;
        };

        let next = match stores.image(image) {
            Some(ImageState::Failed(error)) => Some(SpriteRegionReadiness::Failed(format!(
                "sprite sheet source image failed: {error}"
            ))),
            Some(ImageState::Ready(payload)) => Some(
                validate_region_rect(rect, Some(payload.dimensions()))
                    .map(|()| SpriteRegionReadiness::Ready)
                    .unwrap_or_else(|error| SpriteRegionReadiness::Failed(error.to_string())),
            ),
            Some(ImageState::Loading | ImageState::Installing(_)) => None,
            None => Some(SpriteRegionReadiness::Failed(
                "sprite sheet source image handle is stale".to_string(),
            )),
        };
        if let Some(next) = next {
            if let Some(state) = stores.sprite_region_mut(region) {
                state.readiness = next;
            }
        }
    });
}
