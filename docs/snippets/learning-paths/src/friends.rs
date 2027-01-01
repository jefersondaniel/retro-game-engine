//! A two-player walking game for the networking tutorial.
//!
//! The desktop launcher supplies the lobby. Walk owns the link and the
//! pictures. Round holds the state that starts over after both votes.
//! No part of the frame waits for the lobby or the network.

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
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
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
    round: Round,
    sprites: [ItemId; 2],
    label: ItemId,
}

struct Round {
    id: u32,
    x: [f32; 2],
    sent: u32,
    heard: Option<u32>,
    pending: Option<&'static [u8]>,
    waves: u64,
    mine: bool,
    theirs: bool,
}

impl Round {
    fn new(id: u32) -> Self {
        Self {
            id,
            x: [256.0; 2],
            sent: 0,
            heard: None,
            pending: None,
            waves: 0,
            mine: false,
            theirs: false,
        }
    }

    fn vote(&mut self, local: bool) -> String {
        if local {
            self.mine = true;
        } else {
            self.theirs = true;
        }
        if self.mine && self.theirs {
            *self = Self::new(self.id.wrapping_add(1));
            format!("Round {}", self.id)
        } else if local {
            "Waiting for your friend to agree".into()
        } else {
            "Another round? Press Enter".into()
        }
    }
}

// ANCHOR: friends-place
fn place(round: u32, number: u32, x: f32) -> [u8; 10] {
    let [a, b, c, d] = round.to_le_bytes();
    let [e, f, g, h] = number.to_le_bytes();
    let [i, j] = (x.round() as u16).to_le_bytes();
    [a, b, c, d, e, f, g, h, i, j]
}
// ANCHOR_END: friends-place

fn read_place(bytes: &[u8], round: u32, last: Option<u32>) -> Option<(u32, f32)> {
    let [a, b, c, d, e, f, g, h, i, j] = <[u8; 10]>::try_from(bytes).ok()?;
    let id = u32::from_le_bytes([a, b, c, d]);
    let number = u32::from_le_bytes([e, f, g, h]);
    let x = f32::from(u16::from_le_bytes([i, j]));
    if id != round || x > RIGHT_EDGE {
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
            round: Round::new(1),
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

        let round = &mut self.round;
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
                // ANCHOR: friends-events
                Event::Message(bytes) => match bytes.as_slice() {
                    b"wave" if self.playing => {
                        round.waves += 1;
                        if !round.mine {
                            status = Some(format!("Waves from your friend: {}", round.waves));
                        }
                    }
                    b"again" if self.playing => status = Some(round.vote(false)),
                    _ => {}
                },
                // ANCHOR_END: friends-events
                Event::Datagram(bytes) => {
                    if let Some((number, x)) = read_place(&bytes, round.id, round.heard) {
                        round.heard = Some(number);
                        round.x[1 - self.row] = x;
                    }
                }
                Event::Closed(reason) => {
                    self.playing = false;
                    self.ended = true;
                    status = Some(reason.to_string());
                }
            }
        }

        // Once the two play, the link works without the lobby.
        let lobby_lost = std::mem::take(&mut self.lobby_failed);
        if lobby_lost && !self.playing && !self.ended {
            status = Some("Lobby lost. Waiting for the link".into());
        }

        if self.playing {
            let p1 = ctx.input.players().p1();
            if p1.b().pressed() {
                self.playing = false;
                round.pending = None;
                link.finish(Duration::from_secs(5));
                status = Some("Leaving".into());
            } else {
                let right = f32::from(u8::from(p1.right().is_down()));
                let left = f32::from(u8::from(p1.left().is_down()));
                let distance = (right - left) * 200.0 * ctx.dt.as_secs_f32();
                let x = &mut round.x[self.row];
                *x = (*x + distance).clamp(0.0, RIGHT_EDGE);

                round.sent = round.sent.wrapping_add(1);
                let _ = link.send_datagram(&place(round.id, round.sent, *x));

                if !round.mine {
                    if p1.start().pressed() {
                        round.pending = Some(b"again");
                    } else if p1.a().pressed() && round.pending.is_none() {
                        round.pending = Some(b"wave");
                    }
                }
                // ANCHOR: friends-wave
                if let Some(bytes) = round.pending {
                    match link.send_message(bytes) {
                        Ok(()) => {
                            round.pending = None;
                            if bytes == b"again" {
                                status = Some(round.vote(true));
                            }
                        }
                        Err(SendError::Full | SendError::NotConnected) => {}
                        Err(_) => round.pending = None,
                    }
                }
                // ANCHOR_END: friends-wave
            }
        }

        for (row, y) in ROWS.into_iter().enumerate() {
            ctx.renderer.update_sprite(
                self.sprites[row],
                SpriteMutation::new().position(vec2(round.x[row], y)),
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
        assert_eq!(read_place(&place(1, 42, 210.6), 1, None), Some((42, 211.0)));
        assert_eq!(
            read_place(&place(1, 43, RIGHT_EDGE), 1, Some(42)),
            Some((43, RIGHT_EDGE))
        );
    }

    #[test]
    fn malformed_positions_never_move_the_character() {
        assert_eq!(read_place(&[], 1, None), None);
        assert_eq!(read_place(&[0; 9], 1, None), None);
        assert_eq!(read_place(&[0; 11], 1, None), None);
        assert_eq!(read_place(&place(1, 4, RIGHT_EDGE + 1.0), 1, None), None);
    }

    #[test]
    fn a_late_or_repeated_position_cannot_replace_a_newer_one() {
        assert_eq!(read_place(&place(1, 51, 10.0), 1, Some(52)), None);
        assert_eq!(read_place(&place(1, 52, 10.0), 1, Some(52)), None);
        assert_eq!(
            read_place(&place(1, 53, 10.0), 1, Some(52)),
            Some((53, 10.0))
        );
    }

    #[test]
    fn the_counter_can_wrap() {
        assert_eq!(
            read_place(&place(1, 0, 12.0), 1, Some(u32::MAX)),
            Some((0, 12.0))
        );
        assert_eq!(read_place(&place(1, u32::MAX, 12.0), 1, Some(0)), None);
        assert_eq!(read_place(&place(1, 1 << 31, 12.0), 1, Some(0)), None);
    }

    #[test]
    fn positions_must_belong_to_the_current_round() {
        assert_eq!(read_place(&place(1, 900, 10.0), 2, None), None);
        assert_eq!(read_place(&place(3, 1, 10.0), 2, None), None);
        assert_eq!(read_place(&place(2, 1, 10.0), 2, None), Some((1, 10.0)));
    }

    #[test]
    fn either_player_can_ask_first() {
        for first in [true, false] {
            let mut round = Round::new(1);
            round.x = [12.0, 400.0];
            round.waves = 3;
            round.sent = 20;
            round.heard = Some(19);

            round.vote(first);
            assert_eq!(round.id, 1);
            assert_eq!(round.x, [12.0, 400.0]);
            assert_eq!(round.mine, first);
            assert_eq!(round.theirs, !first);

            round.vote(!first);
            assert_eq!(round.id, 2);
            assert_eq!(round.x, [256.0; 2]);
            assert_eq!(round.waves, 0);
            assert_eq!(round.sent, 0);
            assert_eq!(round.heard, None);
            assert_eq!(round.pending, None);
            assert!(!round.mine);
            assert!(!round.theirs);
        }
    }

    #[test]
    fn one_vote_cannot_start_a_round() {
        let mut round = Round::new(1);
        round.vote(true);
        round.vote(true);
        assert_eq!(round.id, 1);
        round.vote(false);
        assert_eq!(round.id, 2);
    }
}
