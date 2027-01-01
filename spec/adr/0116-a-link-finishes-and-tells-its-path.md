# 0116. A link can finish, and tells its path

- Status: Accepted
- Date: 2027-01-01
- Amends: [0107](0107-a-webrtc-link-between-two-players.md)

## Context

The first game to use `rge-net` for its online play showed three gaps.

`Link::close` ends at once. A message sent just before it never arrives: in a
test on one computer, none of 20 did. A game that says "I am leaving" and leaves
loses those words, and waiting a fixed time first is a guess about the network.

A game could not tell a direct connection from one through a relay, which is the
first question when a player reports a slow match.

And a game has a lobby, so it looks up a name of its own. On the PlayStation Vita
the C library keeps the result of a look-up in one place for all threads, where
it can meet the link's own look-up of its servers.

## Decision

- **`Link::finish(longest)`** ends the link once the other side has every message.
  It sends a last packet, a goodbye, on the ordered lane. Who gets it has all that came
  before, and ends the link with `PeerLeft`. That end is the confirmation. Without
  it the link ends after `longest`. Both are `Closed` to the game that asked.
  Nothing can be sent after the call. What the other side sends meanwhile still arrives.
- `close` stays as it is, and so does dropping the link: both end it at once.
- The goodbye is part of the link's protocol, which becomes version 2. Two versions refuse
  each other by name, as before.
- **`Link::path()`** says `Direct` or `Relayed`, once that is known. Each call asks the
  network thread or the browser anew and returns the last answer, so a frame never waits.
- **`look_up_name(host, port)`**, not in browsers, is the system's look-up and waits for it. On
  the Vita it and the links' look-ups take turns.

## Consequences

The other side's answer is needed and not only the confirmation that bytes arrived,
because a browser does not tell a page what was confirmed.

A game has to keep and poll a link that finishes. One that drops it loses the messages,
as with `close`.

A game on the Vita that uses the standard library's look-up beside a link can still get a
wrong address. Only the documentation warns of it.

## Alternatives considered

- **`close` that waits:** every caller would need to go on polling, and a game that ends
  a link for a bad message wants no wait.
- **Waiting until the browser's buffer is empty:** that says the bytes left and not that they
  arrived.
- **The path in the `Connected` event:** it can change afterwards.
