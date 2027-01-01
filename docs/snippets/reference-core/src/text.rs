//! Text guide helpers. Call from a game with its own renderer and labels.
//! Tests drive the loading steps without opening a window.

use engine::prelude::*;

// ANCHOR: reference-font-metrics
/// Baseline of an unscaled 16-pixel label whose top is at `top`.
pub fn label_baseline(ctx: &FrameContext<'_>, font: Font, top: f32) -> engine::Result<Option<f32>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    Ok(ctx
        .renderer
        .font_metrics(font, 16)?
        .map(|metrics| top + metrics.ascent))
}
// ANCHOR_END: reference-font-metrics

// ANCHOR: reference-font-smoothing
/// Create a TrueType font with hard edges from the file's bytes.
pub fn hard_edged_font(ctx: &mut FrameContext<'_>, bytes: &[u8]) -> engine::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?.smoothing(FontSmoothing::None);
    ctx.renderer.create_ttf_font(data)
}
// ANCHOR_END: reference-font-smoothing

// ANCHOR: reference-ttf-data
pub fn install_ttf(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> engine::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?;
    ctx.renderer.create_ttf_font(data)
}

/// The second face of a TrueType collection (`.ttc`).
pub fn install_second_face(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> engine::Result<Font> {
    let data = TtfFontData::from_collection(bytes, 1)?;
    ctx.renderer.create_ttf_font(data)
}
// ANCHOR_END: reference-ttf-data

// ANCHOR: reference-text-measure
/// Centers a title stretched to twice its width, once its font has loaded.
pub fn centered_title(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
) -> engine::Result<Option<ItemId>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    let Some(size) = ctx.renderer.measure_text(font, 16, "ROUND 1")? else {
        return Ok(None); // the font is still loading
    };
    let scale = vec2(2.0, 1.0);
    let x = (ctx.renderer.viewport().size.x as f32 - size.x * scale.x) / 2.0;
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("ROUND 1")
            .font_size_px(16)
            .position(vec2(x, 24.0))
            .scale(scale),
    )?;
    debug_assert_eq!(ctx.renderer.text_size(item)?, Some(size * scale));
    Ok(Some(item))
}
// ANCHOR_END: reference-text-measure

// ANCHOR: moving-label
pub fn moving_label(font: Font, layer: LayerId) -> TextInit {
    let options = TextOptions::default()
        .snap(TextSnap::Never)
        .filter(TextureFilter::Linear);
    TextInit::new(font, layer)
        .text("Bonus")
        .position(vec2(12.5, 40.0))
        .options(options)
}
// ANCHOR_END: moving-label

// ANCHOR: wrap-hint
pub fn wrap_hint(renderer: &mut engine::Renderer, font: Font, hint: ItemId) -> engine::Result<()> {
    // ANCHOR: hint-options
    let Some(row) = renderer.measure_text(font, 24, "Up / Down to choose")? else {
        anyhow::bail!("Cannot measure the hint");
    };
    let options = TextOptions::default()
        .align(TextAlign::Center)
        .max_width(row.x);
    renderer.update_text(hint, TextMutation::new().options(options))?;
    // ANCHOR_END: hint-options

    let Some(size) = renderer.text_size(hint)? else {
        anyhow::bail!("Cannot measure the wrapped hint");
    };
    let Some(metrics) = renderer.font_metrics(font, 24)? else {
        anyhow::bail!("Cannot read the hint's font metrics");
    };
    let last_line_top = 336.0 - metrics.ascent;
    let top = last_line_top - (size.y - metrics.line_height);
    renderer.update_text(hint, TextMutation::new().position(vec2(320.0, top)))
}
// ANCHOR_END: wrap-hint

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{host::RuntimeBuilder, CompletedLoad, LoadedAsset, RendererConfig};

    const FONT: &str = "assets/fonts/kenney_pixel.ttf";

    #[test]
    fn wrap_controls_at_the_first_phrase() -> engine::Result<()> {
        let mut runtime = RuntimeBuilder::new()?;
        let mut renderer = runtime.take_renderer(RendererConfig::default())?;
        let mut assets = runtime.take_assets()?;
        let channels = assets.load_channels().unwrap();
        let font = assets.load_ttf(FONT);
        let layer = renderer.create_layer(LayerConfig::default())?;
        let hint = renderer.create_text(
            TextInit::new(font, layer)
                .font_size_px(24)
                .text("Up / Down to choose     Space to confirm"),
        )?;
        assert_eq!(renderer.text_size(hint)?, None);
        let request = channels.requests.try_recv()?;
        let bytes = include_bytes!("../../../tutorial-assets/assets/fonts/kenney_pixel.ttf");
        let data = TtfFontData::from_static(bytes)?;
        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Font(data)),
        })?;
        assets.prepare()?;
        assert_eq!(renderer.font_status(font)?, ResourceStatus::Installing);
        let row = renderer
            .measure_text(font, 24, "Up / Down to choose")?
            .unwrap();
        let metrics = renderer.font_metrics(font, 24)?.unwrap();
        assert_eq!(renderer.text_size(hint)?.unwrap().y, metrics.line_height);
        assets.prepare_renderer(&mut renderer)?;
        assert_eq!(renderer.font_status(font)?, ResourceStatus::Ready);
        wrap_hint(&mut renderer, font, hint)?;
        assert_eq!(
            renderer.text_size(hint)?,
            Some(vec2(row.x, 2.0 * metrics.line_height))
        );
        renderer.update_text(hint, TextMutation::new().scale(vec2(-2.0, 1.0)))?;
        assert_eq!(renderer.text_size(hint)?, Some(row * 2.0));
        let wider = TextOptions::default()
            .align(TextAlign::Center)
            .max_width(row.x * 2.0);
        renderer.update_text(hint, TextMutation::new().options(wider).scale_uniform(1.0))?;
        assert_eq!(
            renderer.text_size(hint)?,
            renderer.measure_text(font, 24, "Up / Down to choose Space to confirm")?
        );
        Ok(())
    }

    #[test]
    fn a_failed_font_stays_failed_until_unloaded() -> engine::Result<()> {
        let mut runtime = RuntimeBuilder::new()?;
        let mut renderer = runtime.take_renderer(RendererConfig::default())?;
        let mut assets = runtime.take_assets()?;
        let channels = assets.load_channels().unwrap();
        let font = assets.load_ttf(FONT);
        let layer = renderer.create_layer(LayerConfig::default())?;
        let label = renderer.create_text(TextInit::new(font, layer).text("Score 0"))?;
        let request = channels.requests.try_recv()?;
        channels.completions.send(CompletedLoad::failed_error(
            &request,
            anyhow::anyhow!("missing"),
        ))?;
        assets.prepare()?;
        assert!(renderer.font_error(font)?.unwrap().contains("missing"));
        assert_eq!(renderer.text_size(label)?, None);
        assert_eq!(renderer.measure_text(font, 24, "Score 0")?, None);
        assert_eq!(renderer.font_metrics(font, 24)?, None);
        assert_eq!(assets.load_ttf(FONT), font);
        renderer.unload_font(font)?;
        assert!(renderer.text_size(label).is_err());
        assert!(renderer.font_status(font).is_err());
        assert_ne!(assets.load_ttf(FONT), font);
        Ok(())
    }
}
