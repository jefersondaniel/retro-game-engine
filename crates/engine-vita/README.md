# rge-vita

The PlayStation Vita host of [rge-engine](https://crates.io/crates/rge-engine), a
portable 2D game engine. A game written for the engine runs on the console with no
change to its code.

**This crate is in beta.** It has been tested in the Vita3K emulator, and never on a real
console. Its API can still change.

A game's Vita program is a small package beside the game. It depends on this crate, in
the version of your `rge-engine`, and calls it from `main`. The library is called
`engine_vita`:

```rust,ignore
#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<my_game::MyGame>()
}

#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("this program is for the PlayStation Vita");
}
```

The crate is empty for every other target. Building for the console takes
[VitaSDK](https://vitasdk.org), a nightly Rust and a script from the engine's
repository, which also makes the package: the
[PlayStation Vita guide](https://jefersondaniel.com/retro-game-engine/advanced/playstation-vita/)
has the steps.

**Use the release after 0.13.0.** From it on, the script packages games of your own. With
0.13.0 a game that saves is also told, until its first save, that loading its saved data
failed, although there is none yet.

## Licence

MIT or Apache-2.0, at your choice. A finished Vita program also contains
pthread-embedded, which VitaSDK provides under the GNU LGPL: the guide says what that
asks of you.
