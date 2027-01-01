+++
title = "Playing Over The Internet"
weight = 176
+++

Your game works in two windows. A friend in another city wants
to join. What do you have to put on the Internet?

**Networking is in beta.** A match between two homes and a real
relay have not been tried. Even two computers in one home are
still untried. See
[what has been tested](@/concepts/networking.md#what-has-been-tested).

## A Checklist For Two Homes

1. **Give the players a meeting place.** Run or use a trusted
   [lobby](#a-lobby-for-friends) that both games can reach.
   Give friends a private way to join the same room.
2. **Protect the introduction.** Encrypt the lobby connection
   and check who gets the other player's signals.
3. **Get help finding a route.** Arrange a STUN service to find
   public addresses and a TURN service to carry packets when
   a direct route fails.
4. **Decide who may see an address.** If the players must not
   learn each other's addresses, require a relay on both sides
   before connecting.
5. **Give both games their settings.** Supply the server addresses
   and temporary relay logins before making the links.
6. **Try real networks.** Check the route, try a match that
   requires a relay, and measure how much traffic it uses.

`rge-net` finds and tries routes, encrypts game traffic and
carries bytes. It supplies no Internet lobby or hosted servers.
Your game has to connect to the lobby and decide
[how to keep the games in step](@/advanced/networked-games.md).

You can run the services yourself or use a provider. A separate
server that decides the rules of the game is optional.

## A Lobby For Friends

The [tutorial lobby](@/tutorials/play-with-a-friend.md)
takes the next two callers. On the Internet they could be anybody.

Here is one way to introduce friends.

1. One player asks for a room. The lobby makes a hard-to-guess
   invitation that expires.
2. The friend presents the invitation. The lobby checks it
   and closes the room to further players.
3. The lobby gives each game a side and both games the same
   fresh match identifier. It passes each signal to the other
   game in that match.
4. When the introduction is over, discard any signals still
   waiting for that match. A fresh introduction gets a new
   identifier.

Keep the connection available long enough to pass late signals.
Never give a new link signals from an old introduction. An
answering link learns which connection it belongs to from its
first offer.

Set limits on rooms, waiting time, the size and number of signals
and how often a player can send them. See the
[link's own limits](@/concepts/network-trouble.md#limits-and-timers).
Give a lobby call a time limit of its own and a way to cancel it.

Use **TLS**, the encryption behind HTTPS. A secure WebSocket,
whose address starts with `wss://`, is one way to carry signals
both ways. It works in a browser too. Your game supplies the
connection.

Why protect the introduction when game packets are encrypted?
WebRTC checks that it reached the other end described in the
signals. Someone who can replace those signals can introduce
their own program in your friend's place.

## Why A Home Address Does Not Work

Both players could have a computer called `192.168.1.23`.
Sending a packet there would mean sending it to a computer in
your own home.

Many home routers share one public Internet address between
several devices. As a packet leaves, the router replaces its
local address and port with a public address and port. It
remembers where to send the reply.

This is called **network address translation**, or **NAT**.

Learning the public address helps. The router might still
refuse packets from the other player.

### STUN finds an address

A **STUN server** answers a small question. At which address
and port did it see my packet arrive?

The link can offer that address to the other game as another
route to try.

```text
you ----> STUN server
you <---- "I saw you here"
```

The server does not have to carry the game.

### TURN carries packets

A **TURN server**, also called a **relay**, gives a player an
address at the server. Packets sent to that address can go
through the server to the player.

```text
you <----> relay <----> friend
       during the game
```

This can work even when the routers will not let the players
reach each other directly.

The process of finding and trying routes is called **ICE**.
The link does that work.

`Routes::All` is the default. It allows direct routes and a
relay. The link can prepare a relay route even if the game
eventually plays directly.

For more about how the pieces fit together, see
[WebRTC connectivity on MDN](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Connectivity).

## Who Can See My Address?

With direct routes enabled, players can learn each other's
network addresses during the introduction, even if they eventually
play through a relay.

On desktop, these can include private addresses from other
networks the computer is connected to, such as a work VPN. The
game can offer several addresses, including ones it never uses
for play.

A public Internet address can give someone an idea of your
Internet provider and roughly where you connect from. The
location can be wrong. Several people can share an address,
and an address can change. It does not reliably identify a
person or give their street address.

A player could also use an address to send unwanted traffic
to your connection.

If players must not receive each other's addresses through the
link, set `Routes::RelayOnly` on **both games before making
either link**. This requires a working relay.

Choosing a relay after sharing an address cannot take it back.

The lobby and relay still see the addresses used to connect to
them. Use services you trust. Make sure your own lobby messages
and game data do not give those addresses to the other player.

## Give The Link Its Servers

Get the addresses and relay login from your service. Use the
[networking crate](@/concepts/networking.md#add-the-crate)
beside the engine.

Here is a helper for making the settings.

If you are following the walking game tutorial, put this code in
a new file called `src/internet.rs`. Add `pub mod internet;` to
`src/lib.rs`. In `src/friends.rs`, call the helper as
`crate::internet::internet_config(...)`. Keep the imports already
there.

<!-- BEGIN COMPILED: internet-config -->

```rust
use engine_net::{LinkConfig, Routes, Server, Side};

pub fn internet_config(
    side: Side,
    stun: &str,
    turn: &str,
    username: &str,
    password: &str,
    routes: Routes,
) -> LinkConfig {
    let mut config = LinkConfig::new(side);
    config.servers = vec![Server::stun(stun), Server::turn(turn, username, password)];
    config.routes = routes;
    config
}
```
<!-- END COMPILED: internet-config -->

Call it in both games when the lobby has assigned their sides.
Give each its own side and relay login. Pass the returned
`LinkConfig` to `Link::new`.

In the walking game, this is where `Notice::Paired` currently
uses `LinkConfig::new(side)`. You would also have to bring the
settings from your lobby to the game.

### How to write the addresses

These are examples of the spelling. Replace the names with
those of your servers.

| Address | Meaning |
| --- | --- |
| `stun:stun.example.org:3478` | Ask for the address others see. |
| `turn:turn.example.org:3478` | Reach a relay over UDP. |
| `turn:turn.example.org:3478?transport=tcp` | Reach a relay over TCP, in browsers only. |
| `turns:turn.example.org:5349` | Reach a relay over an encrypted connection, in browsers only. |

Leave out the `//` you would write in a web address. Pass the
login separately. Put brackets around an IPv6 address, as in
`turn:[2001:db8::1]:3478`.

Outside the browser, the link can contact a relay over IPv6, but
the relay must be able to give the player an IPv4 address. Check
this with your provider.

The ordinary port is 3478 when omitted. A secure address
defaults to 5349.

**UDP** sends individual packets. **TCP** carries a stream of
bytes in order.

Outside the browser the link uses UDP. It skips the browser-only
addresses above. Include a `turn:` address over UDP for those
players. A network that blocks UDP can prevent them from playing
even with a relay.

A link takes up to eight servers, excluding the ones only
browsers can use. An address it cannot read ends the link with
`CloseReason::Failed`. A browser can also refuse a setting.

### Relay passwords

A relay that anybody can use can run up a bill.

Keep the service's long-lived secret on a server you control.
Give each authorized player a short-lived relay username and
password when they join a match.

Choose a lifetime that covers the match and suits the service's
renewal rules. Check what happens to a long match.

Anything you put in the game can be read by a player. A
permanent password inside the program is a password you have
given away.

## What Will It Cost?

| Job | What to budget for |
| --- | --- |
| Lobby | Hosting, availability and a little traffic for each introduction |
| STUN | Small requests and replies, sometimes included with a relay service |
| TURN | A running relay and the traffic it carries during play |
| A separate game server, if you choose one | Computing time and traffic for running the rules |

You can estimate the relay traffic before asking for a price.

Suppose each player sends 100 bytes 30 times a second. Together
they send 6,000 bytes a second.

For an hour of play through one relay, counting just game data:

| Traffic | Calculation | Amount |
| --- | --- | --- |
| Into the relay | 2 × 100 × 30 × 3,600 | 21.6 MB |
| Out of the relay | The same data forwarded | 21.6 MB |
| Both directions added | 21.6 + 21.6 | 43.2 MB |

Here a megabyte is one million bytes.

Ask what the provider counts. Some prices cover outgoing traffic.
Others count both directions. Check the included allowance, any
fixed fee and how much extra traffic costs.

Multiply by the hours of play that actually use the relay.
Measure real matches before choosing a plan. Packet headers,
repeated messages, the connection's own traffic and the route
through the relays can change the bill.

One successful direct match tells you little about how many
other pairs will need a relay.

## Which Route Did We Get?

Call `link.path()` while connected.

| Answer | Meaning |
| --- | --- |
| `None` | The route is unknown or the host cannot tell. |
| `Some(Path::Direct)` | The last known route goes directly between the games. |
| `Some(Path::Relayed)` | The route uses a relay at either end. |

The call asks for an update and returns the last answer
available. Ask again in a later frame.

The answer can change. Packets from a relay can arrive before
the signal that identifies its address.

Try a fresh match with `Routes::RelayOnly` on both games to
exercise a route that requires the relay. If it fails, use the
[Internet connection checklist](@/concepts/network-trouble.md#it-works-in-one-home-but-not-between-homes).
