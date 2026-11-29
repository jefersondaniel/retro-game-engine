+++
title = "Quick Start"
template = "index.html"
+++

By the end of this page you will have run an example game, made your own game
from scratch, put a picture on its screen, and seen the same game running in a
web browser. It takes about 20 minutes, most of it waiting for the first
build.

You need basic Rust: structs, traits, and returning errors with `Result` and
`?`.

## Get The Engine

The engine is on crates.io as `rge-engine`. This walkthrough works inside a
copy of its repository, for the example it starts from, the art it uses and
the browser page, and your game lives there as a new package next to the
engine's own. Step 3 shows the one line that changes for a game in its own
folder:

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
```

Every command on this page runs from this folder, the repository root.

## Install The Tools

Install Rust with [rustup](https://rustup.rs) and check it works:

```bash
rustc --version
cargo --version
```

On Linux, also install the sound and gamepad libraries the desktop build
links against:

```bash
sudo apt install libasound2-dev libudev-dev       # Debian, Ubuntu
sudo dnf install alsa-lib-devel systemd-devel     # Fedora
```

On Windows, rustup's installer also offers Microsoft's C++ build tools;
accept them. macOS needs nothing extra. If a build stops with a message about
a missing system library, install the package it names.

For the browser build (step 2 and step 6), add the WebAssembly target, the
tool that connects WebAssembly to JavaScript, and Python 3 for a local web
server:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.122 --locked
python3 --version
```

## 1. Run An Example

Run the smallest example, which only paints the window one color:

```bash
cargo run -p clear-color --features native
```

The first build takes a few minutes. Then a window opens, filled with dark
blue. `-p clear-color` picks the example package, and `--features native`
builds it as a desktop program. If no window appears, the terminal shows why.

Now change the game. Open `examples/clear-color/src/lib.rs` and find the line
in `fn new` that sets the color:

```rust
ctx.renderer.set_clear_color(Color::rgb(0.12, 0.20, 0.28));
```

The three numbers are red, green, and blue, from 0.0 to 1.0. Change them, for
example to `Color::rgb(0.6, 0.1, 0.1)` for dark red, and run the command
again. The window shows your color.

## 2. Run The Same Example In A Browser

The same game code also runs in a web browser. Build it for WebAssembly, the
format browsers run:

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

The first command compiles the game. The second, `wasm-bindgen`, adds the
JavaScript glue that lets the page load it, and writes it where the ready-made
page in `examples/wasm/` expects it (keep the names exactly as shown). The
third starts a small web server, because browsers refuse to load WebAssembly
from a file opened directly.

Open <http://localhost:3000/examples/wasm/>. The page shows your color. Stop
the server with Ctrl+C when you are done.

## 3. Create Your Own Game

Create a new package for your game:

```bash
cargo new --lib my-game
```

Cargo adds it to the repository's workspace. Replace `my-game/Cargo.toml`
with:

```toml
[package]
name = "my-game"
version = "0.1.0"
edition = "2021"

[features]
default = []
native = ["engine/native"]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
anyhow = "1.0"
engine = { package = "rge-engine", path = "../crates/engine" }
```

Three lines need a word:

- `engine = { package = "rge-engine", … }` uses the engine from this
  checkout. The engine is published on crates.io as `rge-engine`; a game
  outside this repository adds it with `cargo add rge-engine --rename engine`,
  and the rest of this page reads the same.
- `native = ["engine/native"]` adds the desktop window code only when you ask
  for it with `--features native`. Browser and RetroArch builds leave it out.
- `crate-type = ["cdylib", "rlib"]` builds your game as a library in two
  forms. Browsers and RetroArch load the `cdylib` form directly; the desktop
  program in step 4 links the `rlib` form.

## 4. Write The Game

Replace `my-game/src/lib.rs` with:

<!-- BEGIN COMPILED: minimal-game::game -->

```rust
use engine::prelude::*;

pub struct MinimalGame;

impl Game for MinimalGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Minimal Game",
            internal_resolution: uvec2(320, 240),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.10, 0.14));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(MinimalGame);
```
<!-- END COMPILED: minimal-game::game -->

Every game has these three functions:

- **`config`** runs first, before anything exists. It returns settings such
  as the window title and the game's resolution: 320 x 240 pixels here, which
  the engine scales up to fill the window. `..GameConfig::default()` fills
  every setting you did not name with its default. `uvec2(320, 240)` builds a
  pair of whole numbers.
- **`new`** runs once, at startup. It sets the game up and returns your
  game's state. `MinimalGame` has no state yet.
- **`frame`** runs every frame, about 60 times per second. It is empty for
  now.

`ctx` is the frame context: everything the game can use, such as the
renderer, input, and sounds. `engine::run!(MinimalGame)` tells the engine
which type is your game; for the browser and RetroArch it creates the entry
points they call.

