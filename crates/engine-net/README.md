# rge-net

A WebRTC link between two players of a game made with
[rge-engine](https://crates.io/crates/rge-engine), a portable 2D game engine. The same
code runs on desktop, phones, in the browser and, as an experiment, on the PlayStation
Vita, and any of them can play with any other.

**This crate is in beta.** So far it was tested on one computer, with Linux programs,
Chrome, Firefox and the Vita3K emulator. It was not yet tried between two computers, over
the Internet, on phones, in Safari or on a console. Its API can still change.

Use it in the version of your `rge-engine`. The library is called `engine_net`:

```rust,ignore
use engine_net::{Event, Link, LinkConfig, Side};

let mut link = Link::new(LinkConfig::new(Side::Offer));

// In every frame, what the lobby brought from the other player:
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

It gives you the connection and nothing else: how players find each other, and how your
game keeps both in step, is up to you. The
[networking guide](https://jefersondaniel.com/retro-game-engine/concepts/networking/)
explains both.

A PlayStation Vita program has to be built with the engine's script, which corrects two
of the libraries this crate uses there. The script packages games of your own from the
release after 0.13.0 on: for the Vita, use this crate from that release too.

## Licence

MIT or Apache-2.0, at your choice. Parts of it come from the
[webrtc-rs](https://github.com/webrtc-rs) project: see `LICENSE-webrtc`.
