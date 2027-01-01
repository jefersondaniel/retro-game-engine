+++
title = "Playing Over A Network"
weight = 175
+++

Two people have the same game. One presses a button. How does the
other person's game find out?

`rge-net` gives each game a **link** to the other. Either game can
send bytes over it. You decide what the bytes mean.

The link uses **WebRTC**, a way for two programs to find a route
between them and exchange encrypted data. Web browsers have it built
in. On other platforms the crate does that work.

You still have three jobs.

- Introduce the two players.
- Decide what to send and how to keep the games in step.
- Decide what happens when one player leaves or the connection fails.

If you want to start with a working program, follow
[Play with a friend](@/tutorials/play-with-a-friend.md).
To try a link without setting up a server,
[open two games side by side](@/examples/two-player-link.md).

## What Has Been Tested

**`rge-net` is in beta. Its API can still change.**

So far, the link has been tried on one computer, with Linux programs,
Chrome, Firefox, and the Vita3K emulator.

The following have **not been tried**:

- two separate computers, even in one home,
- a connection over the Internet between two homes,
- Android or iOS phones,
- Safari,
- a real relay on a network,
- a real console.

There are also tests that imitate routers, a relay, delays, lost
packets, and packets arriving in another order. They cannot tell you
what your friend's router, phone, browser, or relay service will do.

## Add The Crate

Use the same version for the engine and its networking crate. In the
`[dependencies]` section of your game's `Cargo.toml`, keep the other
dependencies you already have and use these two lines.

<!-- x-release-please-start-version -->
```toml
[dependencies]
engine = { package = "rge-engine", version = "0.14.0" }
rge-net = "0.14.0"
```
<!-- x-release-please-end -->

Cargo gets them from crates.io. The name you use in Rust is
`engine_net`.

One `Link` connects you to **one** other player. There is no room
service, list of online friends, game server, or account system in
the crate.

## Introducing The Players

Suppose a friend sends you a room code. You type it into the game.

The game needs somewhere to take that code. Usually this is a small
server you run, called a **lobby**. Both games know its address.
The lobby knows who is allowed into each room.

The lobby introduces the games. The link carries the play.

```text
Introducing the players: signals
  you <---> lobby <---> friend

Playing on a direct route
  you <---------------> friend

Playing through a relay
  you <---> relay <---> friend
```

The lobby and the relay have different jobs. A lobby can introduce
two people without being able to carry a single packet of their
game. A relay can carry their packets without knowing which room
they wanted.

### What the lobby carries

A **signal** is a text made by a link for the link at the other end.
Some signals describe the connection. Others give addresses the
other game can try.

You do not have to read or edit the text. Deliver each signal whole,
to the other player in this match. Keep the order in which you get
them.

The usual sequence is:

1. Both players join the same room.
2. The lobby assigns `Side::Offer` to one and `Side::Answer` to the
   other. Which player offers has no effect on who controls the
   game or decides the score.
3. Each game calls `Link::new(LinkConfig::new(side))` once and
   keeps the link.
4. The offering link makes the first description. The answering
   link uses it to make its answer. Both can produce further signals
   as they find routes.
5. Each link opens two ways to send data and exchanges a small
   greeting with the other. When both are open and the other
   greeting is in, it gives its game `Event::Connected`.

The greeting checks the link's own protocol version and the
connection number. Two editions of **your game** can still disagree
on the meaning of a button or a message. Check your game's version
too, in the lobby or in a first message.

Make the link once **both players are there**. It has 30 seconds to
connect, counted from the moment you make it.

### What to do each frame

| What you get | What to do |
| --- | --- |
| A signal from the lobby | Give it to `link.signal(&text)`. |
| `Event::Signal(text)` | Send the whole text through the lobby to the other game. |
| `Event::Connected` | Enable sends. Start any exchange your game needs before play. |
| `Event::Message(bytes)` | Check and handle the next ordered message. |
| `Event::Datagram(bytes)` | Check the data and decide whether it is still useful. |
| `Event::Closed(reason)` | Stop using the link. Show the reason and offer a way back. |
| `link.poll()` returns `None` | There is nothing more for now. Continue the frame. |

Call `link.poll()` repeatedly in every frame until it returns
`None`. Keep taking signals in both directions even after
`Connected`. A late signal can tell the link about a relay it has
already heard from.

These calls never wait for the network. Your lobby code needs the
same care. A blocking read from a server in `frame` freezes your game.

