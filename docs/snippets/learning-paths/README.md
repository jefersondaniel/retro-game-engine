# Networking examples

This package supplies compiled source blocks for the desktop networking
tutorial and the guide to playing over the Internet.

The first game course lives in `docs/snippets/course/`.

Keep the shared game in `src/friends.rs` and the Internet configuration
in `src/internet.rs`. The desktop networking launcher supplies the TCP
lobby client behind the `Lobby` trait. Keep socket handling out of the
shared game.

Source anchors and `docs/snippets/manifest.json` connect the pages to
compiled Rust. Update them together.

## Networking tutorial

`friends.rs` holds the game and the lobby interface. The desktop binaries
`room` and `friends` supply the one-room server and its client. They require
the native feature. The TCP client is desktop-only.

From the repository root, start the room in one terminal.

```sh
cargo run -p learning-paths-snippet --features native --bin room
```

Run the following in two more terminals. The first argument is the lobby
address. The engine takes the content directory from `--content`.

```sh
cargo run -p learning-paths-snippet --features native --bin friends -- 127.0.0.1:7070 --content docs/tutorial-assets
```

Check movement and Space for a wave in both directions. Press Enter in
one window and check that the round continues. Press Enter in the other
and check that both positions and the wave count reset. Repeat with the
other player asking first. Press X and leave both windows open until
they report the end.

Stop both programs and restart the room before trying a new connection.

The default snippet tests exercise the datagram format, round changes
and Internet configuration without opening sockets. The native
all-targets check in `scripts/check_docs.sh` also compiles both launchers.
