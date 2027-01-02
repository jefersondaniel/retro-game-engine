# rge-net

Add `rge-net` directly to a game when two players need to exchange
bytes over WebRTC. Match the version of `rge-engine` and import the
library as `engine_net`.

**This crate is in beta.** Its API can change. Tests on one computer
have connected desktop programs, browsers and an emulator. Connections
between computers, over the Internet or on physical mobile and console
hardware remain unverified. The experimental handheld port needs
[extra build steps](https://jefersondaniel.com/retro-game-engine/advanced/playstation-vita/#build-your-own).

## Connect two players

Your game needs a way to pass setup text between players before the
link works. A lobby can do this. The crate doesn't find opponents or
keep their games in sync.

1. Keep one `Link` per player for the match. Create it with `Link::new`
   and a `LinkConfig` using `Side::Offer` on one end and `Side::Answer`
   on the other.
2. Each frame, pass incoming setup texts to `signal`. Call `poll` until
   it returns `None`. Forward every `Event::Signal` text to the other
   player through the lobby.
3. Wait for `Event::Connected`. Use `send_message` for ordered events
   like choosing a level. Use `send_datagram` for updates that may
   arrive late or go missing, like a cursor position.

If the link closes, inspect the reason in `Event::Closed`.
[Build a two-player game](https://jefersondaniel.com/retro-game-engine/tutorials/play-with-a-friend/)
or [troubleshoot a connection](https://jefersondaniel.com/retro-game-engine/concepts/network-trouble/).

## Licence

MIT or Apache-2.0, at your choice. See the bundled `LICENSE-webrtc`
for third-party attribution.