[The tutorial's event loop](@/tutorials/play-with-a-friend.md#make-one-link-per-player)
shows both directions together.

### What a real lobby needs

The tutorial lobby lets the next two callers play together. On the
Internet, those callers could be anybody.

For a game between friends, a small lobby could work like this:

1. One player creates a room. The lobby makes a hard-to-guess
   invitation that expires.
2. The second player presents the invitation. The lobby checks it
   and closes the room to further players.
3. The lobby gives each player a side and a fresh match identifier.
   It forwards each signal to the other player of that match, and
   never back to the one who sent it.
4. It forgets the room and any waiting signals when the match ends.
   A rematch gets a new identifier.

Keep players from creating unlimited rooms or sending unlimited
texts. Limit the size of each signal, the number waiting, and how
often a player may send them. Give empty rooms and half-finished
introductions a time limit. Your game also has to tell the player
when the lobby itself cannot be reached. A link that was never made
cannot report that.

Use **TLS**, the encryption behind HTTPS, for the connection to the
lobby. A secure WebSocket, whose address starts with `wss://`, is
one way to carry signals in both directions, and it works in a
browser too. Your game supplies that connection.

Why protect the introduction when the game packets are encrypted?
WebRTC checks that you connected to the other end described in the
signals. Someone who can replace those signals can introduce their
own program in your friend's place.

Never send the signals of an old match into a new link. A link
can recognize many signals that belong elsewhere, but the answering
side learns which connection it belongs to from its first offer.
An old offer can make it wait for someone who is gone.

## Messages And Datagrams

Think about what should happen if the network loses one update.

If the next update makes the missing one unnecessary, use a
datagram. If the next update would make no sense without it, use a
message.

| | Message | Datagram |
| --- | --- | --- |
| Send | `send_message` | `send_datagram` |
| Receive | `Event::Message` | `Event::Datagram` |
| Order | In the order sent | May arrive in another order |
| Lost on the way | Sent again while the link lasts | No retry by the link |
| When too many wait to leave | A send can be refused | Older waiting datagrams make room |
| Size | 0 to 16,384 bytes | 1 to 1,150 bytes |
| Good for | A choice, a chat line, a ready signal | A position, an aim direction, recent inputs |

The size limits are `MESSAGE_LIMIT` and `DATAGRAM_LIMIT`. They
count the bytes you give the link.

Messages arrive in order, so a lost message can hold up later
messages. Datagrams can pass one another. Both use the same
connection, though. Sending a large amount of data can slow down
both kinds.

There is no order between the two kinds. If you send a message
that starts a round and then a datagram for that round, the
datagram can arrive first. A datagram can even reach the other
link before it is connected and be discarded.

Give each round a number so that a position from the last round
cannot move a player in the next one.

### What a successful send means

`Ok(())` means the link took the bytes. It does not tell you that they
reached the other game. The link can end with messages still on their
way.

If you must know that an action happened, give it a number and ask
the other game to answer with that number. For example, the other
game can reply that it has saved the result of round 4.

### When a send is refused

Both send functions return `Result<(), SendError>`. A refusal leaves
the decision with your game.

| `SendError` | What happened | What to do and what to show |
| --- | --- | --- |
| `NotConnected` | The link has yet to connect. | Keep an important message for later. Skip an old position. Show “Connecting”. |
| `Full` | Too many messages are waiting to leave. Datagrams never get this. | Keep the refused message at the front of your list, and put a limit on that list. Try again in a later frame. If this continues, send less and show “Waiting for the connection”. |
| `TooLarge { size, limit }` | You supplied more than `limit` bytes. | Fix the format or send less. Retrying the same bytes cannot help. For a user-entered message, show “Message too long”. |
| `Empty` | You tried to send a datagram of zero bytes. | Fix the code that built it. No player action is needed. Empty messages are allowed. |
| `Closed` | The link has ended or you asked it to finish. | Stop sending. Keep polling for the final reason if you have yet to read it. |

A send can be refused even in the frame where you read `Connected`.
The link may have ended while the event waited for your game.

`SendError`, `CloseReason`, and `Stage` can gain new variants. When
matching them in Rust, include a last arm for a case you do not
know yet.

## Designing A Datagram

Start on paper. Write what each byte means, which player is allowed
to send it, and when the receiver can throw it away.

For a character that only walks left and right, the
[tutorial's six bytes](@/tutorials/play-with-a-friend.md#tell-your-friend-where-you-are)
are enough. For a larger game you might send a round number, an
update number, a position, and a direction.

A few rules make a large difference.

- **Send a whole useful update.** A position is useful even when
  three earlier positions are missing.
- **Number updates.** Discard an older position that arrives after
  a newer one. Decide how your counter goes back to zero.
- **Keep sending while still.** Otherwise a lost last movement can
  leave the other player walking forever.
- **Give inputs step numbers.** If every step matters, include
  several recent steps in each datagram. You may still need to
  recover a missing step. An old packet can contain an input that
  you have never seen.
- **Agree on the bytes.** Choose the sizes and byte order of your
  numbers. Two computers can use different layouts for a Rust
  struct. Encode the fields you mean to send.
- **Check everything before using it.** Check lengths, allowed
  values, positions, and which player owns the object. For floating
  point numbers, check `is_finite()` too. Reject a count that would
  make you reserve an unreasonable amount of memory.

Even a well-formed position can be a lie. If a player is only
allowed to walk, a jump across the whole level in one step needs
an explanation. Your game's rules decide whether to accept it.

For a shared world, read
[Keeping two games in step](@/advanced/networked-games.md)
before choosing what goes in every packet.

## Players In Different Homes

The default `LinkConfig` has no servers. It can try addresses on
the local network and addresses that are already reachable from
the other player.

That is useful in one home. In two homes, there is often a router
between each game and the Internet.

### Why the home address does not work

Imagine both players have a computer called `192.168.1.23` on
their own network. Neither can reach the other by sending to that
address. It refers to a computer in their own home.

Many routers share one public Internet address between several
devices. As a packet leaves the house, the router replaces its
local address and port with a public address and port. It remembers
where to send the reply.

This is called **network address translation**, or **NAT**.

Finding out the public address helps. It does not mean the router
will accept a packet from the other player.

### Two kinds of help

A **STUN server** answers a small question. At which address and
port did it see my packet arrive? The game can offer that address
to the other player as another route to try.

A **TURN server**, also called a **relay**, gives a player an
address at the server. Packets sent to that address can go through
the server to the player. This can work when the two routers will
not let the players reach each other directly.

```text
STUN  you ----> server
      you <---- "I saw you at
                 this address"

TURN  you <--> relay <--> friend
      during the whole game
```

With `Routes::All`, the default, the link can try direct routes
and use a relay when needed. Giving it a relay address lets it
prepare that route even if the match eventually goes directly.

The process of finding and trying these routes is called **ICE**.
The link does that work.

### Give the link its servers

Get the server addresses and relay login from your service. Give
them to the game before it creates the link.

Here is a complete helper for building the settings. Call it on
each side with that player's own side and login. Pass its result
to `Link::new`.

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

The addresses have their own spelling. These illustrate the format
only. Replace the names with those of your servers.

| Address | Meaning |
| --- | --- |
| `stun:stun.example.org:3478` | Ask for the address others see. |
| `turn:turn.example.org:3478` | Use a relay over UDP. |
| `turn:turn.example.org:3478?transport=tcp` | Reach the relay over TCP, in browsers only. |
| `turns:turn.example.org:5349` | Reach a relay over an encrypted connection, in browsers only. |

Leave out the `//` you would write in a web address. Pass the login
separately. Put brackets around an IPv6 address, as in
`turn:[2001:db8::1]:3478`.

The ordinary port is 3478 when omitted. A secure address defaults
to 5349.

Outside the browser the link uses only **UDP**, a way to send
individual packets. It skips the addresses marked “in browsers only”,
so always include a `turn:` address over UDP. On a network that blocks
UDP, such a game cannot connect, even with a relay.

A link takes up to eight servers, not counting those that only browsers
use. An address it cannot read ends the link with
`CloseReason::Failed`, and so does a server setting that the browser
refuses.

For more about the three jobs, see
[WebRTC connectivity on MDN](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Connectivity).

### Which servers do I have to run?

| Job | What you need | What costs money |
| --- | --- | --- |
| Introduce the players | A trusted way to exchange signals. A lobby is the usual choice. | Hosting and keeping the service available. It carries little data per introduction. |
| Find public addresses | A STUN service. A provider may offer this alongside TURN. | Small requests and replies. Check the provider's terms and limits. |
| Reach players who cannot connect directly | A TURN service you operate or rent. | Keeping the relay available and carrying traffic for the duration of relayed games. |
| Decide what happens in the game | The two games can do this themselves. A game can also have its own trusted server for the rules. | A separate game server costs computing time and traffic if you choose to run one. |

On your home network the lobby is enough. For Internet play, plan for
TURN. A successful match between two friends does not tell you how many
other pairs will need it.

You can estimate the traffic before choosing a service. Suppose
each player sends 100 bytes 30 times a second. Together they send
6,000 bytes a second, or 21.6 MB in an hour. A relay that forwards
all those packets takes in about 21.6 MB of game data and sends
about 21.6 MB out.

The actual traffic is higher. Packets have headers, messages can be
sent again, and the connection has traffic of its own. Providers
also differ in which directions they charge for. Measure real
matches before setting a price.

### Relay passwords

A relay that anyone can use can run up a bill.

Keep the service's long-lived secret on a server you control.
Have the lobby give each authorized player a short-lived relay
username and password when they enter a match. Choose a lifetime
that suits the match and your relay service's renewal rules.

Anything delivered to the game can be read by the player.
A permanent password inside the program is a permanent password
you have given away.

### Who can see my address?

With direct routes enabled, the players can learn each other's
network addresses during the introduction or while playing.
Choosing a relay for the final route does not undo an address
already shared in a signal.

If the other player must never receive your own addresses through
the link, use `Routes::RelayOnly` **before** making the link.

Set it on both games to protect both players. That setting requires
a working relay. The link will fail if it cannot get one.

The relay and the lobby still see the address you connect from. Use
services you trust, and make sure your own lobby messages do not pass
those addresses on to the other player.

### Which route did we get?

Call `link.path()` while connected. It returns an `Option<Path>`.

| Answer | Meaning |
| --- | --- |
| `None` | There is no answer yet, or the host cannot tell. |
| `Some(Path::Direct)` | The last known route goes directly between the players. |
| `Some(Path::Relayed)` | The route uses a relay at either end. |

A call asks for an update and returns the last answer available.
Ask again in a later frame. In a status display, “Checking route”
is a useful first value.

The answer can change. A link can hear from a relay before it gets the
signal saying that the address belongs to a relay.

## Ending A Match

A player presses Leave. Do you need anything else from the other
game?

### When you have nothing left to say

`link.close()` ends the link at once. Messages waiting to leave can
be lost. Dropping the link does the same.

If your program is about to exit, keep the link and poll it until
`Event::Closed`. By then the link has sent word of it. A program that
stops sooner can leave the other player waiting until the link counts
as silent.

### When you have a last message to send

First get the link to accept the message. One that it refused with
`SendError::Full` is still yours to send.

Then call `link.finish(Duration::from_secs(5))`, with
`Duration` from `std::time`. Five seconds is an example of how
long your game is willing to wait. Usually it takes a fraction of
a second.

- Stop sending. Further sends are refused.
- Keep the link alive and keep polling it.
- Handle any messages that still arrive.
- Show “Leaving” until `Event::Closed`.

`finish` sends a goodbye after your last message. Messages arrive in
order, so a link that gets the goodbye has everything before it. The
other game gets those messages and then `CloseReason::PeerLeft`.

It does not always get that far. The time you gave can run out. The
other link can end first or go silent. Calling `finish` before the
connection is up ends the link at once.

Your game gets `CloseReason::Closed` in all these cases, unless the
link had already ended for another reason. The other game can get
`PeerLeft` even when a message was lost.

**Neither reason is a receipt for your last message.**

### When both players have a result to send

Imagine each game has to send its final score.

1. Send your score with the round number.
2. Keep polling. Wait for the other game's score for that round.
3. Then call `finish` and keep polling until `Closed`.

Put a time limit on step 2. A player can disappear. Show “Result
unconfirmed” if the match ends without the answer you needed.

Why wait before calling `finish`? A game that receives a goodbye
while it is still playing ends its link at once. Its own last message
may still be on the way. Calling `finish` in the same frame on both
computers does not help, because one goodbye can arrive before the
other game makes its call.

### A rematch

If the connection is still good and both players want another
round, you can keep the link. Exchange a new round number, reset
the game, and agree when to start. Ignore packets belonging to
the old round.

Once a link ends, it cannot be opened again.

1. Wait for `Event::Closed` on the old link.
2. Clear waiting messages, signals, and any history belonging to it.
3. Have the lobby start a fresh introduction.
4. Make a new `Link` and wait for its own `Connected`.

Waiting for `Closed` matters when you use a relay. Some relays allow
each player only one address. Outside the browser, a link asks the
relay to release its address before it reports the end. In a browser,
the browser decides when that happens.

The request can itself get lost. The relay then keeps the old address
until it runs out, and may refuse a new one until then. Let the player
try again a little later.

## Limits And Timers

These help when you choose a message format, set limits in your lobby,
or investigate a connection. The queue sizes describe the crate as it
is now. Do not build a game that needs all of them.

| What | Limit or default |
| --- | --- |
| One signal, `SIGNAL_LIMIT` | 16,384 bytes of text |
| One message, `MESSAGE_LIMIT` | 0 to 16,384 bytes |
| One datagram, `DATAGRAM_LIMIT` | 1 to 1,150 bytes |
| Messages waiting to leave | 1,024 messages or 1 MiB, then `SendError::Full` |
| Messages waiting for your game | 1,024 messages or 1 MiB |
| Datagrams waiting to leave, and waiting for your game | 128 datagrams or 128 KiB each, then the oldest goes |
| Signals given to a link that has yet to read them, outside the browser | 256 signals or 256 KiB, then `BadSignal` |
| Routes taken from the other player | 64 |
| Time for a STUN or TURN server to answer, outside the browser | 10 seconds |
| `connect_timeout` | 30 seconds |
| `silence_timeout` | 10 seconds |
| Longest time that counts, for both timeouts and for `finish` | 24 hours |

A KiB is 1,024 bytes. A MiB is 1,024 KiB. Where there are two
limits, the first one reached matters.

You can change `connect_timeout` and `silence_timeout` on
`LinkConfig` before making a link.

The connection timeout covers the **whole introduction**, including
waiting for signals and finding routes.

A connected link sends a small **heartbeat** every second unless a
message is already on its way. Your game does not have to send empty
updates to keep the link open. A silence timeout close to one second
can end a perfectly good connection.

The silence timeout also ends a link whose messages stop getting
through, even when something still arrives from the other player.

## What Each Platform Needs

The `Link` and its events are the same game-facing API. How you
talk to your lobby and how you package the game can differ.

### Desktop

The link does its work on a thread of its own, so a long loading frame
does not end it.

The firewall may ask about your game and your lobby separately.
The port you choose for a lobby is not the one the link uses for play.
The link opens its own.

### Android

Include the Internet permission in the game's `Cargo.toml`. Without
it nothing connects. If the table already exists, add to it.

```toml
[package.metadata.rge.android]
permissions = ["android.permission.INTERNET"]
```

A phone that shares its own Internet connection can be harder to
reach for the devices connected to it.

See [Android app support](@/advanced/android.md).

### iOS

Give the system a reason to show the player when the game asks to
use the local network.

```toml
[package.metadata.rge.ios]
local-network = "Connects to the other player's game."
```

The player can refuse local network access. Give them a way to
try again after allowing it.

See [iOS app support](@/advanced/ios.md).

### Browser

The browser supplies WebRTC. Your page still needs a way to exchange
signals, such as the secure WebSocket above. The TCP code from the
desktop tutorial does not work in a page.

A hidden tab can be slowed down or suspended long enough for
the link to end.

See [Browser games](@/advanced/web.md).

### Libretro

The link works as it does on desktop. The frontend can pause the game
or stop calling it. While your game takes no events, incoming messages
build up, and the link can end.

See [Libretro](@/advanced/libretro.md).

### PlayStation Vita

This host is experimental. Follow the
[Vita build instructions](@/advanced/playstation-vita.md#build-your-own),
including the extra dependency versions for `rge-net`.

If your lobby has a name to look up, use
`engine_net::look_up_name(host, port)` on a thread of your own.
It returns the addresses and may wait for the system for many
seconds.

Do not use the standard library's lookup there. The Vita keeps the
result of a lookup in one place for all threads, so your lookup and the
link's own can mix up their results. `look_up_name` takes turns with
the link. It also works on the other platforms, except in a browser.

### After sleep or a change of network

A phone going to sleep, a suspended page, or a switch from Wi-Fi to
mobile data can interrupt a link.

When the game resumes, take the events that waited for it. Be
prepared to show that the connection was lost and offer a fresh
introduction. The link has no automatic reconnection.

## When It Doesn't Connect

First find out how far the games got. Write down what happened
at **both** ends. They can have different reasons for stopping.

Useful things to record are the side, the number of signals sent
and received, whether `Connected` came, the last known path, and
the closing reason.

**Keep the actual signals, network addresses, and passwords out
of your logs.** The WebRTC libraries under the link write addresses and
passwords to the log. The engine's own loggers leave those lines out.
If you install your own logger, leave them out too.

### The lobby sees only one player

- Are both games calling the same lobby and port?
- Did the second computer use the first computer's network
  address? `127.0.0.1` always calls the computer you are on.
- Is the lobby listening on that address?
- Can the firewall and the Wi-Fi network let the two computers
  reach each other?
- Did an earlier caller already take a place?

### Both players are there, but play never starts

Look for `CloseReason::Timeout(stage)`. The stage tells you where
to look first.

| Stage | How far the link got | Check | Tell the player |
| --- | --- | --- | --- |
| `Stage::Signals` | No expected description arrived. | Give the games opposite sides. Forward signals both ways. Check the room and match identifier. | “Could not introduce the players. Try joining again.” |
| `Stage::Routes` | A description arrived, but both data lanes did not open in time. | Forward the later signals too. Check network access, UDP, and whether a relay is available. | “Could not find a connection. Try another network.” |
| `Stage::Greeting` | Both lanes opened, but the expected greeting did not arrive in time. | Check that both games are running, use compatible networking versions, and have time left after finding routes. | “The other game did not finish connecting. Try again.” |

A connection can also report `Failed` before the time is up.

### It works in one home but not between homes

- Did you leave the server list empty?
- Did you use the server address format the provider gave you?
- Does the relay login still work?
- Is there a `turn:` address over UDP for native players?
- Does the network allow UDP?
- Does the relay allow traffic between these players?

Outside the browser, look at the game's log. The link writes a warning
when the name of a server is not found, when a server does not answer,
and when a relay refuses the player.

To test the relay alone, try a fresh match with `Routes::RelayOnly` on
both games. If that fails, the relay or its login is the problem.

### It connects, then stops

- Is one game in a hidden tab or asleep?
- Did either player change networks?
- Does each game drain `poll()` every frame, including menus and
  loading screens that still run frames?
- Does either game send messages faster than the other can read them?
- Does the relay still allow the connection?

### The connection stays up but the picture is wrong

- Count the datagrams you receive and the ones your game rejects.
- Go through the rules in [Designing a datagram](#designing-a-datagram)
  for both games.
- If you run the same rules on both sides, compare the state
  at the same numbered step. See
  [Keeping two games in step](@/advanced/networked-games.md).

### What each closing reason means

`Event::Closed(reason)` comes once and is the last event. The wording
in the last column is a suggestion for a game screen. A reason also has
a short English text of its own, `reason.to_string()`.

| Reason | Meaning and likely cause | Tell the player |
| --- | --- | --- |
| `Closed` | This game called `close` or `finish`. | “Match ended.” Show an unconfirmed result separately if needed. |
| `PeerLeft` | The other game ended the link. Its last message may be missing. | “The other player left. Return to the lobby.” |
| `Timeout(stage)` | The introduction used up its time. See the stage table above. | Say which part of connecting failed. |
| `Silent` | Nothing arrived for too long, or waiting messages stopped making progress. A sleeping device or lost connection can do this. | “Connection lost. Try joining again.” |
| `Incompatible { ours, theirs }` | The two games have versions of `rge-net` that do not understand each other. The numbers are versions of the link's protocol. | “The games use different network versions. Update both games.” |
| `BadSignal` | A signal could not be used. It may be damaged or too large, or the lobby may have sent it back to the game it came from. | “Could not introduce the players. Start a new room.” |
| `BadPeer` | The other end broke the link's own rules. | “The other game sent unexpected data. Match ended.” |
| `Overload` | This game did not read its messages. A browser ends the link as soon as one no longer fits. Elsewhere the link first makes the sender wait. | “The game could not keep up with the connection.” |
| `Failed(step)` | The system or WebRTC could not make or keep the connection. The text names the failed step. Check server addresses, relay access, sockets, and network availability. | “Could not connect” or “Connection lost”. Offer the step as more detail. |

### A rematch fails straight away

Go through the steps in [A rematch](#a-rematch). The usual causes are an
old signal that reaches the new link, and a relay that still holds the
old address.
