+++
title = "When It Doesn't Connect"
weight = 177
+++

Start with what the players see. Find the last thing that
worked on **both** computers.

**Networking is in beta.** Two computers, the Internet between
two homes, phones, Safari, a real relay and a real console are
still untried. See
[what has been tested](@/concepts/networking.md#what-has-been-tested).

| What happened | Start here |
| --- | --- |
| A player is still waiting | [The lobby](#the-lobby-sees-only-one-player) |
| Both arrived but play never started | [The introduction](#both-players-are-there-but-play-never-starts) |
| It works locally | [Two homes](#it-works-in-one-home-but-not-between-homes) |
| Play started and stopped | [A lost connection](#it-connects-then-stops) |
| The link is open but the game is stuck | [A missing input](#the-link-is-open-but-the-game-is-stuck) |
| The pictures or scores disagree | [The game data](#the-connection-stays-up-but-the-picture-is-wrong) |
| A second match fails | [Starting again](#a-rematch-fails-straight-away) |
| The game reports a reason | [Closing reasons](#what-each-closing-reason-means) |
| A send was refused | [Send errors](@/concepts/networking.md#when-a-send-is-refused) |

## What To Record

For each player, record the side, how many signals went each
way, whether `Connected` arrived, the last known route and the
closing reason.

The two ends can have different reasons for stopping.

**Leave signals, addresses and passwords out of logs.** The
WebRTC libraries under the link can write addresses and
passwords to the log. The engine's loggers leave those lines
out. Do the same if you install your own logger.

## The Lobby Sees Only One Player

Or perhaps it sees nobody.

In the [desktop tutorial](@/tutorials/play-with-a-friend.md),
`Waiting for a friend` appears while the game is still calling
the lobby and while it waits for another player. Look at the
lobby's terminal to tell which calls arrived.

Check these in order.

1. Is the lobby running and listening on the address you gave
   the games?
2. Are both games calling that address and port?
3. On another computer, did you use the lobby computer's network
   address? `127.0.0.1` always calls the computer you are on.
4. Does the firewall allow the lobby on the private network?
5. Does the Wi-Fi allow devices to reach each other? Guest
   networks often keep them apart.
6. Did a previous caller already take a place? Restart the
   tutorial lobby and both games.

A wrong address or a firewall can leave a call waiting until
the system gives up. The tutorial has no earlier deadline for
that call.

A link that has yet to be made cannot report a timeout. Give
a lobby of your own a time limit and a Cancel button.

## Both Players Are There But Play Never Starts

Check that the lobby gave one game `Side::Offer` and the other
`Side::Answer`. Count signals going both ways, including those
after the first offer and answer.

Check the firewall for the game programs too. The link opens
its own ports for play.

If you get `CloseReason::Timeout(stage)`, the stage tells you
how far the link got.

| Stage | What to check | Tell the player |
| --- | --- | --- |
| `Stage::Signals` | The expected description did not arrive. Check sides, room, match identifier and forwarding in both directions. | “Could not introduce the players. Try joining again.” |
| `Stage::Routes` | A description arrived, but both ways of sending data did not open in time. Check later signals, network access, UDP and relay availability. | “Could not find a connection. Try another network.” |
| `Stage::Greeting` | Both opened, but the expected greeting did not arrive in time. Check that both games are running, use compatible networking versions and had time left after finding routes. | “The other game did not finish connecting. Try again.” |

The connection timer covers all three stages together. A link
can also report `Failed` before the timer runs out.

## It Works In One Home But Not Between Homes

Go through [Playing over the Internet](@/concepts/network-internet.md)
on both sides.

- Did you leave the server list empty?
- Are the server names, ports and address formats right?
- Did both players receive a valid, unexpired relay login?
- Is there a `turn:` address over UDP for players outside a
  browser?
- Can those players send and receive UDP on this network?
- Does the relay allow traffic between the two players?

Outside the browser, a name lookup failure, a relay that does
not answer and a relay that refuses a player can produce
warnings. A STUN request that gets no reply normally leaves
only a debug line. The engine's default log level hides it.
An empty warning log cannot tell you that STUN worked.

### Try a route that has to use a relay

Start a fresh match with `Routes::RelayOnly` on both sides.

If it connects, check `link.path()` in later frames. You have
exercised a connection that requires a relay.

If it fails, check how far the introduction got. A lobby that
loses signals can still prevent the connection. So can blocked
UDP, a browser-only relay address on a desktop, an expired
password or a relay that refuses the player.

Try another network with the same game and settings. Compare
the two results before changing the server.

## It Connects Then Stops

- Did either device sleep or switch networks?
- Was a browser tab hidden or a game paused by its host?
- Does each game take events in every frame, including menus?
- Is one sending messages faster than the other can read them?
- Does the relay still allow the connection?
- Did someone close the program before it could say goodbye?

On resuming, read the waiting events. If the link ended,
[make a fresh introduction](@/concepts/networking.md#a-rematch).

## The Link Is Open But The Game Is Stuck

Look for a wait in your own game.

Perhaps you need the other player's input for step 122. Their
game stopped running its rules. Outside the browser the link
can still answer on its own thread.

You might wait forever for `Closed`.

Show which player you are waiting for. Keep drawing, polling
and asking for the missing input. Give the wait a deadline
measured in elapsed time. When it expires, offer to leave or
start a fresh match.

See [Sending inputs](@/advanced/networked-games.md#send-the-inputs).

## The Connection Stays Up But The Picture Is Wrong

- Count datagrams received and datagrams rejected.
- Check that both games agree on field sizes, byte order and
  the current round.
- Check update numbers. A late position must not replace a
  newer one.
- Check that a datagram is useful even if the previous one
  never arrived.
- If both games run the rules, compare their state at the same
  numbered step. Find the first step where they differ.

See [Designing a datagram](@/concepts/networking.md#designing-a-datagram)
and [Keeping two games in step](@/advanced/networked-games.md).

## A Rematch Fails Straight Away

Did the previous link end?

If it is still open, check that each game sent and received
its request for another round. A refused request still needs
to be sent. Check that both games advanced the round number.

If it ended, check that you made a new link, joined the lobby
again and cleared old signals. A relay may still hold the
address used by the previous match.

See [A rematch](@/concepts/networking.md#a-rematch).

## What Each Closing Reason Means

`Event::Closed(reason)` comes once. Nothing follows it.
`reason.to_string()` gives a short English explanation.
The last column suggests what a game might say instead.

| `CloseReason` | Meaning and likely cause | Tell the player |
| --- | --- | --- |
| `Closed` | This game called `close` or `finish`. | “Match ended.” Show an unconfirmed result separately if needed. |
| `PeerLeft` | The other game ended the link. Its last message may be missing. | “The other player left. Return to the lobby.” |
| `Timeout(stage)` | The introduction used up its time. See [the stages](#both-players-are-there-but-play-never-starts). | Say which part of connecting failed. |
| `Silent` | Nothing arrived for too long, or waiting messages stopped making progress. A sleeping device or lost connection can do this. | “Connection lost. Try joining again.” |
| `Incompatible { ours, theirs }` | The links use different versions of their own protocol. The numbers describe that protocol. | “Different network versions. Update both games.” |
| `BadSignal` | A signal could not be used. It may be damaged, too large or sent back to its author. Too many waiting signals can also cause this. | “Could not introduce the players. Start a new room.” |
| `BadPeer` | The other end broke the link's own rules. | “The other game sent unexpected data. Match ended.” |
| `Overload` | This game failed to take its messages. A browser ends the link when one no longer fits. Elsewhere the link first makes the sender wait. | “The game could not keep up with the connection.” |
| `Failed(step)` | The system or WebRTC could not make or keep the connection. The text names the failed step. Check server settings, relay access, sockets and network availability. | “Could not connect” or “Connection lost”. Offer the step as more detail. |

The link's reasons describe the connection. Your game still
decides whether a move was legal, a result was confirmed or
a player waited too long for an input.

## Limits And Timers

The queue sizes describe the crate as it is now. Leave room
for a slow frame and an unusually busy network.

| What | Limit or default |
| --- | --- |
| One signal, `SIGNAL_LIMIT` | 16,384 bytes of text |
| One message, `MESSAGE_LIMIT` | 0 to 16,384 bytes |
| One datagram, `DATAGRAM_LIMIT` | 1 to 1,150 bytes |
| Messages waiting to leave | 1,024 messages or 1 MiB, then `SendError::Full` |
| Messages waiting for your game | 1,024 messages or 1 MiB in the regular queue |
| Datagrams waiting to leave, and waiting for your game | 128 datagrams or 128 KiB each, then the oldest goes |
| Signals waiting for a link to read them, outside the browser | 256 signals or 256 KiB, then `BadSignal` |
| Routes from the other player | Up to 64 in the connection description and up to 64 more in separate route signals. A description with too many routes is refused. Extra separate routes are ignored. |
| STUN or TURN answer outside the browser | At most 10 seconds. A silent server is usually given up after about 8. |
| `connect_timeout` | 30 seconds |
| `silence_timeout` | 10 seconds |
| Longest time that counts for either timeout or `finish` | 24 hours |

A KiB is 1,024 bytes. A MiB is 1,024 KiB. Where there are two
limits the first one reached matters.

Set `connect_timeout` and `silence_timeout` on `LinkConfig`
before making the link.

The connection timer includes waiting for signals and finding
routes. It starts when you make the link.

A connected link sends a small **heartbeat** every second
unless a message is already on its way. It tells the other
end that the connection is alive. Your game can stay quiet.
A silence timeout close to one second can end a good connection.

The silence timeout can also end a link whose waiting messages
stop making progress, even while other traffic arrives.

A heartbeat cannot tell you whether the other game's rules
are advancing. Give those waits their own deadlines.
