+++
title = "Play with a friend"
weight = 8
template = "page.html"
+++

Open two windows. Each shows two characters, one above the other.

Walk the top character in the first window. Watch it move in the
second. Wave to your friend, then ask to play another round.

The windows are separate programs. Each knows what happened in
the other only through the network.

You will start on one computer. Then you can try two computers
in your home.

**Networking is in beta.** The link has been tried on one computer.
Two separate computers are still an experiment. See
[what has been tested](@/concepts/networking.md#what-has-been-tested).

You need the [Quick Start](@/quick-start/_index.md) and its asset
pack. It helps to know how
[Move a character](@/tutorials/move-a-sprite.md) reads player input.

This lesson adds a separate game beside the one you already have.
Keep `Course` and its launcher. You can still run your first game.

## The Plan

We need three programs.

```text
game 1 <----> lobby <----> game 2
          introductions

game 1 <-----------------> game 2
         playing together
```

The **lobby** is a little server. Both games know its address.

When both players arrive, the lobby gives each a job, called its
**side**. One game offers a connection. The other answers that
offer.

Each game makes a `Link` to the other. The links produce short
texts that describe the proposed connection, the answer, and
addresses to try. These texts are called **signals**.

The lobby passes the signals between the games. Once the links
connect, they carry the players' movements and waves themselves.

We will write all three programs in Rust. Its standard library has
what this lobby needs on Windows, macOS, and Linux. You already
have the compiler.

**This tutorial is for desktop.** The extra program that starts
the game and calls the lobby is for desktop too. You cannot put
these files on a phone or in a browser and play there as they
stand. The [platform notes](@/concepts/networking.md#what-each-platform-needs)
explain what changes.

You can also [try two players in a browser](@/examples/two-player-link.md).
That example runs both games on one page, which can introduce
them itself.

## Prepare The Folder

In `my-game` from the Quick Start, add `rge-net` to the
dependencies in `Cargo.toml`. Use the
[dependency lines in the networking guide](@/concepts/networking.md#add-the-crate).
Keep `anyhow` and the features you already have.

The package is called `rge-net`. Inside Rust code you write
`engine_net`.

Add this line to `[package]`, so that
`cargo run --features native` still starts your first game.

```toml
default-run = "my-game"
```

Here is where the new files go.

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

Create `src/bin` if it does not exist. Cargo makes a program out
of each `.rs` file directly inside it. You choose one with `--bin`.

The [complete files](#the-complete-game) are at the end of the
page. First we will look at what the pieces do.

## Give The Players A Meeting Place

The lobby waits at an address such as `127.0.0.1:7070`.

- `127.0.0.1` means this computer. Every computer can use it to
  talk to itself.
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

The first game gets `O` for offer. The second gets `A` for answer.
These letters belong to our lobby. They never go into a `Link`.

Why wait for both calls before sending the letters? A link has a
time limit for connecting. We don't want to spend it waiting for
someone to open the second window.

After the letters, the lobby copies bytes in both directions.
Each direction gets its own thread, so one can wait while the
other has something to send.

That is the whole server. It serves one pair of players.

## Bring The Signals To The Game

Waiting for a call is fine in a server. Waiting for the network
in a game's `frame` would freeze the picture and the controls.

We give the walking game a small interface to the lobby.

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

`Lobby` is a Rust trait we wrote for this game.

- `join` starts the work of calling the lobby.
- `next` takes one notice, or returns `None` straight away.
- `forward` hands a signal to the part that writes to the lobby.
  It returns `false` if it cannot take the signal.

`Sized` lets us return the lobby object itself from `join`.
`'static` lets the game keep it for as long as the game lives.
Our lobby object owns its handles to the two queues. It borrows
nothing from the function that made it.

A **queue** is a line of things waiting for their turn.

```text
game --> writing thread --> lobby
             signals

game <-- reading thread <-- lobby
       side, signals, or loss
```

The threads can wait for the network. The game uses `try_recv`
and `try_send`, which return immediately. Each queue has room
for 128 entries.

### Where does one signal end?

TCP gives us a stream of bytes. Two writes can arrive together,
and one write can arrive in pieces.

Our games put two bytes giving the length before each signal,
then exactly that many bytes of text.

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

`read_exact` waits for all the requested bytes or an error. That
is why it runs on the reading thread.

`from_be_bytes` reads a number with its most significant byte
first. For example, 300 is stored as `[1, 44]`, because
1 × 256 + 44 is 300. The writer uses `to_be_bytes` to agree on
that order.

`SIGNAL_LIMIT` is the largest signal the networking crate accepts.
We check the length before reserving memory. `String::from_utf8`
then checks that the bytes are text.

## Make One Link Per Player

The walking game starts with no link. It draws both characters
while it waits.

When the lobby assigns the sides, each game makes its link.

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

We give the offering player the top row, numbered 0. The answering
player gets row 1. In either game, `1 - self.row` is the other
player's row.

The link gives us **events**, things that happened since we last
asked. Every frame we call `link.poll()` until it returns `None`.

There are two directions to remember.

- `Event::Signal` goes out through `lobby.forward`.
- `Notice::Signal` comes in from the lobby and goes into
  `link.signal`.

Keep doing both after `Event::Connected`. The link can still
discover another way to reach the other player.

`Connected` enables the controls. `Event::Closed` ends play and
gives us a reason to show on screen.

The other two events carry the bytes we choose to send.

## Tell Your Friend Where You Are

Both games use a picture 640 pixels wide and 360 high. Here we
have room for two rows of characters and a line of text.

There is one difference from the movement lesson. Here `x` is
the left edge of a character. A picture 128 pixels wide can move
from 0 to `640 - 128`, or 512. Those are the positions the two
players send each other.

Both windows use the same keys.

| Key | What it does |
| --- | --- |
| Left and Right | Walk your character |
| Space | Wave to your friend |
| Enter | Ask for another round |
| X | Leave the match |

Each window reads its own player 1 buttons through `p1()`.
The row decides which character they move.

Suppose you tell your friend “three pixels right”. If that update
gets lost, your friend will always draw you three pixels behind.

Instead, say “I am at x = 218”. If that update gets lost, the
next one might say “I am at x = 221”. Your friend can put you
in the right place again.

A **datagram** is a small bundle of bytes that may get lost or
arrive late. We send one every frame, even when standing still.
That way a lost last movement will put itself right.

Our datagram takes ten bytes.

| Bytes | Meaning |
| --- | --- |
| 0 through 3 | Round number |
| 4 through 7 | Update number within the round |
| 8 and 9 | Horizontal position, rounded to a whole pixel |

We already agree on the rows, so we leave out the vertical
position.

<!-- BEGIN COMPILED: friends-place -->

```rust
fn place(round: u32, number: u32, x: f32) -> [u8; 10] {
    let [a, b, c, d] = round.to_le_bytes();
    let [e, f, g, h] = number.to_le_bytes();
    let [i, j] = (x.round() as u16).to_le_bytes();
    [a, b, c, d, e, f, g, h, i, j]
}
```
<!-- END COMPILED: friends-place -->

Here we put the least significant byte first. For example, 300 as
a `u16` becomes `[44, 1]`. The lobby's lengths and the game's
positions are separate formats.

`read_place` checks the length, round and position before using
an update. It also remembers which update arrived last.

If 52 arrives before 51, ignore 51. Ignore another copy of 52 too.

A `u32` eventually goes back to zero. `wrapping_sub` measures
the distance forward around that circle of numbers. Accept a
number only if it is ahead by less than half the circle. This
works as long as we never miss half the circle's worth of updates
between two we accept.

## Wave To Your Friend

A wave is different. We want it to arrive once, in order, while
the link lasts. We use a **message**.

We have two kinds of message. The bytes spelling `wave` mean
someone waved. The bytes spelling `again` mean someone wants
another round.

Here is how we tell them apart.

<!-- BEGIN COMPILED: friends-events -->

```rust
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
```
<!-- END COMPILED: friends-events -->

`b"wave"` is a sequence of bytes. Matching the whole sequence
also checks its length. This game ignores anything it does not
recognize.

What if the link cannot take our message yet?

<!-- BEGIN COMPILED: friends-wave -->

```rust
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
```
<!-- END COMPILED: friends-wave -->

We keep one waiting message and try again in a later frame.
Space twice while a wave is waiting still sends one wave.
Enter replaces a waiting wave with the request to play again.

A chat box would need room for several messages. See
[when a send is refused](@/concepts/networking.md#when-a-send-is-refused).

## Play Another Round

Press Enter in just one window. The other player can keep walking
or accept the invitation by pressing Enter too.

Each game remembers two things.

- `mine` means the link accepted my `again` message.
- `theirs` means I received my friend's `again` message.

As soon as both are true, `vote` makes a fresh `Round` with the
next number. It puts both characters back in the middle, clears
the wave count and starts counting updates from zero again.

We check after sending and after receiving. Either player can be
first. Once our request has gone out, we send no more waves until
the next round.

Messages arrive in order. A wave sent before `again` belongs to
the old round. A wave sent after it belongs to the new one.

Datagrams can overtake messages. That is why the position carries
a round number. Ignore an old round's position, and ignore a new
one that arrives before we are ready. Another position will come.

Both games keep the same link. The lobby has no work to do.

## Leave The Match

Press X. We stop accepting controls and call `finish` with five
seconds to let messages already taken by the link reach the other
end. We keep polling until `Closed`.

Leaving cancels a message still waiting in `pending`.

Closing the window instead can lose a last wave. Your friend
will usually see that you left. The desktop program can also
exit before the link gets word out. Then your friend may see
`the other player went silent` about ten seconds later.

For an important last message, see
[When it ends](@/concepts/networking.md#when-it-ends).
For another match after leaving, see
[A rematch](@/concepts/networking.md#a-rematch).

## Run It In Two Windows

Put the [complete code](#the-complete-game) below in your folder.

Open three terminals in `my-game`. These commands work in
PowerShell and in a terminal on macOS or Linux.

Start the lobby in the first terminal.

```sh
cargo run --features native --bin room
```

Wait for `Waiting for two players at 127.0.0.1:7070`.
The first build can take a while.

Start a game in the second terminal.

```sh
cargo run --features native --bin friends
```

The window says `Waiting for a friend`. Look at the **lobby's
terminal**. When it prints `One player is here`, the first call
has arrived.

Run the same command in the third terminal.

```sh
cargo run --features native --bin friends
```

The lobby should print `Both players are here`. Each window
should then say which player you are.

Put the windows side by side.

1. Click the first window. Hold Right. The top character should
   walk right in both windows.
2. Click the second window. Hold Left. The bottom character
   should walk left in both.
3. Press Space. Look at the wave count in the other window.
4. Press Enter. The characters should stay where they are.
5. Click the other window and press Enter. Both windows should
   show round 2 with the characters back in the middle.
6. Walk and wave again. The first wave of this round should
   count as one.
7. Press X. Leave both windows open until each shows why the
   link ended.

To try a fresh connection after leaving, close both windows
and start the lobby and the two games again.

### What the window can tell you

| Text | What to check |
| --- | --- |
| `Waiting for a friend` | The game is still calling the lobby or waiting to be paired. Look at the lobby's terminal to see who arrived. |
| `Cannot reach the lobby` | The call failed or the lobby connection ended before pairing. Check the address and start the lobby first. |
| `Connecting` | The lobby assigned a side. The links are introducing themselves. |
| `Lobby lost. Waiting for the link` | A signal could not be passed or the lobby connection ended. The link might already have enough information to connect. |
| `no connection in time (Signals)` | The link did not get the expected description in time. |
| `this game closed the link` | You asked to leave. |
| `the other player left` | The link heard that the other game left. |
| `the other player went silent` | The connection stopped making progress. The other program may have exited. |

A wrong address or a firewall can leave `Waiting for a friend`
on screen for a long time. Our call to `TcpStream::connect`
uses the system's time limit. The link's own timer has yet to
start.

If you close a waiting window, restart the lobby too. It still
counts that call. Once both games are connected, you can stop
the lobby without ending their link.

See [When it doesn't connect](@/concepts/network-trouble.md)
for the other reasons and what to check.

## Try Two Computers In One Home

**This has not been tried on two computers.**

Use a private home network you trust. Our lobby has no passwords
and sends its traffic in plain view. Anyone who can reach it
could take a place. Do not put it on a public server or open
a port on your router for it.

1. Put `Cargo.toml`, `Cargo.lock`, `src` and `assets` on both
   computers. Leave out `target`. Install the
   [desktop tools](@/quick-start/_index.md#install-the-tools)
   on both.
2. Find the first computer's IPv4 address for Wi-Fi or Ethernet.
   On Windows run `ipconfig`. On macOS look under Network in
   System Settings. On Linux run `ip -4 address`.
3. Replace `192.168.1.23` with that address in all three calls
   below.

On the first computer, start the lobby.

```sh
cargo run --features native --bin room -- 192.168.1.23:7070
```

On that computer, start one player in another terminal.

```sh
cargo run --features native --bin friends -- 192.168.1.23:7070
```

On the second computer, start the other player.

```sh
cargo run --features native --bin friends -- 192.168.1.23:7070
```

Everything after `--` goes to the program. The lobby listens on
that address. Both games call it.

Check the lobby's printed lines first. If only one player arrives,
check the address, the firewall and whether your Wi-Fi lets devices
talk to each other. If both arrive, the games also need permission
to exchange their own network packets.

## A Friend In Another City

The little lobby has served its purpose. For a friend in another
home, start with the
[Internet checklist](@/concepts/network-internet.md).
It explains what you need to provide, which servers can help, and
how to estimate the cost.

There is another question even on one computer. Put a coin
between the characters. If both players reach it together, who
gets the point?

[Keeping two games in step](@/advanced/networked-games.md)
starts there.

## The Complete Game

### One line in src/lib.rs

Add this line at the top level of your existing `src/lib.rs`,
after any `//!` comments or `#![...]` attributes.

<!-- BEGIN COMPILED: friends-module -->

```rust
pub mod friends;
```
<!-- END COMPILED: friends-module -->

Keep your existing game and its `engine::run!` line.

### src/bin/room.rs

`pass` copies one direction until the connection ends. Shutting
down both sockets wakes the other direction so the lobby can exit.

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

This is the desktop launcher and the part that talks to the lobby.
`try_clone` gives the reader and writer handles to the same TCP
connection. If the writer fails, shutting down the socket also
wakes the reader.

The last line starts `Walk` with this implementation of `Lobby`.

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

`Walk` keeps the things that last for the whole match. `Round`
keeps the things we want to start over when both players agree.

`new` creates the pictures and the line of text once. `frame`
reads notices and events, handles the controls and moves the
pictures. We can start a round without loading the pictures again.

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
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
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

fn place(round: u32, number: u32, x: f32) -> [u8; 10] {
    let [a, b, c, d] = round.to_le_bytes();
    let [e, f, g, h] = number.to_le_bytes();
    let [i, j] = (x.round() as u16).to_le_bytes();
    [a, b, c, d, e, f, g, h, i, j]
}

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
```
<!-- END COMPILED: friends-game -->

[Run it in two windows](#run-it-in-two-windows) when the files are
in place.
