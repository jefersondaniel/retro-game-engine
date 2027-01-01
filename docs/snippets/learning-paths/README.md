# Learning Path Checkpoints

These tutorial games supply compiled source blocks in `/tutorials/`.
`internet.rs` supplies the server configuration in `/concepts/network-internet/`.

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
cargo run -p learning-paths-snippet --features native --bin move-a-sprite -- --content docs/tutorial-assets
```

The other binaries are `animate-a-spritesheet`, `add-text-and-sound`,
`release-a-scene`, and `scroll-a-level`. The wasm library defaults to the
moving sprite game; features `tutorial-animation`, `tutorial-feedback`,
`tutorial-scene`, or `tutorial-scrolling` select the other games. Select one
tutorial feature at a time. Feature precedence for aggregate compile checks is
scene, feedback, animation, scrolling, then moving sprite.

## Networking tutorial

`friends.rs` holds the game and the lobby interface. The desktop binaries
`room` and `friends` supply the one-room server and its client. They require
the native feature. The TCP client is desktop-only, so the networking
tutorial is outside the wasm launcher selection.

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
