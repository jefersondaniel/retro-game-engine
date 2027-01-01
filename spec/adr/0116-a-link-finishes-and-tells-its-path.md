# 0116. A link can finish, and tells its path

- Status: Accepted
- Date: 2027-01-01
- Amends: [0107](0107-a-webrtc-link-between-two-players.md)

## Context

The first game to use `rge-net` for its online play showed three gaps.

`Link::close` ends at once. A message sent just before it may never arrive: in a
test on one computer, none of 20 did. A game that says "I am leaving" and leaves
loses those words, and waiting a fixed time first is a guess about the network.

A game could not tell a direct connection from one through a relay, which is the
first question when a player reports a slow match.

And a game has a lobby, so it looks up a name of its own. On the PlayStation Vita
the C library keeps the result of a look-up in one place for all threads, where
it can meet the link's own look-up of its servers.

## Decision

- **`Link::finish(longest)`** ends the link once the other side has every message. Nothing
  can be sent after the call. After the last message goes a goodbye, on the ordered lane,
  so who gets it has everything before it.
- **A side that stays** ends the link when it gets the goodbye, with `PeerLeft`. That end
  is the confirmation. What this side sent shortly before may be lost. `PeerLeft` does not
  tell its game more than that the other is gone: the other's `longest` may have run out
  with messages still on their way.
- **A side that finishes too** answers that it heard the goodbye, and goes on sending
  what it still has. It ends when it has the other's goodbye and the other has heard its
  own. Two games often end a match in the same frame, so this is an ordinary case.
- **Which of the two a side is** depends on whether its game called `finish` before the
  other's goodbye arrived. On a fast link that can take less than a frame, so the later of
  two games that end together may count as one that stays, and lose what it sent last. A
  game whose last words matter waits for the other's last message and then finishes.
  On native hosts the two meet on different threads, so a lock decides which came first:
  either the game's request counts, or the game can send nothing more.
- **The end at the latest** is `longest`. It comes sooner when the other side ends the link
  or counts as silent. The game that
  asked gets `Closed` in every case, unless the link had already ended. It does not learn
  whether its last message arrived.
- `close` stays as it is, and so does dropping the link: both end it at once.
- Native hosts send the last packets three times within 60 ms, in case one gets lost, then
  give a relay's address back, and only then tell the game of the end. So a program may exit
  as soon as it hears of it, and a new link may ask the same relay, which may allow each
  player one address. What the game asks for while they leave comes too late. Unloading the
  program's code cuts this short: one copy leaves, or two or three when the unloading begins
  in a pause between them.
- The goodbye and its answer are part of the link's protocol, which becomes version 2. Two
  versions refuse each other and say which they are, as before.
- **`Link::path()`** says `Direct` or `Relayed`, once that is known. Each call asks the
  network thread or the browser anew and returns the last answer, so a frame never waits.
  A packet from the other side's relay can come before the signal that names the relay. On
  native hosts the path counts as relayed from that signal on.
- **`look_up_name(host, port)`**, not in browsers, is the system's look-up and waits for it. On
  the Vita it and the links' look-ups take turns.

## Consequences

The other side's answer is needed and not only the confirmation that bytes arrived,
because a browser does not tell a page what was confirmed.

A game has to keep and poll a link that finishes. One that drops it loses the messages,
as with `close`.

A game on the Vita that uses the standard library's look-up beside a link can still get a
wrong address. Only the documentation warns of it.

When a browser's end gets lost on the way, the other side waits until it counts as silent,
and for `longest` at most. By then it has every message and was heard, so only time is lost.

A game that closes or drops a link and makes the next one without waiting for `Closed` can be
refused by such a relay. So can one whose packet that gives the address back gets lost: it
leaves once, and the relay then keeps the address until it runs out.

## Alternatives considered

- **Ending at once on any goodbye:** when both sides finish, each would stop sending again what
  the other has not got. In a test, a last message of 16 KiB was lost that way without
  any bad network.
- **`close` that waits:** every caller would need to go on polling, and a game that ends
  a link for a bad message wants no wait.
- **Waiting until the browser's buffer is empty:** that says the bytes left and not that they
  arrived.
- **The path in the `Connected` event:** it can change afterwards.
