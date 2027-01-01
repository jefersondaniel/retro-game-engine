# Scrolling and networking examples

This package supplies the separate scrolling example and the desktop
networking tutorial. `internet.rs` supplies the server configuration in
`/concepts/network-internet/`.

The continuous first game now lives in `docs/snippets/course/`.

Keep game logic in the named modules, using the public engine prelude.
The desktop networking launcher also supplies the tutorial's TCP lobby
client, behind the `Lobby` trait. Keep socket handling out of the shared
game. Source anchors and `docs/snippets/manifest.json` connect prose to
compiled Rust. Update them together.

They load files by the paths a reader's game uses once the tutorial asset
pack is unzipped in it (`assets/...`). The pack's source is
`docs/tutorial-assets/`, so run from the repository root with that folder as
the content root, for example:

```sh
cargo run -p learning-paths-snippet --features native --bin scroll-a-level -- --content docs/tutorial-assets
```

The library entry point starts the scrolling example. The networking
tutorial has separate desktop programs.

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
