# 0107. A WebRTC link between two players

- Status: Accepted
- Date: 2026-12-30
- Amended by: [0114](0114-vita-games-outside-the-engine.md) (path overrides in place of a derived lock file), [0115](0115-new-crates-are-published-in-beta.md) (the crate is published) and [0116](0116-a-link-finishes-and-tells-its-path.md) (an end that loses no message, and the path)

## Context

Two players' games need a connection that works between a computer, a phone, a
browser and a PlayStation Vita. A browser offers only WebRTC for that. The
usual Rust library, `webrtc`, does not build for the Vita, because of its
socket layer and not of its protocols.

A game's frame never waits (ADR 0022), and most games never go online.

## Decision

- `rge-net` is a crate of its own that a game asks for. It holds one link to
  one other player. Rooms, matchmaking and rollback are the game's.
- A link has two lanes, which both sides agree on beforehand (negotiated data
  channels). Lane 0 is reliable and ordered and carries the game's messages, at most
  16 KiB each, after one byte that tells them from the link's own packets. Lane 1 is
  unordered and never sends again (`maxRetransmits` 0), and carries the game's
  datagrams as they are, at most 1,150 bytes each.
- The link does not introduce the players. It hands the game **signals**, versioned
  text with a number for the connection they belong to, and takes the other
  player's. A signal of another connection is ignored, but the answering side
  learns the number from the first offer, so a game gives a link only signals of the same match. Whoever carries them
  vouches for who the other player is: encryption proves only that the peer is
  the one in the signals.
- **Native hosts and the Vita** use `rtc`, the protocol core of `webrtc`, which
  does no input or output. One thread owns it, its sockets and its timers, so
  a long loading frame does not end the link. The game's thread only puts
  bounded commands in a queue, wakes that thread, and takes events from
  another. Closing asks and does not wait; a host that unloads waits for the thread.
  This thread is the engine's own, like the audio ring's, and not a `Worker`:
  those run a game's code, take one message at a time and have no sockets.
- The thread waits for all its sockets at once: with `polling` on native hosts, which
  can also be woken, and with `poll` on the Vita, where a private pair of loopback
  sockets wakes it. It is started through `host::threads`, and a libretro core ends
  those threads, and waits until they are gone, before the frontend can unload it.
- **A browser** uses its own `RTCPeerConnection`, on the game's thread.
- Android offers only the addresses that lead out, IPv4 and IPv6. The function that lists
  all of them came with Android 7.0, and a library that names it does not load before. A
  phone that shares its own connection is therefore found less often by the devices on it.
- There is one socket for each usable local address, and routes are found from
  that same socket. Finding them (STUN) and relaying (TURN over UDP) is adapted
  from `webrtc`, with its licence and the revision, and with these corrected: a random
  id for each request (kept when it is sent again), IPv6 server names, and
  a relay's permission, which is for the other player's IP address: when it is
  granted, everything waiting for that address goes out, each to its own port.
  Every socket asks for the address others see. Only the one that leads to a relay
  asks for an address there, because relays count them and a computer can have many
  sockets. The system's way to look a server's name up can take many
  seconds and cannot be stopped, so at most eight threads do it for all links, each name
  once. A server has ten seconds to answer. An address at a relay is always IPv4. A relay's `turns:` and TCP addresses work in browsers only.
- The link's routes are `All` or `RelayOnly`. With the second, the other player
  never learns this player's own addresses, local or public: none is offered,
  a relay's related address is blanked, and the native host has no way to send
  the other player anything except through the relay. It fails when there is no
  relay. The relay and whoever carries the signals still see them.
- Each side says hello on lane 0 once both its lanes are open, with the version of the
  link's protocol and the connection's number. `Connected` comes once, when both lanes
  are open and the other's hello came. It needs no answer: the lane is ordered, so
  no message can come before the hello. Datagrams that overtake it are dropped.
- Connecting has one deadline, 30 seconds unless the game says otherwise, from
  the moment the game makes the link to `Connected`, finding routes included.
  Afterwards each side sends a heartbeat every second in which no message is on its way, and ten
  seconds without anything from the other end the link. So do ten seconds in which the other side
  is heard and confirms none of the messages that wait for it. A browser does not say what was
  confirmed, only what it has sent, so there the ten seconds count while none of them leave.
  On native hosts the network
  thread does this, so a game that is loading stays connected. A browser may stop a
  hidden page, and then the other side ends the link.
- A link ends with one reason, which arrives also when every queue is full. The thread and
  its sockets are gone then, whether or not the game ever reads it.
- A message that finds its queue full is refused, and the game is told at once. A
  datagram pushes out the oldest one that waits. Messages that the game does not
  take slow the other side down before they end the link. A browser cannot slow it down:
  there the link ends when they no longer fit.
- Every queue has a limit in number and bytes. Only the few packets of datagrams that
  the library holds are limited in bytes alone, and an empty datagram is refused. A description that takes smaller
  messages than the link's, or asks for more than data, is refused.
- A native side never waits for the other one to begin the data's association (SCTP).
  `rtc` lets a side that waits take 100,000 of them and has no setting for it, so a
  hostile player could fill its memory. It asks to begin (`a=setup:active` in an offer,
  where the usual text leaves the choice open), and browsers accept that. Two native
  sides begin with what their descriptions hold instead (`a=sctp-init`, a draft at the
  IETF that `rtc` implements). Any other description is refused.
- The log names stages and counts routes by kind. The libraries write addresses and passwords
  to it, so the engine's loggers leave their records out. A game with a logger of its own
  has to do the same.
- After standby or a change of network the link ends with its own reason and
  the game makes a new one. It does not repair itself.
- The Vita needs one change in each of `rtc-shared` (it cannot list network
  interfaces there) and `ring` (assembly for its processor). The patches are in
  `scripts/vita/patches`. The Vita's build applies them to copies and derives a lock
  file for those from the workspace's, so every other build uses the published
  crates and there is one lock file to maintain. A new version of either crate stops
  that build until somebody has looked at its patch.
- On the Vita names are looked up one at a time, and the first socket is opened before a
  second link opens one: its C library keeps both in places all threads share.

## Consequences

Internet play waits for the relay: without it, players behind some routers
cannot meet. Networks that let only TCP through stay out of reach.

An online game's Android package needs the internet permission and its iOS one
a sentence about the local network, which `cargo rge` writes for a game
whose package metadata says that it goes online. On Android before 7.0 the system cannot
list its interfaces: the library has to load there anyway, and says that it is
not available.

A datagram shares its connection with the messages, so it can wait behind them.

Browsers hide a player's local address behind a `.local` name. The native side does not look
those names up at first; it learns the address when the browser's own check
arrives. For that `rtc` waits a second by default, which the link turns off. It also
waits two seconds before it settles for a relay, which the link turns off for `RelayOnly`.

The engine has no WebSocket client to begin with. A game brings its own way to
carry signals; a helper can come once the link is proven.

## Alternatives considered

- **`webrtc` or `matchbox_socket`:** neither builds for the Vita. The second also
  waits for every route before it sends its description, and ends the program
  when a browser refuses a configuration.
- **A connection shared by both threads behind a lock:** the game's frame would
  wait for encryption and system calls.
- **WebSocket through a server:** every packet makes a detour and waits for lost ones.
