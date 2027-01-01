//! Keyboard volume controls for the audio guides. Run as a desktop example
//! or use the listing as the Quick Start library. Hosts supply sound and saves.

// ANCHOR: volume-menu
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
];

const KEY: &str = "volumes";
const DEFAULTS: [u8; 2] = [2, 4];

fn read_levels(bytes: &[u8]) -> Option<[u8; 2]> {
    let [music, effects] = *bytes else {
        return None;
    };
    (music <= 4 && effects <= 4).then_some([music, effects])
}

fn step(level: u8, down: bool, up: bool) -> u8 {
    match (down, up) {
        (true, false) => level.saturating_sub(1),
        (false, true) => (level + 1).min(4),
        _ => level,
    }
}

#[derive(PartialEq)]
struct Panel {
    unlocked: bool,
    files: [ResourceStatus; 2],
    music: PlaybackStatus,
    coin: PlaybackStatus,
    levels: [u8; 2],
    save: &'static str,
}

pub struct Course {
    tracks: [Sound; 2],
    groups: [AudioGroupId; 2],
    music: PlaybackHandle,
    coin: PlaybackHandle,
    levels: [u8; 2],
    writable: bool,
    request: Option<StorageFlush>,
    save: &'static str,
    label: ItemId,
    previous: Option<Panel>,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Sound check",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            storage_id: StorageId::new("org.example.sound-check"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        let (levels, writable, save) = if !ctx.storage.is_enabled()
            || matches!(ctx.storage.status(), StorageStatus::Failed(_))
        {
            (DEFAULTS, false, "Storage unavailable")
        } else {
            match ctx.storage.get(KEY) {
                None => (DEFAULTS, true, "Defaults"),
                Some(bytes) => match read_levels(bytes) {
                    Some(pair) => (pair, true, "Loaded"),
                    None => (DEFAULTS, false, "Invalid save"),
                },
            }
        };

        // ANCHOR: start-mix
        let music_group = ctx.audio.create_group()?;
        let effects = ctx.audio.create_group()?;
        ctx.audio
            .set_group_volume(music_group, levels[0] as f32 / 4.0)?;
        ctx.audio
            .set_group_volume(effects, levels[1] as f32 / 4.0)?;

        let song = ctx.assets.load_audio("assets/music/adventure.ogg");
        let chime = ctx.assets.load_audio("assets/sounds/coin.wav");
        let music = ctx
            .audio
            .play(song, PlayParams::default().looped().group(music_group))?;
        // Try one coin at startup so we can compare it with the loop.
        let coin = ctx
            .audio
            .play(chime, PlayParams::default().group(effects))?;
        // ANCHOR_END: start-mix

        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .position(vec2(24.0, 24.0))
                .font_size_px(24),
        )?;
        Ok(Self {
            tracks: [song, chime],
            groups: [music_group, effects],
            music,
            coin,
            levels,
            writable,
            request: None,
            save,
            label,
            previous: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let player = ctx.input.players().p1();
        let levels = [
            step(
                self.levels[0],
                player.left().pressed(),
                player.right().pressed(),
            ),
            step(
                self.levels[1],
                player.down().pressed(),
                player.up().pressed(),
            ),
        ];
        if levels != self.levels {
            for (group, level) in self.groups.into_iter().zip(levels) {
                ctx.audio.set_group_volume(group, level as f32 / 4.0)?;
            }
            self.levels = levels;
            if self.writable {
                self.request = match ctx.storage.set(KEY, levels) {
                    Ok(()) => Some(ctx.storage.flush()),
                    Err(_) => {
                        self.save = "Change rejected";
                        None
                    }
                };
            }
        }
        if let Some(request) = self.request {
            self.save = match ctx.storage.flush_status(request) {
                StorageFlushStatus::Saving => "Saving",
                StorageFlushStatus::Failed => "Write failed",
                StorageFlushStatus::Saved => {
                    self.request = None;
                    "Saved"
                }
            };
        }

        // ANCHOR: music-keys
        if player.start().pressed() {
            if ctx.audio.playback_status(self.music) == PlaybackStatus::Paused {
                ctx.audio.resume(self.music)?;
            } else {
                ctx.audio.pause(self.music)?;
            }
        }
        if player.a().pressed() && ctx.audio.is_unlocked() {
            self.coin = ctx
                .audio
                .play(self.tracks[1], PlayParams::default().group(self.groups[1]))?;
        }
        // ANCHOR_END: music-keys

        let panel = Panel {
            unlocked: ctx.audio.is_unlocked(),
            files: [
                ctx.audio.sound_status(self.tracks[0])?,
                ctx.audio.sound_status(self.tracks[1])?,
            ],
            music: ctx.audio.playback_status(self.music),
            coin: ctx.audio.playback_status(self.coin),
            levels: self.levels,
            save: self.save,
        };
        if self.previous.as_ref() != Some(&panel) {
            for sound in self.tracks {
                if let Some(error) = ctx.audio.sound_error(sound)? {
                    engine::log::error!("Sound failed: {error}");
                }
            }
            let prompt = if panel.unlocked {
                "Unlocked"
            } else {
                "Click to enable sound"
            };
            let text = format!(
                "{prompt}\nMusic  {}/4   {:?}   {:?}\nCoin   {}/4   {:?}   {:?}\n{}\n\n\
                 Left / Right   Music\nDown / Up   Effects\n\
                 Enter   Pause or resume music\nSpace   Play coin",
                self.levels[0],
                panel.files[0],
                panel.music,
                self.levels[1],
                panel.files[1],
                panel.coin,
                self.save,
            );
            engine::log::info!("{text}");
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(text))?;
            self.previous = Some(panel);
        }
        Ok(())
    }
}

engine::run!(Course);
// ANCHOR_END: volume-menu

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_mute_is_valid_but_bad_lengths_and_levels_are_rejected() {
        assert_eq!(read_levels(&[0, 4]), Some([0, 4]));
        for bytes in [&[][..], &[1], &[0, 5], &[5, 0], &[2, 3, 4]] {
            assert_eq!(read_levels(bytes), None);
        }
    }

    #[test]
    fn levels_stay_in_range() {
        for n in 0..=4 {
            assert_eq!(step(n, true, true), n);
            assert_eq!(step(n, false, false), n);
            assert_eq!(step(n, true, false), n.saturating_sub(1));
            assert_eq!(step(n, false, true), (n + 1).min(4));
        }
    }
}