A desktop program also needs a `main` function. Create `my-game/src/main.rs`
with one line:

<!-- BEGIN COMPILED: minimal-game::native-main -->

```rust
engine::run!(my_game::MinimalGame);
```
<!-- END COMPILED: minimal-game::native-main -->

It is the same macro, this time creating `main`. It names the type through
your library (`my_game::`, with an underscore, since Rust turns the package's
dash into one). The game itself stays in `lib.rs`; `main.rs` never needs more
than this line.

Run it:

```bash
cargo run -p my-game --features native
```

A window titled **Minimal Game** opens, filled with dark blue-gray.

## 5. Put A Picture On Screen

Make a folder for your game's files and copy a character picture into it from
the art that comes with the repository:

```bash
mkdir -p my-game/assets
cp examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_front.png my-game/assets/player.png
```

Now replace everything above the `engine::run!(MinimalGame);` line in
`my-game/src/lib.rs` with this version, which loads the picture, shows it,
and moves it every frame:

<!-- BEGIN COMPILED: minimal-game::sprite-game -->

```rust
use engine::prelude::*;

pub struct MinimalGame {
    /// The sprite on screen; we keep its ID to move it later.
    player: ItemId,
    /// Where the sprite is, in game pixels from the top-left corner.
    position: Vec2,
}

impl Game for MinimalGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Minimal Game",
            internal_resolution: uvec2(320, 240),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.10, 0.14));

        // Ask for the picture. This returns at once; the file loads in the
        // background, and the sprite appears as soon as it is ready.
        let image = ctx.assets.load_image("my-game/assets/player.png");

        // Items are drawn on layers; one layer is enough for now.
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;

        // Put the picture on screen. The file is 128 x 128 pixels, so show it
        // at half size on our 320 x 240 screen.
        let position = vec2(128.0, 88.0);
        let player = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position).scale_uniform(0.5),
        )?;

        Ok(Self { player, position })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Drift right at 40 pixels per second, wrapping back to the left edge.
        let seconds = ctx.dt.as_secs_f32();
        self.position.x = (self.position.x + 40.0 * seconds) % 320.0;

        // Tell the engine where the sprite is now.
        ctx.renderer
            .update_sprite(self.player, SpriteMutation::new().position(self.position))?;
        Ok(())
    }
}
```
<!-- END COMPILED: minimal-game::sprite-game -->

Run it again. The character drifts across the window.

Some things to notice:

- **The path** `my-game/assets/player.png` starts from the repository root,
  because that is where you run the game from. The browser build reads files
  from the web server's root, which is also the repository root, so the same
  path works there.
- **Loading does not wait.** `load_image` returns a handle right away, and
  the sprite shows the picture as soon as the file has loaded.
- **You create the sprite once**, in `new`, and keep its ID in your struct.
  Each frame you only tell the engine its new position. The sprite stays on
  screen until you destroy it.
- **`ctx.dt`** is how long the last frame took. Multiplying the speed by it
  moves the character 40 pixels per second, whatever the frame rate.
- **Positions** are in game pixels, counted from the top-left corner of the
  320 x 240 screen. `vec2(x, y)` builds a position.

## 6. Run Your Game In A Browser

```bash
cargo build --target wasm32-unknown-unknown -p my-game --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/my_game.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open <http://localhost:3000/examples/wasm/> again: your character drifts
across the page. The files in `examples/wasm/target/` are build output; do
not commit them.

## When Something Goes Wrong

- **Printing debug messages:** `println!` output is lost in the browser and on
  Android. Use `engine::log::info!("x = {}", self.position.x)` instead; it
  prints to the terminal on desktop and to the developer console in a browser.
  See [Logging](@/concepts/frame-context.md#logging).
- **The picture does not appear:** check the terminal (or the browser
  console) for a "not found" message. Paths are case-sensitive and start
  from the repository root.
- **`package believes it's in a workspace when it's not`:** add `"my-game"`
  to the `members` list in the root `Cargo.toml`.
- **The desktop build says there is no window or `main`:** add
  `--features native`, and check `my-game/Cargo.toml` has the
  `native = ["engine/native"]` line.
- **The browser page stays blank:** open the developer console. A missing
  `my_game.wasm` means the build failed or the name is wrong (the dash
  becomes an underscore).
- **No sound in the browser:** browsers start sound only after a click or key
  press on the page.
- **`python3` is not found:** on some systems Python 3 is called `python`.

## Continue

Follow the [tutorials](@/tutorials/_index.md) next: they build a small game where a
character walks, animates, collects coins with a score and a sound, and
switches between a title screen and a level.

To run your game on a phone, see [Run on Android](@/tutorials/run-on-android.md)
or [iOS](@/advanced/ios.md).
