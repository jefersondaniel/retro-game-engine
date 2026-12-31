+++
title = "Playing Over A Network"
weight = 175
+++

`rge-net` connects two players' games with WebRTC. The same code runs on
desktop, phones, in the browser and, as an experiment, on the PlayStation
Vita, and any of them can play with any other.

So far it was tested on one computer: Linux programs, Chrome, Firefox and the Vita
emulator. It was **not yet tried** between two computers, over the Internet, on
phones, in Safari or on a console.

It is **new and not on crates.io yet**. It gives you the connection and nothing
else: how your game keeps both players in step, and how players find each other,
is up to you.

Add it from the repository, at the same revision as the engine:

```toml
[dependencies]
rge-engine = { git = "https://github.com/jefersondaniel/retro-game-engine" }
rge-net = { git = "https://github.com/jefersondaniel/retro-game-engine" }
```

## Introducing The Players

Two games cannot find each other by themselves. Each first produces a few short
texts, called **signals**, that say how it can be reached, and the other game
needs them. Your game brings them over, usually through a small web server where
players meet: a lobby. After that the games talk directly.

One game takes `Side::Offer` and the other `Side::Answer`. The lobby decides, for
example by who came first.

```rust
use engine_net::{Event, Link, LinkConfig, Side};

let mut link = Link::new(LinkConfig::new(Side::Offer));
```

Then, in every frame:

```rust
// What the lobby brought from the other player.
while let Some(text) = lobby.next_signal() {
    link.signal(&text);
}
while let Some(event) = link.poll() {
    match event {
        Event::Signal(text) => lobby.send_signal(text),
        Event::Connected => start_match(),
        Event::Message(bytes) => handle_message(&bytes),
        Event::Datagram(bytes) => handle_datagram(&bytes),
        Event::Closed(reason) => show_menu(&reason.to_string()),
    }
}
```

Nothing here waits for the network, so it never holds up a frame.

## Messages And Datagrams

| | Messages | Datagrams |
|---|---|---|
| Send with | `send_message` | `send_datagram` |
| Arrives | in order, none missing, while the link lasts | usually, and in any order |
| When a packet gets lost | later ones wait for it | nothing waits |
| Largest | 16 KiB | 1,150 bytes |
| Good for | chat, the chosen character, "ready" | places, pressed buttons |

`send_message` can refuse: with `SendError::NotConnected` before the link is up, and with
`SendError::Full` while too many wait to be sent. Keep the message and try again in the
next frame.

That it was taken does not mean the other player has it: the link can end first, and
closing it does not wait for messages. When your game has to know, for example that the
result of a match arrived, let the other game answer, and close after the answer.

When a player quits, close the link and let your game run for another tenth of a second.
A program that ends at once may not get its goodbye out, and the other player then waits
until the link counts as silent.

Put a counter in your datagrams so that an old one does not replace a newer one.
Since any of them can get lost, let each one say everything: where the player
*is*, not how far they moved, or the last several frames of buttons.

**Never trust the bytes.** They come from someone else's computer. Check the
length and every number before you use them.

## When It Ends

A link ends once, with `Event::Closed` and a reason you can show. That happens when
a player leaves, when nothing is heard for ten seconds, or when no connection is
made in thirty. It does not repair itself: make a new `Link` and introduce the
players again. Phones and consoles that go to sleep lose their link.

## Players In Different Homes

Without more settings, a link finds players in the **same network**. For players
anywhere else, name two kinds of server:

```rust
use engine_net::Server;

let mut config = LinkConfig::new(Side::Offer);
config.servers = vec![
    Server::stun("stun:stun.example.org"),
    Server::turn("turn:turn.example.org", "name", "password"),
];
```

- A **STUN** server tells each game its public address. That is enough for many
  homes, and there are free ones.
- A **TURN** server, or relay, passes on the packets of players whose routers do not
  let them meet directly. You run or rent one, and pay for what goes through it.

Give out passwords that expire, from your lobby. One inside the game can be read by
anyone who has the game.

Players who connect directly learn each other's Internet address. With
`config.routes = Routes::RelayOnly` everything goes through the relay, and they do not.

## What Each Platform Needs

- **Android:** `permissions = ["android.permission.INTERNET"]` in
  `[package.metadata.rge.android]`. Without it nothing connects.
- **iOS:** `local-network = "Connects to the other player's game."` in
  `[package.metadata.rge.ios]`. iOS shows the text when it asks the player.
- **Browser:** nothing. A page in the background is slowed down by the browser, so the
  link may end.
- **PlayStation Vita:** experimental, and only tried in an emulator.

The [Two-Player Link](@/examples/two-player-link.md) example shows two games side by
side and hands over the signals itself, so you can try all this without a server.
