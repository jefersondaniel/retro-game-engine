//! Two-player controls for the input guides. Run as a desktop example
//! or use the listing as the Quick Start library. Hosts supply pad slots.

// ANCHOR: controls-lab
use engine::prelude::*;

const PLAYERS: [PlayerId; 2] = [PlayerId::P1, PlayerId::P2];
const SAVE: &str = "p1.jump";

// ANCHOR: jump-keys
const fn keys(jump: KeyboardKey) -> [KeyboardBinding; 2] {
    [
        KeyboardBinding::player(jump, PlayerId::P1, PlayerButton::A),
        KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P2, PlayerButton::A),
    ]
}

fn jump_key(bytes: &[u8]) -> Option<KeyboardKey> {
    let key = KeyboardKey::from_code(std::str::from_utf8(bytes).ok()?)?;
    match key {
        KeyboardKey::Space | KeyboardKey::KeyZ | KeyboardKey::KeyX => Some(key),
        _ => None,
    }
}
// ANCHOR_END: jump-keys

type Seats = [Option<ControllerSlot>; 2];

fn update_seats(ctx: &mut FrameContext<'_>, seats: &mut Seats) -> engine::Result<bool> {
    let before = *seats;
    for seat in seats.iter_mut() {
        if let Some(slot) = *seat {
            let pad = ctx.input.controllers().slot(slot);
            if !pad.is_connected() || pad.button(ControllerButton::Select).pressed() {
                ctx.rumble.stop(slot);
                ctx.input_bindings.set_controller_player(slot, None)?;
                *seat = None;
            }
        }
    }
    for (slot, pad) in ctx.input.controllers().connected() {
        if pad.button(ControllerButton::Start).pressed() && !seats.contains(&Some(slot)) {
            if let Some(i) = seats.iter().position(Option::is_none) {
                ctx.input_bindings
                    .set_controller_player(slot, Some(PLAYERS[i]))?;
                seats[i] = Some(slot);
            }
        }
    }
    Ok(before != *seats)
}

// ANCHOR: jump-rumble
fn pulse(ctx: &mut FrameContext<'_>, player: PlayerId) -> bool {
    for (slot, pad) in ctx.input.controllers().connected() {
        if ctx.input_bindings.controller_player(slot) == Some(player) && pad.has_rumble() {
            let duration = std::time::Duration::from_millis(250);
            ctx.rumble
                .play(slot, RumbleEffect::dual(0.8, 0.3, duration));
            return true;
        }
    }
    false
}
// ANCHOR_END: jump-rumble

type Panel = (Seats, [u32; 2], [u32; 2], KeyboardKey, bool, &'static str);

pub struct Course {
    seats: Seats,
    jumps: [u32; 2],
    requests: [u32; 2],
    key: KeyboardKey,
    choosing: bool,
    writable: bool,
    save: &'static str,
    ticket: Option<StorageFlush>,
    label: ItemId,
    previous: Option<Panel>,
}

impl Game for Course {
    fn config() -> GameConfig {
        const DEFAULTS: &[KeyboardBinding] = &keys(KeyboardKey::Space);
        GameConfig {
            title: "Two players",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default()
                .with_player_count(2)
                .with_keyboard(DEFAULTS),
            storage_id: StorageId::new("org.example.two-players"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        for i in 0..MAX_CONTROLLERS {
            ctx.input_bindings
                .set_controller_player(ControllerSlot::from_index(i), None)?;
        }
        let writable =
            ctx.storage.is_enabled() && !matches!(ctx.storage.status(), StorageStatus::Failed(_));
        let (key, save) = if !writable {
            (KeyboardKey::Space, "Session only")
        } else {
            match ctx.storage.get(SAVE) {
                None => (KeyboardKey::Space, "Default"),
                Some(bytes) => match jump_key(bytes) {
                    Some(key) => (key, "Loaded"),
                    None => (KeyboardKey::Space, "Invalid key"),
                },
            }
        };
        ctx.input_bindings.set_keyboard(&keys(key))?;
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .position(vec2(24.0, 24.0))
                .font_size_px(24),
        )?;
        Ok(Self {
            seats: [None; 2],
            jumps: [0; 2],
            requests: [0; 2],
            key,
            choosing: false,
            writable,
            save,
            ticket: None,
            label,
            previous: None,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        let changed = update_seats(ctx, &mut self.seats)?;
        let keyboard = ctx.input.keyboard();
        if self.choosing {
            if let Some(key) = keyboard.pressed_keys().next() {
                if key == KeyboardKey::Escape {
                    self.choosing = false;
                } else if let Some(key) = jump_key(key.code().as_bytes()) {
                    ctx.input_bindings.set_keyboard(&keys(key))?;
                    self.key = key;
                    self.choosing = false;
                    if self.writable {
                        self.ticket = match ctx.storage.set(SAVE, key.code().as_bytes()) {
                            Ok(()) => Some(ctx.storage.flush()),
                            Err(_) => {
                                self.save = "Rejected";
                                None
                            }
                        };
                    }
                }
            }
        } else if keyboard.key(KeyboardKey::KeyR).pressed() {
            self.choosing = true;
        } else if !changed {
            for (i, player) in PLAYERS.into_iter().enumerate() {
                if ctx
                    .input
                    .players()
                    .player(player)
                    .is_some_and(|p| p.a().pressed())
                {
                    self.jumps[i] += 1;
                    if pulse(ctx, player) {
                        self.requests[i] += 1;
                    }
                }
            }
        }
        if let Some(ticket) = self.ticket {
            self.save = match ctx.storage.flush_status(ticket) {
                StorageFlushStatus::Saving => "Saving",
                StorageFlushStatus::Saved => "Saved",
                StorageFlushStatus::Failed => "Write failed",
            };
        }
        let panel = (
            self.seats,
            self.jumps,
            self.requests,
            self.key,
            self.choosing,
            self.save,
        );
        if self.previous == Some(panel) {
            return Ok(());
        }
        let prompt = if self.choosing {
            "Choose Space, Z or X. Escape cancels."
        } else {
            "R changes P1. Choose Space to reset."
        };
        let mut text = format!(
            "{prompt}\nP1 {}   P2 Enter   {}\nStart joins. Select leaves. South jumps.\n",
            self.key.code(),
            self.save
        );
        for i in 0..2 {
            let slot = self.seats[i].map(|slot| slot.index());
            text.push_str(&format!(
                "\nP{} pad {:?}   jumps {}   requests {}",
                i + 1,
                slot,
                self.jumps[i],
                self.requests[i]
            ));
        }

        engine::log::info!("{text}");
        ctx.renderer
            .update_text(self.label, TextMutation::new().text(text.as_str()))?;
        self.previous = Some(panel);
        Ok(())
    }
}

engine::run!(Course);
// ANCHOR_END: controls-lab

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_menu_choices_round_trip() {
        for key in [KeyboardKey::Space, KeyboardKey::KeyZ, KeyboardKey::KeyX] {
            assert_eq!(jump_key(key.code().as_bytes()), Some(key));
            assert_eq!(keys(key)[1].key, KeyboardKey::Enter);
        }
        for bad in [b"Enter".as_slice(), b"KeyR", b"", b"Z", &[255]] {
            assert_eq!(jump_key(bad), None);
        }
        Course::config().input.validate().unwrap();
    }
}
