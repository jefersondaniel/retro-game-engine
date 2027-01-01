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

The crate is in **beta**: its API can still change. It gives you the connection and
nothing else: how your game keeps both players in step, and how players find each other,
is up to you.

Add it beside the engine, in the version of your `rge-engine`:

<!-- x-release-please-start-version -->
```toml
[dependencies]
rge-net = "0.14.0"
```
<!-- x-release-please-end -->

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

That it was taken does not mean the other player has it: the link can end first. When
your game has to know, for example that the result of a match arrived, let the other
game answer.

## Leaving

When a player leaves, end the link with `finish`:

```rust
link.finish(Duration::from_secs(5));
```

It ends once the other game has every message you sent, and after the time you give at the
latest. It ends sooner if the other game ends the link first or goes silent. Keep polling
the link until `Event::Closed` comes, and only then let go of it or end your program.

The other game gets your last messages and then `PeerLeft`, which ends the link there at
once. A message it sent just before may not reach you. `PeerLeft` alone doesn't prove that
nothing is missing: your time may have run out first.

If both games have something left to say, for example the result when a match ends, **wait
for the other game's last message before you call `finish`**. Both games then have
everything, whoever finishes first. Calling `finish` in the same frame is not enough: on a
fast connection your goodbye can arrive before the other game makes its own call. Only when
both have called it before the other's goodbye arrives does each side wait for the other.

Five seconds leave time to send lost packets again. Usually it takes a fraction of a
second.

`Event::Closed` doesn't say whether your last message arrived. If your game has to know,
wait for the other game's answer before you call `finish`.

`close` ends the link at once, and so does dropping it. Messages that wait are lost. Let
your program run for another tenth of a second then, or the other player waits until the
link counts as silent.

## Good Datagrams

Put a counter in your datagrams so that an old one does not replace a newer one.
Since any of them can get lost, let each one say everything: where the player
*is*, not how far they moved, or the last several frames of buttons.

**Never trust the bytes.** They come from someone else's computer. Check the
length and every number before you use them.

## When It Ends

A link ends once, with `Event::Closed` and a reason you can show. That happens when
a player leaves, when nothing is heard for ten seconds, or when no connection is
made in thirty. It does not repair itself: make a new `Link` and introduce the
players again. Wait for `Event::Closed` before you do: a relay may allow each player only
one address, and a native link has given its own back by then. In a browser, the browser
decides when that happens. Phones and consoles that go to sleep lose their link.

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

`link.path()` tells whether a connected link goes directly or through the relay. The
answer comes a few frames after you first ask.

## What Each Platform Needs

- **Android:** `permissions = ["android.permission.INTERNET"]` in
  `[package.metadata.rge.android]`. Without it nothing connects.
- **iOS:** `local-network = "Connects to the other player's game."` in
  `[package.metadata.rge.ios]`. iOS shows the text when it asks the player.
- **Browser:** nothing. A page in the background is slowed down by the browser, so the
  link may end.
- **PlayStation Vita:** experimental, and only tried in an emulator. Look up your
  lobby's address with `engine_net::look_up_name`, on a thread of your own, and not with
  the standard library: a link may be looking up a name at the same time, and the
  console mixes up the two results.

The [Two-Player Link](@/examples/two-player-link.md) example shows two games side by
side and hands over the signals itself, so you can try all this without a server.
