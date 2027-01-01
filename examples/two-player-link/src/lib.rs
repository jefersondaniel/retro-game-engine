//! Links two games over WebRTC and shows both side by side.
//!
//! In a real game each player runs one [`Side`], and a server of yours carries the
//! signals between them. Here both are in one program, which hands them over itself.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;
use engine_net::{Event, Link, LinkConfig, SendError, Side};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const HALF: f32 = WIDTH as f32 / 2.0;
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";
const PLAYER_PATHS: [&str; 2] = [
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_idle.png",
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_green_idle.png",
];
const PLAYER_SCALE: f32 = 0.5;
const SPEED: f32 = 160.0;
const FIELD: (Vec2, Vec2) = (
    Vec2::new(8.0, 90.0),
    Vec2::new(HALF - 72.0, HEIGHT as f32 - 72.0),
);

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::KeyX, PlayerId::P1, PlayerButton::B),
];

/// One player's game. It knows of the other only what arrives over the link.
struct PlayerGame {
    link: Link,
    me: Vec2,
    other: Vec2,
    frame: u32,
    /// The newest frame heard of. Datagrams can arrive in another order.
    heard: u32,
    hellos: u32,
    status: String,
    closed: bool,
    sprites: [ItemId; 2],
    label: ItemId,
}

pub struct TwoPlayerLink {
    games: [PlayerGame; 2],
    time: f32,
    /// A hello that the link did not take yet.
    hello_waits: bool,
}

impl Game for TwoPlayerLink {
    fn config() -> GameConfig {
        GameConfig {
            title: "Two-Player Link",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.05, 0.09, 0.14));
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let font = ctx.assets.load_ttf(FONT_PATH);
        let images = PLAYER_PATHS.map(|path| ctx.assets.load_image(path));

        ctx.renderer.create_text(
            TextInit::new(font, layer)
                .text("Move the left game's player. A or Space says hello, B or X leaves.")
                .font_size_px(16)
                .position(vec2(HALF, HEIGHT as f32 - 22.0))
                .options(TextOptions::default().align(TextAlign::Center)),
        )?;

        let mut game = |index: usize, side: Side| -> anyhow::Result<PlayerGame> {
            let left = HALF * index as f32;
            ctx.renderer.create_text(
                TextInit::new(font, layer)
                    .text(format!("Player {}'s game", index + 1))
                    .font_size_px(28)
                    .position(vec2(left + 12.0, 12.0))
                    .color(Color::rgb(1.0, 0.92, 0.42)),
            )?;
            let label = ctx.renderer.create_text(
                TextInit::new(font, layer)
                    .text("connecting")
                    .font_size_px(20)
                    .position(vec2(left + 12.0, 48.0)),
            )?;
            let mut sprite = |image| {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(layer).scale_uniform(PLAYER_SCALE),
                )
            };
            let sprites = [sprite(images[index])?, sprite(images[1 - index])?];
            let start = vec2(60.0 + 100.0 * index as f32, 180.0);
            Ok(PlayerGame {
                link: Link::new(LinkConfig::new(side)),
                me: start,
                other: vec2(60.0 + 100.0 * (1 - index) as f32, 180.0),
                frame: 0,
                heard: 0,
                hellos: 0,
                status: String::new(),
                closed: false,
                sprites,
                label,
            })
        };
        let games = [game(0, Side::Offer)?, game(1, Side::Answer)?];
        Ok(Self {
            games,
            time: 0.0,
            hello_waits: false,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);
        self.time += dt;
        let p1 = ctx.input.players().p1();
        let (hello, leave) = (p1.a().pressed(), p1.b().pressed());

        let direction = vec2(axis(p1.left(), p1.right()), axis(p1.up(), p1.down()));
        let first = &mut self.games[0];
        first.me += direction.normalize_or_zero() * SPEED * dt;
        first.me = first.me.clamp(FIELD.0, FIELD.1);
        // Nobody plays the other one, so it walks in a circle.
        self.games[1].me = vec2(130.0, 190.0) + Vec2::from_angle(self.time) * 80.0;

        if self.games.iter().all(|game| game.closed) && hello {
            for (game, side) in self.games.iter_mut().zip([Side::Offer, Side::Answer]) {
                game.link = Link::new(LinkConfig::new(side));
                (game.heard, game.hellos, game.closed) = (0, 0, false);
                game.status = "connecting".into();
            }
            self.hello_waits = false;
        } else if hello {
            self.hello_waits = true;
        } else if leave {
            // The other game still gets a hello that is on its way.
            self.games[0].link.finish(Duration::from_secs(5));
        }

        // A message is refused before the link is up, and while too many wait to be sent.
        // So it is tried again in the next frame.
        if self.hello_waits {
            let sent = self.games[0].link.send_message(b"hello");
            self.hello_waits = matches!(sent, Err(SendError::NotConnected | SendError::Full));
        }

        for index in 0..2 {
            // What your lobby does in a real game: bring each text to the other player.
            for signal in self.games[index].poll() {
                self.games[1 - index].link.signal(&signal);
            }
        }
        for (index, game) in self.games.iter_mut().enumerate() {
            game.send_place();
            game.draw(ctx, HALF * index as f32)?;
        }
        Ok(())
    }
}

impl PlayerGame {
    /// Takes what the link has for this game. Returns the signals for the other one.
    fn poll(&mut self) -> Vec<String> {
        let mut signals = Vec::new();
        while let Some(event) = self.link.poll() {
            match event {
                Event::Signal(text) => signals.push(text),
                Event::Connected => self.status = "connected".into(),
                Event::Message(_) => {
                    self.hellos += 1;
                    self.status = format!("connected, {} hellos heard", self.hellos);
                }
                Event::Datagram(bytes) => self.hear_place(&bytes),
                Event::Closed(reason) => {
                    self.closed = true;
                    self.status = format!("{reason}\nA or Space connects again");
                }
            }
        }
        signals
    }

    /// Datagrams can get lost, so each one says everything: the next puts it right.
    fn send_place(&mut self) {
        self.frame += 1;
        let mut bytes = [0; 12];
        bytes[..4].copy_from_slice(&self.frame.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.me.x.to_le_bytes());
        bytes[8..].copy_from_slice(&self.me.y.to_le_bytes());
        let _ = self.link.send_datagram(&bytes);
    }

    /// The bytes come from outside, so nothing about them is certain.
    fn hear_place(&mut self, bytes: &[u8]) {
        let Ok(bytes) = <[u8; 12]>::try_from(bytes) else {
            return;
        };
        let number = |at: usize| [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
        let frame = u32::from_le_bytes(number(0));
        let place = vec2(f32::from_le_bytes(number(4)), f32::from_le_bytes(number(8)));
        if frame > self.heard && place.is_finite() {
            self.heard = frame;
            self.other = place.clamp(FIELD.0, FIELD.1);
        }
    }

    fn draw(&self, ctx: &mut FrameContext<'_>, left: f32) -> anyhow::Result<()> {
        for (sprite, place) in self.sprites.iter().zip([self.me, self.other]) {
            let place = place + vec2(left, 0.0);
            ctx.renderer
                .update_sprite(*sprite, SpriteMutation::new().position(place))?;
        }
        if !self.status.is_empty() {
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(self.status.as_str()))?;
        }
        Ok(())
    }
}

fn axis(negative: ButtonState, positive: ButtonState) -> f32 {
    f32::from(u8::from(positive.is_down())) - f32::from(u8::from(negative.is_down()))
}

engine::run!(TwoPlayerLink);
