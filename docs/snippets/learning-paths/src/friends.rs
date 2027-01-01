//! A two-player walking game for the networking tutorial.
//!
//! The launcher supplies the lobby. The game owns the link, checks the
//! other player's positions, and never waits for the lobby or the network.

// ANCHOR: friends-game
use std::time::Duration;

use engine::prelude::*;
use engine_net::{Event, Link, LinkConfig, SendError, Side};

const RIGHT_EDGE: f32 = 640.0 - 128.0;
const ROWS: [f32; 2] = [48.0, 196.0];

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::KeyX, PlayerId::P1, PlayerButton::B),
];

// ANCHOR: friends-lobby
pub enum Notice {
    Paired(Side),
    Signal(String),
    Lost,
}

pub trait Lobby: Sized + 'static {
    fn join() -> Self;
    fn next(&mut self) -> Option<Notice>;
    fn forward(&mut self, text: String) -> bool;
}
// ANCHOR_END: friends-lobby

pub struct Walk<L> {
    lobby: L,
    lobby_failed: bool,
    link: Option<Link>,
    playing: bool,
    ended: bool,
    row: usize,
    x: [f32; 2],
    sent: u32,
    heard: Option<u32>,
    wave_waits: bool,
    waves: u64,
    sprites: [ItemId; 2],
    label: ItemId,
}

// ANCHOR: friends-place
fn place(number: u32, x: f32) -> [u8; 6] {
    let [a, b, c, d] = number.to_le_bytes();
    let [e, f] = (x.round() as u16).to_le_bytes();
    [a, b, c, d, e, f]
}

fn read_place(bytes: &[u8], last: Option<u32>) -> Option<(u32, f32)> {
    let [a, b, c, d, e, f] = <[u8; 6]>::try_from(bytes).ok()?;
    let number = u32::from_le_bytes([a, b, c, d]);
    let x = f32::from(u16::from_le_bytes([e, f]));
    if x > RIGHT_EDGE {
        return None;
    }
    if let Some(last) = last {
        let ahead = number.wrapping_sub(last);
        if ahead == 0 || ahead >= (1 << 31) {
            return None;
        }
    }
    Some((number, x))
}
// ANCHOR_END: friends-place

