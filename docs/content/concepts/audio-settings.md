+++
title = "Add saved volume controls"
weight = 105
+++

Give music and sound effects separate keys. Turn the music down
while it plays, test an effect in isolation, then close the game
and check that both settings come back.

## Try the controls

Start with a copy of [Quick Start](@/quick-start/_index.md).
Keep `Cargo.toml`, `src/main.rs` and the pack's `assets` folder.
You need `music/adventure.ogg`, `sounds/coin.wav` and
`fonts/kenney_pixel.ttf` inside it.

Replace `src/lib.rs` with the [complete program](#complete-program)
below. Run `cargo run --features native` or `cargo rge web --serve`.
In a browser, click inside the game if prompted. Wait for `Unlocked`
and two `Ready` files. The last column tracks the [individual plays](@/concepts/audio.md#knowing-when-a-sound-ends).

| Key | What to try |
| --- | --- |
| Left / Right | Lower or raise Music one step per press. At zero, check that it can still say `Playing`. |
| Down / Up | Lower or raise Effects. The Coin row shows the setting. |
| Space | Play a coin at the current effects level. |
| Enter | Pause or resume just the music. |

With empty storage, look for `Defaults`, Music 2/4 and Coin 4/4.
Pause the music and press Space. Press Down twice and try Space
again. Compare the same effect at both settings. Press Enter to
resume, then Left once. Wait for **Saved** before closing.

Open the game again the same way. Look for **Loaded**, Music 1/4
and Coin 2/4. Pause lasts only for this session. In a browser,
use the same profile, site and port. The desktop game has its own
store.

## Connect the groups

Create both groups once in `new`. Each step is a quarter of the
original volume multiplier. Set the levels **before** starting the
music so even the first play uses the saved setting.

Assign the group on every `play`, including later effects. If the
coin ignores Down, check the `group` on the Space request.
A new effect can use the same group even if it comes from another
file. Changing the group affects current and future plays.
Muting keeps the music moving. Pausing holds its place.

## Keep the last change

Save two bytes under `volumes`, music first. Keep the same
`storage_id` across launches. Save the levels alone because the
engine gives you new group and playback handles each run.

The menu writes only when a level changes. `set` updates memory.
`flush` requests a write and returns a ticket. Check the newest
ticket in `frame` so an older success cannot mark a later change
as saved.

| Message | What happens next |
| --- | --- |
| `Storage unavailable` or `Invalid save` | Use defaults for this run and leave storage alone. Check the initial load or the length and range of the two bytes. |
| `Change rejected` | The new mix still works in memory. The store refused the pair. Check [storage limits](@/concepts/saving-data.md). |
| `Saving` or `Write failed` | Keep playing and checking the ticket. A retry can still succeed. Closing now can lose the change. |

## Complete program

The menu redraws its label and logs the same text when a value changes.
If the label is missing, check the font path and the log.
For a failed sound or a loop waiting for permission, see
[loading and unlock](@/concepts/audio.md#sounds-that-are-still-loading).

<!-- BEGIN COMPILED: volume-menu -->

```rust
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
```
<!-- END COMPILED: volume-menu -->

Continue to [assets and loading](@/concepts/assets-loading.md) or
[save more than two settings](@/concepts/saving-data.md).
