+++
title = "Playing Over A Network"
weight = 175
+++

Two people have the same game. One presses a button. How does the
other person's game find out?

`rge-net` gives each game a **link** to one other player. Either
game can send bytes over it. You decide what the bytes mean.

The link uses **WebRTC**, a way for two programs to find a route
between them and exchange encrypted data. Browsers have it built
in. On other platforms the crate does that work.

| The link does this | Your game does this |
| --- | --- |
| Makes the texts needed to introduce the players | Finds the other player and delivers those texts |
| Tries routes between the players | Supplies any servers needed to reach them |
| Sends and receives bytes | Decides what to send and who decides the result |
| Reports when the connection ends | Shows what happened and offers another match |

There is no ready-made Internet lobby, account service, game
server or system for keeping two worlds in step.

Start with [Play with a friend](@/tutorials/play-with-a-friend.md)
to build a little game. To see a link without running a server,
[try two games side by side](@/examples/two-player-link.md).

Already have a local game? See
[Playing over the Internet](@/concepts/network-internet.md)
or [When it doesn't connect](@/concepts/network-trouble.md).

## What Has Been Tested

**`rge-net` is in beta. Its API can still change.**

So far the link has been tried on one computer, with Linux
programs, Chrome, Firefox and the Vita3K emulator.

These have **not been tried**:

- two separate computers, even in one home,
- a connection over the Internet between two homes,
- Android or iOS phones,
- Safari,
- a real relay on a network,
- a real console.

Tests also imitate routers, a relay, delays, lost packets and
packets arriving in another order. They cannot tell you what
your friend's network will do.

## Add The Crate

Use the same version for the engine and its networking crate.
In your game's `Cargo.toml`, keep your other dependencies and
use these two lines under `[dependencies]`.

<!-- x-release-please-start-version -->
```toml
[dependencies]
engine = { package = "rge-engine", version = "0.15.0" }
rge-net = "0.15.0"
```
<!-- x-release-please-end -->

Cargo gets them from crates.io. The name of the networking
library in Rust is `engine_net`.

## Introducing The Players

Suppose a friend sends you a room code. Where does your game
take it?

Usually both games know the address of a small server called a
**lobby**. It checks who can join the room and introduces them.

```text
Introducing the players
  you <---> lobby <---> friend

Playing directly
  you <---------------> friend

Playing through a relay
  you <---> relay <---> friend
```

A **relay** is a server that carries game packets when the
players cannot reach each other directly. Introducing players
and carrying their packets are separate jobs.

### What the lobby carries

A **signal** is a text made by a link for the link at the other
end. Some signals describe the connection. Others give addresses
the other game can try.

Deliver each signal whole, in order, to the other player in
this match. Leave the contents alone.

1. Both players join the room.
2. The lobby gives one player `Side::Offer`, the job of proposing
   a connection. The other gets `Side::Answer`, the job of
   answering that proposal.
3. Each game calls `Link::new(LinkConfig::new(side))` once and
   keeps its link.
4. The offering link makes a description. The answering link
   uses it to make its answer. Both can produce further signals
   as they find routes.
5. The links open two ways to send game data and exchange a
   greeting. Each gives its game `Event::Connected` when both
   are open and the expected greeting has arrived.

Make the links once both players are there. Their time to
connect starts when you make them.

The greeting checks the link's own protocol version and connection
number. It cannot tell whether two editions of your game agree
on the rules. Check your game's version in the lobby or in a
first message.

Which player offers has no bearing on who decides the score.

### What to do each frame

Call `link.poll()` until it returns `None`. Keep playing or
drawing the menu between calls to `frame`.

| What you get | What to do |
| --- | --- |
| A signal from the lobby | Give it to `link.signal(&text)`. |
| `Event::Signal(text)` | Send the whole text to the other game through the lobby. |
| `Event::Connected` | Enable sends. Start any exchange your game needs before play. |
| `Event::Message(bytes)` | Check and handle the next ordered message. |
| `Event::Datagram(bytes)` | Check the data and decide whether it is still useful. |
| `Event::Closed(reason)` | Stop using the link and show what happened. |
| `None` | Continue the frame. Ask again next frame. |

Keep carrying signals in both directions after `Connected`.
A late signal can identify an address as a relay.

None of the link's calls waits for the network. Take the same
care with your lobby. A blocking read in `frame` freezes the game.

[The tutorial](@/tutorials/play-with-a-friend.md#make-one-link-per-player)
shows how to do both jobs.

## Messages And Datagrams

What should happen if the network loses one update?

If the next update makes the missing one unnecessary, use a
**datagram**. If you need each update in order, use a **message**.

| | Message | Datagram |
| --- | --- | --- |
| Send | `send_message` | `send_datagram` |
| Receive | `Event::Message` | `Event::Datagram` |
| Order | In the order sent | Can arrive in another order |
| Lost on the way | Sent again while the link lasts | No retry by the link |
| Too many waiting to leave | A send can be refused | Older waiting datagrams make room |
| Size | 0 to 16,384 bytes | 1 to 1,150 bytes |
| Good for | A choice, a chat line, a request to play again | A position, an aim direction, recent inputs |

The limits are `MESSAGE_LIMIT` and `DATAGRAM_LIMIT`. They count
the bytes you give the link.

A lost message can hold up later messages. Both kinds also share
the same connection. Sending a great deal of data can slow down
both.

There is no order between the two kinds. A position can arrive
before the message that starts its round. A datagram can even
reach the other link before it connects and be discarded.

### How to tell messages apart

Each call to `send_message` makes one message. The receiver gets
its bytes together.

For two simple commands you can recognize the whole message, as
the [walking game](@/tutorials/play-with-a-friend.md#wave-to-your-friend)
does with `wave` and `again`.

For messages carrying more information, reserve the first byte
for the kind of message. Agree on a small table.

| First byte | Remaining bytes |
| --- | --- |
| 1 | None. The player is ready. |
| 2 | One byte giving a character number. |
| 3 | A chat line in UTF-8 text. |

Check that the first byte exists. Check the length and allowed
values for that kind. Decide what to do with an unknown kind.
An optional decoration might be safe to ignore. A rule you do
not understand could make the two games disagree.

### What a successful send means

`Ok(())` means the link took the bytes. The connection can end
before they reach the other game.

If you need to know that something happened, give the action
a number. Have the other game reply with that number once it
has done the work.

### When a send is refused

Both send functions return `Result<(), SendError>`.

| `SendError` | What happened | What to do |
| --- | --- | --- |
| `NotConnected` | The link has yet to connect. | Keep an important message. Skip an old position. Show “Connecting”. |
| `Full` | Too many messages are waiting to leave. Datagrams never get this. | Try again in a later frame. If it continues, send less and show “Waiting for the connection”. |
| `TooLarge { size, limit }` | You supplied more bytes than fit. | Fix the format or send less. For a chat line, show “Message too long”. |
| `Empty` | You supplied a datagram of zero bytes. | Fix the code that made it. Empty messages are allowed. |
| `Closed` | The link has ended or you asked it to finish. | Stop sending. Keep polling for the final reason if you have yet to read it. |

A link can end while `Connected` is waiting for you to read it.
Handle a refused send even in that frame.

If you owe several messages, keep a short queue of your own.

1. Put new messages at the back.
2. Try the one at the front first.
3. Remove it when the link accepts it.
4. On `Full` or `NotConnected`, leave it there and try next
   frame. Keep later messages behind it.

For example, if “choose blue” was refused, sending “ready” first
would let the other game start with the wrong character.

Limit your queue by count and bytes. Stop accepting new chat
lines when it fills. A choice that must reach the other player
may need to hold up the start of the round.

Fix or reject invalid messages. Retrying them unchanged would
block everything behind them. Discard the queue when the link ends.

`SendError`, `CloseReason` and `Stage` can gain new variants.
Include a last arm for a case you do not know yet when matching
them in Rust.

## Designing A Datagram

Write down what each byte means, who can send it and when the
receiver can throw it away.

The [walking game](@/tutorials/play-with-a-friend.md#tell-your-friend-where-you-are)
sends a round number, an update number and a position.

- **Send a whole useful update.** “I am at 218” still makes
  sense when three earlier positions are missing.
- **Number updates.** Ignore an older position that arrives
  after a newer one. Decide how the counter goes back to zero.
- **Keep sending while still.** Otherwise a lost last movement
  can leave the other player walking forever.
- **Number rounds too.** Throw away old positions after starting
  another round.
- **Give inputs step numbers.** When every step matters, include
  several recent inputs. An old packet can fill a hole.
- **Agree on the bytes.** Choose field sizes and byte order.
  A Rust struct can have a different layout on another computer.
- **Check everything.** Check lengths, counts, positions, allowed
  values and which player owns the object. Check `is_finite()`
  for floating point numbers. Limit memory before allocating it.

A well-formed position can still be a lie. Could that character
have crossed the whole level in one step?

To decide what each player can be trusted to send, read
[Keeping two games in step](@/advanced/networked-games.md).

## When It Ends

`Event::Closed(reason)` comes once and is the last event.
`reason.to_string()` gives a short English explanation.

See [the closing reasons](@/concepts/network-trouble.md#what-each-closing-reason-means)
for likely causes and words to show the player.

### When you have nothing left to say

`link.close()` ends the link at once. Messages waiting to leave
can be lost. Dropping the link also closes it.

If you are about to exit, keep the link and poll until `Closed`.
This gives it time to tell the other side. If the program stops
too soon, the other game may have to wait for silence.

### When you have a last message to send

First get the link to accept that message. One refused with
`Full` is still yours to send.

Then call `link.finish(Duration::from_secs(5))`, with `Duration`
from `std::time`. Five seconds is an example of how long your
game is willing to wait.

- Stop sending. Further sends are refused.
- Keep the link alive and keep polling.
- Handle messages that still arrive.
- Show “Leaving” until `Closed`.

`finish` puts a goodbye after your last message. A link that
gets that goodbye has everything before it.

The time you gave can run out. The other link can end first or
go silent. Calling `finish` before connecting ends the link at
once.

Your game gets `CloseReason::Closed` in these cases, unless the
link had already ended for another reason. Your friend can get
`PeerLeft` even when a message was lost.

**Neither reason is a receipt for your last message.**

### When both players have a result to send

Suppose both games have to send their final score.

1. Send your score with the round number.
2. Keep polling. Wait for the other game's score for that round.
3. Call `finish` and keep polling until `Closed`.

Put a time limit on step 2. Show “Result unconfirmed” if you
never get the answer you need.

Why wait? A game that receives a goodbye while still playing
ends its link at once. Its own last message may still be on the
way. Even if both players press Leave together, one goodbye
could arrive before the other game calls `finish`.

### A rematch

**While the link is open**, keep it. The tutorial has a
[working rematch](@/tutorials/play-with-a-friend.md#play-another-round).

Each player sends one ordered `again` message. Start the next
round once your link has accepted yours and you have received
your friend's. Reset the round at that moment, before handling
the next message.

Give positions a round number. Messages and datagrams can cross
on the way, so each receiver has to check that number.

A game with a countdown or a shared clock needs to agree on a
starting step as well.

**After `Closed`**, the link cannot be opened again. You need
another introduction.

In the tutorial you can restart the three programs. To put a
“Join again” button in a game of your own, give the things that
belong to one connection a fresh start together.

1. Wait for `Closed`. Drop the old link and the old lobby client.
   Discard their signals and any game messages still waiting.
2. Have the lobby accept another pair. For a private server
   serving one pair at a time, keep the listener open and repeat
   the two accepts and the two copying threads after the previous
   pair has disconnected. A public lobby gives the introduction
   a fresh match identifier.
3. Call your lobby's `join` again. Create new queues. Set the
   link to `None`, clear the failure and end flags, and show
   “Waiting for a friend”.
4. Start with a fresh round. Keep the pictures and font. Take
   the new row and side from the lobby, make a new link and
   wait for its own `Connected`.

A signal from the old introduction can make the answering link
wait for the wrong player. Keep the introductions separate even
when the same two people play again.

Some relays give each player only one address. Outside the
browser, the link asks the relay to release it before reporting
`Closed`. A lost request can leave the old address in use until
it expires. In browsers the browser handles release. Allow a
later retry if a new connection fails.

## Players In Different Homes

The default link has no servers. It can try local addresses and
addresses already reachable from the other player.

For a friend in another home, follow
[Playing over the Internet](@/concepts/network-internet.md).
It covers the lobby, routes through home routers, relays, cost
and privacy.

## What Each Platform Needs

The game uses the same `Link` and events. Starting the game,
getting permission and calling the lobby depend on the host.

| Platform | What to arrange |
| --- | --- |
| [Desktop](@/quick-start/_index.md) | Allow the lobby and the game through the firewall. The link opens its own ports. |
| [Android](@/advanced/android.md#build-and-run-an-apk) | Include `android.permission.INTERNET` in the Android permissions in `Cargo.toml`. |
| [iOS](@/advanced/ios.md#build-and-run-in-the-simulator) | Set `local-network` to explain why the game asks for local network access. Handle a refusal. |
| [Browser](@/advanced/web.md) | Use a lobby connection the page can open, such as a secure WebSocket. A hidden tab can be suspended. |
| [Libretro](@/advanced/libretro.md) | The frontend can pause the game. Messages can build up until the game takes events again. |
| [PlayStation Vita](@/advanced/playstation-vita.md#build-your-own) | Experimental. Follow the extra dependency instructions for `rge-net`. Use `engine_net::look_up_name` for lobby names. |

On Vita, the system keeps the result of a name lookup in one
place for all threads. `look_up_name(host, port)` takes turns
with the link's own lookups. Run it on a thread of your own.
It can take seconds. It is also available on other hosts with
sockets, outside the browser.

Outside the browser the link has its own thread. It can keep
answering even when the game's frames have stopped. Give your
game's own waits a time limit, including a wait for another
player's input.

After sleep, a long pause or a change of network, take the
events that waited for you. Be ready to offer another
introduction. A link does not reconnect itself.
