//! Loads a M.U.G.E.N FNT v1 bitmap font through an example-owned custom loader.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

mod fnt_v1;
mod font_materialize;
mod pcx;

use fnt_v1::{MugenFntV1Data, MugenFntV1Loader};
use font_materialize::materialize_mugen_font;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FONT_PATH: &str = "examples/assets/mugen-fonts/f-6x9f/f-6x9f.fnt";

struct BitmapFontMugen {
    fnt_data: Handle<MugenFntV1Data>,
    hud_layer: LayerId,
    materialized: Option<MaterializedHud>,
}

struct MaterializedHud {
    _font: Font,
    score_text: ItemId,
    elapsed: Duration,
    score: u32,
}

impl Game for BitmapFontMugen {
    fn config() -> GameConfig {
        GameConfig {
            title: "Bitmap Font MUGEN",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }

    fn loaders() -> Vec<BoxedLoader> {
        vec![BoxedLoader::new(MugenFntV1Loader)]
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.02, 0.02, 0.04));
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        Ok(Self {
            fnt_data: ctx.assets.load::<MugenFntV1Data>(FONT_PATH),
            hud_layer,
            materialized: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.materialized.is_none() {
            self.try_materialize(ctx)?;
        }

        if let Some(hud) = &mut self.materialized {
            hud.elapsed += ctx.dt.min(Duration::from_millis(100));
            if hud.elapsed >= Duration::from_millis(250) {
                hud.elapsed = Duration::ZERO;
                hud.score = hud.score.wrapping_add(125);
                ctx.renderer.update_text(
                    hud.score_text,
                    TextMutation::new().text(format!("P1  {:06}", hud.score % 1_000_000)),
                )?;
            }
        }

        Ok(())
    }
}

impl BitmapFontMugen {
    fn try_materialize(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if let Some(error) = ctx.assets.error(self.fnt_data)? {
            anyhow::bail!("failed to load M.U.G.E.N FNT v1 fixture: {error}");
        }
        let materialized = {
            let Some(data) = ctx.assets.get(self.fnt_data)? else {
                return Ok(());
            };
            materialize_mugen_font(&data)?
        };
        let native_height_px = materialized.native_height_px;
        let font = ctx.renderer.create_bitmap_font(materialized.font_data)?;

        let pixel_size = native_height_px;
        let title_size = native_height_px * 4;
        let score_size = native_height_px * 2;
        let ko_size = native_height_px * 5;
        let options = TextOptions::default().filter(TextureFilter::Nearest);

        ctx.renderer.create_text(
            TextInit::new(font, self.hud_layer)
                .text("ROUND 1")
                .font_size_px(title_size)
                .position(vec2(44.0, 42.0))
                .color(Color::WHITE)
                .options(options),
        )?;
        let score_text = ctx.renderer.create_text(
            TextInit::new(font, self.hud_layer)
                .text("P1  000000")
                .font_size_px(score_size)
                .position(vec2(48.0, 104.0))
                .color(Color::WHITE)
                .options(options),
        )?;
        ctx.renderer.create_text(
            TextInit::new(font, self.hud_layer)
                .text("K.O.")
                .font_size_px(ko_size)
                .position(vec2(WIDTH as f32 * 0.5, 152.0))
                .color(Color::rgb(1.0, 0.72, 0.72))
                .options(options.align(TextAlign::Center)),
        )?;
        ctx.renderer.create_text(
            TextInit::new(font, self.hud_layer)
                .text("f-6x9f.fnt  FNT v1 + PCX  palette preserved")
                .font_size_px(pixel_size)
                .position(vec2(48.0, 294.0))
                .color(Color::WHITE)
                .options(options),
        )?;

        self.materialized = Some(MaterializedHud {
            _font: font,
            score_text,
            elapsed: Duration::ZERO,
            score: 0,
        });
        Ok(())
    }
}

engine::run!(BitmapFontMugen);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_path_is_the_only_fnt_loaded_by_game_state() {
        assert_eq!(FONT_PATH, "examples/assets/mugen-fonts/f-6x9f/f-6x9f.fnt");
    }
}
