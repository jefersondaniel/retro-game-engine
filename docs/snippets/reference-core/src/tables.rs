//! Checked data tables and sound lookup for the data-driven game guide.
//! The calling game supplies the file parser and frame context.

// ANCHOR: data-0
use std::collections::HashMap;

#[derive(serde::Deserialize)]
struct EnemyKind {
    speed: f32,
    health: u32,
    sheet: String,
    animations: HashMap<String, Animation>,
}

#[derive(serde::Deserialize)]
struct Animation {
    frames: Vec<[u32; 4]>, // x, y, width, height in the sheet
    seconds_per_frame: f32,
    looping: bool,
}
// ANCHOR_END: data-0

// ANCHOR: data-1
use engine::prelude::*;

struct SoundBank {
    sounds: HashMap<String, Sound>,
}

impl SoundBank {
    fn load(ctx: &mut FrameContext<'_>, names: &[&str]) -> Self {
        let sounds = names
            .iter()
            .map(|name| {
                (
                    name.to_string(),
                    ctx.assets.load_audio(&format!("game/sounds/{name}.ogg")),
                )
            })
            .collect();
        Self { sounds }
    }

    fn play(&self, ctx: &mut FrameContext<'_>, name: &str) -> engine::Result<()> {
        match self.sounds.get(name) {
            Some(&sound) => ctx.audio.play(sound, PlayParams::default()).map(|_| ()),
            None => {
                engine::log::warn!("no sound named {name}");
                Ok(())
            }
        }
    }
}
// ANCHOR_END: data-1