impl<L: Lobby> Game for Walk<L> {
    fn config() -> GameConfig {
        GameConfig {
            title: "Play with a friend",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.12, 0.2));
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let label = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .text("Waiting for a friend")
                .font_size_px(22)
                .position(vec2(12.0, 10.0)),
        )?;
        let mut character = |y| {
            ctx.renderer.create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(layer).position(vec2(256.0, y)),
            )
        };
        let sprites = [character(ROWS[0])?, character(ROWS[1])?];
        Ok(Self {
            lobby: L::join(),
            lobby_failed: false,
            link: None,
            playing: false,
            ended: false,
            row: 0,
            x: [256.0; 2],
            sent: 0,
            heard: None,
            wave_waits: false,
            waves: 0,
            sprites,
            label,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.ended {
            return Ok(());
        }
        let mut status: Option<String> = None;

        // Limit the lobby work in one frame.
        for _ in 0..16 {
            let Some(notice) = self.lobby.next() else {
                break;
            };
            match notice {
                // ANCHOR: friends-pair
                Notice::Paired(side) => {
                    self.row = if side == Side::Offer { 0 } else { 1 };
                    self.link = Some(Link::new(LinkConfig::new(side)));
                    status = Some("Connecting".into());
                }
                Notice::Signal(text) => {
                    if let Some(link) = &mut self.link {
                        link.signal(&text);
                    }
                }
                // ANCHOR_END: friends-pair
                Notice::Lost => self.lobby_failed = true,
            }
        }

        let Some(link) = &mut self.link else {
            if self.lobby_failed {
                self.ended = true;
                ctx.renderer.update_text(
                    self.label,
                    TextMutation::new().text("Cannot reach the lobby"),
                )?;
            }
            return Ok(());
        };

        // ANCHOR: friends-events
        while let Some(event) = link.poll() {
            match event {
                Event::Signal(text) => {
                    if !self.lobby.forward(text) {
                        self.lobby_failed = true;
                    }
                }
                Event::Connected => {
                    self.playing = true;
                    status = Some(format!("Connected. You are player {}", self.row + 1));
                }
                Event::Message(bytes) => {
                    if self.playing && bytes.as_slice() == b"wave" {
                        self.waves += 1;
                        status = Some(format!("Waves from your friend: {}", self.waves));
                    }
                }
                Event::Datagram(bytes) => {
                    if let Some((number, x)) = read_place(&bytes, self.heard) {
                        self.heard = Some(number);
                        self.x[1 - self.row] = x;
                    }
                }
                Event::Closed(reason) => {
                    self.playing = false;
                    self.ended = true;
                    status = Some(reason.to_string());
                }
            }
        }
        // ANCHOR_END: friends-events

        // Once the two play, the link works without the lobby.
        let lobby_lost = std::mem::take(&mut self.lobby_failed);
        if lobby_lost && !self.playing && !self.ended {
            status = Some("Lobby lost. Waiting for the link".into());
        }

        if self.playing {
            let p1 = ctx.input.players().p1();
            if p1.b().pressed() {
                self.playing = false;
                self.wave_waits = false;
                link.finish(Duration::from_secs(5));
                status = Some("Leaving".into());
            } else {
                let right = f32::from(u8::from(p1.right().is_down()));
                let left = f32::from(u8::from(p1.left().is_down()));
                let distance = (right - left) * 200.0 * ctx.dt.as_secs_f32();
                let x = &mut self.x[self.row];
                *x = (*x + distance).clamp(0.0, RIGHT_EDGE);

                self.sent = self.sent.wrapping_add(1);
                let _ = link.send_datagram(&place(self.sent, *x));

                // ANCHOR: friends-wave
                self.wave_waits |= p1.a().pressed();
                if self.wave_waits {
                    match link.send_message(b"wave") {
                        Ok(()) => self.wave_waits = false,
                        Err(SendError::Full | SendError::NotConnected) => {}
                        Err(_) => self.wave_waits = false,
                    }
                }
                // ANCHOR_END: friends-wave
            }
        }

        for (row, y) in ROWS.into_iter().enumerate() {
            ctx.renderer.update_sprite(
                self.sprites[row],
                SpriteMutation::new().position(vec2(self.x[row], y)),
            )?;
        }
        if let Some(text) = status {
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(text))?;
        }
        Ok(())
    }
}
// ANCHOR_END: friends-game

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_survives_the_trip_to_bytes_and_back() {
        assert_eq!(read_place(&place(42, 210.6), None), Some((42, 211.0)));
        assert_eq!(
            read_place(&place(43, RIGHT_EDGE), Some(42)),
            Some((43, RIGHT_EDGE))
        );
    }

    #[test]
    fn malformed_positions_never_move_the_character() {
        assert_eq!(read_place(&[], None), None);
        assert_eq!(read_place(&[0; 5], None), None);
        assert_eq!(read_place(&[0; 7], None), None);
        assert_eq!(read_place(&place(4, RIGHT_EDGE + 1.0), None), None);
    }

    #[test]
    fn a_late_or_repeated_position_cannot_replace_a_newer_one() {
        assert_eq!(read_place(&place(51, 10.0), Some(52)), None);
        assert_eq!(read_place(&place(52, 10.0), Some(52)), None);
        assert_eq!(read_place(&place(53, 10.0), Some(52)), Some((53, 10.0)));
    }

    #[test]
    fn the_counter_can_wrap() {
        assert_eq!(read_place(&place(0, 12.0), Some(u32::MAX)), Some((0, 12.0)));
        assert_eq!(read_place(&place(u32::MAX, 12.0), Some(0)), None);
        assert_eq!(read_place(&place(1 << 31, 12.0), Some(0)), None);
    }
}
