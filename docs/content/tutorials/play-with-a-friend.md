+++
title = "Play with a friend"
weight = 8
template = "page.html"
+++

Open two windows. Each shows two characters, one above the other.
Walk the top character in the first window and watch it move in the
second. Then walk the bottom character in the second window. Press
Space to wave to the other player.

This time the windows are separate programs. They know what happens
in the other window only through the network.

You will try this on one computer first. Then you can give the second
program to someone else in your home.

**Networking is in beta.** The engine's network link has been tried
on one computer. Trying it between two computers is an experiment.
See [what has been tested](@/concepts/networking.md#what-has-been-tested)
before planning a game around it.

You need the [Quick Start](@/quick-start/_index.md) and its asset pack.
The walking comes from [Move a character](@/tutorials/move-a-sprite.md).
We will leave your existing game in place and add two programs beside it.

You can also [try two players in the browser](@/examples/two-player-link.md)
first. There, both games run on the same page, so the page can introduce
them itself. Here we have to do that part too.

## The Plan

Each player runs one copy of the game. A third program, called a
**lobby**, introduces them.

1. Both games call the lobby at an address you give them.
2. The lobby waits until both are there. It tells one to offer a
   connection and the other to answer.
3. Each game creates a `Link`. The links produce short texts called
   **signals**. The lobby carries each text to the other game.
4. Once connected, the games send their positions and waves over the
   link.

We will write the lobby in Rust. You already have the compiler, and
Rust's standard library has everything this little server needs on
Windows, macOS, and Linux. There is no second language to install and
no account to open.

The part of the game that calls this lobby is for **desktop**. It uses
a kind of network connection that a web page cannot open. The walking
and the code that uses `Link` are separate from that part.

## Prepare The Folder

In the `my-game` folder from the Quick Start, add `rge-net` to the
dependencies in `Cargo.toml`. Use the
[dependency lines in the networking guide](@/concepts/networking.md#add-the-crate).
Keep `anyhow` and the features from the Quick Start.

Your folder will soon hold three programs. Add one more line to the
`[package]` section, so that a plain `cargo run` still starts your
first game.

```toml
default-run = "my-game"
```

You will also add three files, and one line to `src/lib.rs`.

```text
my-game/
├── Cargo.toml      add two lines
├── assets/
└── src/
    ├── lib.rs      add one line
    ├── main.rs     leave alone
    ├── friends.rs  the new game
    └── bin/
        ├── room.rs     the lobby
        └── friends.rs  calls it
```

Create the `bin` folder inside `src` if it does not exist.

Cargo makes a program out of each `.rs` file directly inside
`src/bin`. You choose which one to start with `--bin`.

All three new files are [at the end of the page](#the-complete-game).
The next sections explain the pieces that make them work.

## Give The Players A Meeting Place

The lobby waits at an **address**, such as `127.0.0.1:7070`.

- `127.0.0.1` means this computer. Every computer has that address
  for talking to itself.
- `7070` is the **port**, a number that tells the computer which
  program should get the call. We chose it for this tutorial.

The lobby uses **TCP**, a connection that carries bytes in order.
It opens a `TcpListener` and accepts two calls.

<!-- BEGIN COMPILED: room-pair -->

```rust
    let listener = TcpListener::bind(&address)?;
    println!("Waiting for two players at {address}");
    let (mut first, _) = listener.accept()?;
    println!("One player is here");
    let (mut second, _) = listener.accept()?;
    drop(listener);

    first.write_all(b"O")?;
    second.write_all(b"A")?;
    println!("Both players are here");
```
<!-- END COMPILED: room-pair -->

The first game gets the letter `O` for offer. The second gets `A`
for answer. These letters belong to our lobby. They never go into
a `Link`.

Notice when we send the letters. If you take a minute to open the
second window, the first game can wait that whole minute. Its link
only starts trying to connect once it knows its side.

After the letters, the lobby copies bytes from the first connection
to the second and from the second to the first. One direction can
be waiting for bytes while the other has some to send. We give
each direction its own thread.

That is the whole server. It serves one pair of players and then
exits.

## Bring The Signals To The Game

Waiting at `accept` is fine in a server with nothing else to do.
Waiting for the network in a game's `frame` would freeze the picture
and the controls.

So the game asks very little of its connection to the lobby.

<!-- BEGIN COMPILED: friends-lobby -->

```rust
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
```
<!-- END COMPILED: friends-lobby -->

- `join` starts the work of calling the lobby.
- `next` takes one thing that has arrived, or gives back `None`
  straight away.
- `forward` gives a signal to the part that writes to the lobby.
  It returns `false` if it cannot take the signal.

`Lobby` is a trait we wrote for this game. It lets the walking game
work with any implementation of these three functions.

The desktop implementation at the end of the page uses two small
queues. A queue is a line of things waiting for their turn.

```text
signals to send:
game --> writing thread --> lobby

side, signals, or a lost lobby:
game <-- reading thread <-- lobby
```

The threads can wait for the network. The game uses `try_recv` and
`try_send`, which return immediately. Both queues have room for 128
entries. A broken lobby cannot make the game keep an ever-growing
list of signals.

### Where does one signal end?

TCP gives you a stream of bytes. Two writes can arrive together,
and one write can arrive in pieces.

Our two games agree to put a length before every signal. Two bytes
give the length, followed by exactly that many bytes of text.

Here is the reading end.

<!-- BEGIN COMPILED: friends-read -->

```rust
        let mut header = [0; 2];
        socket.read_exact(&mut header)?;
        let size = usize::from(u16::from_be_bytes(header));
        anyhow::ensure!((1..=SIGNAL_LIMIT).contains(&size), "bad signal length");

        let mut bytes = vec![0; size];
        socket.read_exact(&mut bytes)?;
        let text = String::from_utf8(bytes)?;
        incoming.send(Notice::Signal(text))?;
```
<!-- END COMPILED: friends-read -->

`read_exact` waits until it has all the bytes it asked for, or gives
an error if the connection fails. That is why this code lives on the
reading thread.

`from_be_bytes` reads a number with its biggest byte first. The writer
uses `to_be_bytes` to put the bytes in that same order.

We check the length **before** reserving memory for the text.
`SIGNAL_LIMIT` comes from `engine_net`. `String::from_utf8` then
checks that the bytes really are text.

## Make One Link Per Player

In the walking game, the link starts as `None`. The game still draws
both characters while it waits.

When the lobby gives us a side, we can make the link.

<!-- BEGIN COMPILED: friends-pair -->

```rust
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
```
<!-- END COMPILED: friends-pair -->

We give the first player the top row and the second the bottom row.
Both games draw the rows in the same order.

The link gives us **events**, things that have happened since we last
asked. Every frame, we call `poll` until there are no more.

<!-- BEGIN COMPILED: friends-events -->

```rust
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
```
<!-- END COMPILED: friends-events -->

There are two directions to remember.

- An `Event::Signal` goes **out** to the lobby.
- A `Notice::Signal` comes **in** from the lobby and goes into
  `link.signal`.

Keep doing both after `Connected`. The link can still discover
another way to reach the other player.

`Connected` is when we enable the controls. `Closed` is the last
event. The game leaves the reason on screen.

The other two events carry the bytes we choose to send.

## Tell Your Friend Where You Are

Suppose you walk three pixels to the right and tell your friend
"three pixels right". If that update gets lost, your friend will
always draw you three pixels behind.

Instead, tell your friend "I am at x = 218". If that update gets
lost, the next one might say "I am at x = 221". Your friend can put
you in the right place again.

A **datagram** is a small bundle of bytes that may get lost or arrive
late. It suits this job. We send a new one every frame, even when we
stand still. That last detail matters if the update where we stopped
got lost.

Our datagram takes six bytes.

| Bytes | Meaning |
| --- | --- |
| First four | A count of the updates this player has sent |
| Last two | The character's horizontal position, rounded to a whole pixel |

We already agree on the two rows, so there is no need to send a
vertical position.

<!-- BEGIN COMPILED: friends-place -->

```rust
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
```
<!-- END COMPILED: friends-place -->

Here we chose to put the smallest byte first. Both functions agree
on that order. The lobby's length and the game's positions are two
separate formats.

`read_place` refuses anything that is not exactly six bytes, and
any position outside the screen. Our pictures are 128 pixels wide,
so the last place the left edge can stand is `640 - 128`.

What if update 52 arrives before update 51? We remember 52 and
ignore 51. We also ignore another copy of 52.

A `u32` counter eventually goes back to zero. `wrapping_sub` measures
the distance forward around that circle of numbers. We accept a
number only if it is ahead by less than half the circle. This works
as long as we never miss half the circle's worth of updates between
two we accept.

The game keeps its own position as a fraction of a pixel. Only the
copy sent to the other player gets rounded.

## Wave And Leave

A wave is different. We want each wave we send to arrive once, in
order, while the link lasts. We use a **message**.

<!-- BEGIN COMPILED: friends-wave -->

```rust
                self.wave_waits |= p1.a().pressed();
                if self.wave_waits {
                    match link.send_message(b"wave") {
                        Ok(()) => self.wave_waits = false,
                        Err(SendError::Full | SendError::NotConnected) => {}
                        Err(_) => self.wave_waits = false,
                    }
                }
```
<!-- END COMPILED: friends-wave -->

`pressed()` is true once for each press. We keep the request until
the link takes it, or until the link has ended.

The little game remembers **one** waiting wave. Pressing Space twice
while a wave is waiting still sends one. A chat box would keep a
short list of the messages it owes instead.

Press X to leave. We stop accepting controls and call `finish` with
five seconds to let messages already taken by the link reach the
other end. We keep polling until `Closed`.

A wave still waiting in `wave_waits` has never entered the link.
Leaving cancels it.

Closing the window instead ends the link at once. Your friend still
sees that you left, but a last wave can get lost. For a result
that really matters, see
[Ending a match](@/concepts/networking.md#ending-a-match).

## Run It In Two Windows

Put the [complete code](#the-complete-game) below in your folder.

Open three terminals in `my-game`. These commands work in PowerShell
as well as a terminal on macOS or Linux.

**First terminal.** Start the lobby.

```sh
cargo run --features native --bin room
```

Wait until it prints `Waiting for two players at 127.0.0.1:7070`.
The first build can take a while.

**Second terminal.** Start the first game.

```sh
cargo run --features native --bin friends
```

A window opens with two characters. It says `Waiting for a friend`.
The lobby prints `One player is here`.

**Third terminal.** Start the other copy.

```sh
cargo run --features native --bin friends
```

The lobby should print `Both players are here`. Each window should
then say which player you are.

Put the windows side by side.

1. Click the first window. Hold the right arrow. The top character
   should walk right in both windows.
2. Click the second window. Hold the left arrow. The bottom character
   should walk left in both windows.
3. Press Space. Look at the wave count in the other window.
4. Press X. Leave both windows open until each shows why the link
   ended.

To play again, close both windows, then start the lobby and the two
games again. This little lobby serves one match.

The line at the top of a window tells you what happened.

| Text | What happened |
| --- | --- |
| `Cannot reach the lobby` | The lobby is not running, or it stopped before your friend came. Start it first, then the game. |
| `Lobby lost. Waiting for the link` | The lobby or the other game stopped while the two were being introduced. |
| `no connection in time (Signals)` | The games did not connect within 30 seconds. The word in brackets says how far they came. |
| `this game closed the link` | You pressed X. |
| `the other player left` | Your friend pressed X or closed the window. |
| `the other player went silent` | Nothing came from your friend's game for ten seconds. It may have crashed, or the network may be gone. |

You can stop the lobby once both games are connected. They no longer
need it. Before that it counts every window it has seen. If you close
one that was still waiting, start the lobby again too.

[When it doesn't connect](@/concepts/networking.md#when-it-doesn-t-connect)
in the networking guide has more to check.

## Try Two Computers In One Home

This is the first step here that has **not been tried** with the
engine on two computers.

Use a private home network you trust. Our lobby has no passwords and
does not encrypt its traffic. Anyone able to reach it could take one
of the two places. Do not open a port on your router for this lobby
or put it on a public server.

1. Put the same game folder on both computers. You need `Cargo.toml`,
   `Cargo.lock`, `src`, and `assets`. Leave out `target`. Install the
   [desktop tools](@/quick-start/_index.md#install-the-tools) on both.
2. On the computer that will run the lobby, find the IPv4 address of
   its Wi-Fi or Ethernet connection. On Windows run `ipconfig`. On
   macOS look under Network in System Settings. On Linux run
   `ip -4 address`. An address might look like `192.168.1.23`.
3. Substitute that computer's address for `192.168.1.23` in **all
   three** commands below.

On the first computer, start the lobby.

```sh
cargo run --features native --bin room -- 192.168.1.23:7070
```

On that same computer, in a second terminal, start one player.

```sh
cargo run --features native --bin friends -- 192.168.1.23:7070
```

On the other computer, start the other player.

```sh
cargo run --features native --bin friends -- 192.168.1.23:7070
```

Everything after `--` goes to the program. The lobby listens on the
address you give it. The games call that address.

If you leave `127.0.0.1` on the second computer, it will look for
a lobby on itself.

Check the lobby's three printed lines first. If only one player
arrives, check the address, the port, and the first computer's
firewall. Allow the lobby on your private network. Guest Wi-Fi can
keep devices apart even when both can reach the Internet.

If both arrive but the link fails, the game programs also need to be
able to exchange network packets. Allow the games on the private
network too.

## What Changes For The Internet?

The address you used at home usually means nothing in another home.
And putting our little lobby on the Internet would let strangers
join it.

A public lobby needs private rooms, a way to check who may join each
room, and limits on how much each player can send. It needs an
encrypted connection and a way to forget old matches. Some players
also need a server that carries their game packets.

[Players in different homes](@/concepts/networking.md#players-in-different-homes)
explains which servers do which jobs, how to give the link their
addresses, and what you pay for.

For the next change to the game, imagine putting one coin between
the two characters. If they both touch it, who gets the point?
[Keeping two games in step](@/advanced/networked-games.md) starts
there.

## The Complete Game

These are the files for both windows and the lobby.

### One line in src/lib.rs

Add this line at the top level of your existing `src/lib.rs`,
after any `//!` comments or `#![...]` attributes.

<!-- BEGIN COMPILED: friends-module -->

```rust
pub mod friends;
```
<!-- END COMPILED: friends-module -->

It makes the game in the next file available to the new desktop
program. Keep your existing game and its `engine::run!` line.

### src/bin/room.rs

This is the entire lobby. `pass` copies one direction until the
connection ends. Shutting down both sockets wakes the other direction
so the program can exit.

<!-- BEGIN COMPILED: room-server -->

```rust
use std::io::{self, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::thread;

fn pass(mut from: &TcpStream, mut to: &TcpStream) {
    let _ = io::copy(&mut from, &mut to);
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}

fn main() -> io::Result<()> {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:7070".into());
    let listener = TcpListener::bind(&address)?;
    println!("Waiting for two players at {address}");
    let (mut first, _) = listener.accept()?;
    println!("One player is here");
    let (mut second, _) = listener.accept()?;
    drop(listener);

    first.write_all(b"O")?;
    second.write_all(b"A")?;
    println!("Both players are here");

    thread::scope(|scope| {
        scope.spawn(|| pass(&first, &second));
        pass(&second, &first);
    });
    Ok(())
}
```
<!-- END COMPILED: room-server -->

### src/bin/friends.rs

This is the desktop part. It opens the connection, reads the one
letter that assigns a side, and starts a writer beside the reader.

The two handles made with `try_clone` refer to the same TCP
connection. One reads while the other writes.

If the connection fails, the reader tells the game with `Lost`.
A writer that fails shuts down the socket so the reader can stop too.

The last line chooses the walking game and tells it to use this
implementation of `Lobby`.

<!-- BEGIN COMPILED: friends-desktop -->

```rust
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread;

use engine_net::{Side, SIGNAL_LIMIT};
use my_game::friends::{Lobby, Notice, Walk};

struct DesktopLobby {
    incoming: Receiver<Notice>,
    outgoing: SyncSender<String>,
}

impl Lobby for DesktopLobby {
    fn join() -> Self {
        let (tell, incoming) = sync_channel(128);
        let (outgoing, send) = sync_channel(128);
        thread::spawn(move || {
            if exchange(&tell, send).is_err() {
                let _ = tell.send(Notice::Lost);
            }
        });
        Self { incoming, outgoing }
    }

    fn next(&mut self) -> Option<Notice> {
        self.incoming.try_recv().ok()
    }

    fn forward(&mut self, text: String) -> bool {
        !text.is_empty() && text.len() <= SIGNAL_LIMIT && self.outgoing.try_send(text).is_ok()
    }
}

fn exchange(incoming: &SyncSender<Notice>, outgoing: Receiver<String>) -> anyhow::Result<()> {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:7070".into());
    let mut socket = TcpStream::connect(address)?;
    let mut role = [0];
    socket.read_exact(&mut role)?;
    let side = match role[0] {
        b'O' => Side::Offer,
        b'A' => Side::Answer,
        _ => anyhow::bail!("unknown side"),
    };
    incoming.send(Notice::Paired(side))?;

    let mut writer = socket.try_clone()?;
    thread::spawn(move || {
        for text in outgoing {
            let header = (text.len() as u16).to_be_bytes();
            if writer.write_all(&header).is_err() || writer.write_all(text.as_bytes()).is_err() {
                break;
            }
        }
        let _ = writer.shutdown(Shutdown::Both);
    });

    loop {
        let mut header = [0; 2];
        socket.read_exact(&mut header)?;
        let size = usize::from(u16::from_be_bytes(header));
        anyhow::ensure!((1..=SIGNAL_LIMIT).contains(&size), "bad signal length");

        let mut bytes = vec![0; size];
        socket.read_exact(&mut bytes)?;
        let text = String::from_utf8(bytes)?;
        incoming.send(Notice::Signal(text))?;
    }
}

engine::run!(Walk<DesktopLobby>);
```
<!-- END COMPILED: friends-desktop -->

### src/friends.rs

`Walk` holds two sprite IDs and two horizontal positions. `row` says
which one this player controls. `1 - row` is always the other one.

`new` creates the characters and a line of text. `frame` brings in
signals, takes the link's events, reads the controls, and moves the
sprites. The characters keep their places after the match ends.

The lobby and the link can fail separately. If the lobby goes away
during play, the game can keep using a working link. If it goes away
during setup, we show that and let the link report its own outcome.

<!-- BEGIN COMPILED: friends-game -->

```rust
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

                self.wave_waits |= p1.a().pressed();
                if self.wave_waits {
                    match link.send_message(b"wave") {
                        Ok(()) => self.wave_waits = false,
                        Err(SendError::Full | SendError::NotConnected) => {}
                        Err(_) => self.wave_waits = false,
                    }
                }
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
```
<!-- END COMPILED: friends-game -->

[Run it in two windows](#run-it-in-two-windows) when the files are
in place.
