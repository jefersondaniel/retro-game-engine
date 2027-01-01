+++
title = "Quick Start"
template = "index.html"
+++

By the end of this page you will have made a game in its own folder, put a
picture on its screen, and seen the same game running in a web browser. It
takes about 20 minutes, most of it waiting for the first build.

You need basic Rust: structs, traits, and returning errors with `Result` and
`?`.

## Install The Tools

Install Rust with [rustup](https://rustup.rs) and check it works:

```bash
rustc --version
cargo --version
```

On Linux, also install a C compiler, `pkg-config`, and the sound and gamepad
libraries the desktop build links against:

```bash
sudo apt install build-essential pkg-config libasound2-dev libudev-dev   # Debian, Ubuntu
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel      # Fedora
```

On Windows, rustup's installer also offers Microsoft's C++ build tools;
accept them. On macOS, run `xcode-select --install` if Apple's Command Line
Tools are not installed yet. If a build stops with a message about
a missing system library, install the package it names.

Then install `rge-cli`, the engine's build tool. It adds a `cargo rge`
command that builds your game for the browser and packages it for phones:

```bash
cargo install rge-cli --locked
```

It needs Rust 1.91 or newer; if the install says your Rust is too old, run
`rustup update` and try again.

## 1. Create Your Game

Make a new library package for your game and go into its folder:

```bash
cargo new --lib my-game
cd my-game
```

Every command from here on runs in this folder. Replace `Cargo.toml` with:

<!-- x-release-please-start-version -->
```toml
[package]
name = "my-game"
edition = "2021"

[features]
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
anyhow = "1"
engine = { package = "rge-engine", version = "0.14.0" }
```
<!-- x-release-please-end -->

Some lines need a word:

- `engine = { package = "rge-engine", … }` adds the engine from
  [crates.io](https://crates.io/crates/rge-engine), where it is published as
  `rge-engine`, under the shorter name `engine` that your code uses.
  `cargo add rge-engine --rename engine` writes the same line with the newest
  version.
- `anyhow` is the error type every game function returns.
- `native = ["engine/native"]` adds the desktop window code only when you ask
  for it with `--features native`. Browser builds leave it out, and
  `libretro` is for [RetroArch](@/tutorials/create-a-libretro-core.md).
- `crate-type = ["cdylib", "rlib"]` builds your game as a library in two
  forms. The browser, Android and RetroArch load the `cdylib` form directly.
  The desktop and iOS run a program instead, `src/main.rs` in the next step,
  which links the `rlib` form.

Replace `src/lib.rs` with:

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
which type is your game; for the browser, Android and RetroArch it creates the
entry points they call.

The desktop and iOS run your game as a program, which needs a `main`
function. Create `src/main.rs` with one line:

<!-- BEGIN COMPILED: minimal-game::native-main -->

```rust
engine::run!(my_game::MinimalGame);
```
<!-- END COMPILED: minimal-game::native-main -->

It is the same macro, this time creating `main`. It names the type through
your library (`my_game::`, with an underscore, since Rust turns the package's
dash into one). The game itself stays in `lib.rs`; `main.rs` never needs more
than this line. Keep it even if you only aim at the browser for now: it is
what `cargo run` and the iOS app start.

Run it:

```bash
cargo run --features native
```

The first build takes a few minutes. Then a window titled **Minimal Game**
opens, filled with dark blue-gray. If no window appears, the terminal shows
why.

## 2. Put A Picture On Screen

Games load their pictures, sounds and fonts from files. Download the
[tutorial asset pack](https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip),
which has the pictures, sounds and font that this page and the
[tutorials](@/tutorials/_index.md) use, and unzip it in your game's folder.
From a terminal on Linux or macOS:

```bash
curl -LO https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip
unzip rge-tutorial-assets.zip
```

In PowerShell on Windows:

```powershell
Invoke-WebRequest https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip -OutFile rge-tutorial-assets.zip
Expand-Archive rge-tutorial-assets.zip -DestinationPath .
```

Your game's folder now looks like this (you can delete the `.zip`):

```text
my-game/
├── Cargo.toml
├── assets/
│   ├── CREDITS.txt      # where each file comes from; all are free to use
│   ├── characters/      # beige_front.png and more
│   ├── fonts/  music/  sounds/  tiles/
│   └── licenses/
└── src/
    ├── lib.rs
    └── main.rs
```

Now replace everything above the `engine::run!(MinimalGame);` line in
`src/lib.rs` with this version, which loads a character picture, shows it,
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
        let image = ctx.assets.load_image("assets/characters/beige_front.png");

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

Run it again with `cargo run --features native`. The character drifts across
the window.

Some things to notice:

- **The path** `assets/characters/beige_front.png` starts from your game's
  folder, because that is where you run the game from. Every platform finds
  the file by the same path: the browser build and the Android and iOS apps
  carry a copy of your `assets` folder, and a RetroArch core reads it from
  your game's folder.
- **Loading does not wait.** `load_image` returns a handle right away, and
  the sprite shows the picture as soon as the file has loaded.
- **You create the sprite once**, in `new`, and keep its ID in your struct.
  Each frame you only tell the engine its new position. The sprite stays on
  screen until you destroy it.
- **`ctx.dt`** is how long the last frame took. Multiplying the speed by it
  moves the character 40 pixels per second, whatever the frame rate.
- **Positions** are in game pixels, counted from the top-left corner of the
  320 x 240 screen. `vec2(x, y)` builds a position.

## 3. Run Your Game In A Browser

Browsers run WebAssembly, so add Rust's WebAssembly target once:

```bash
rustup target add wasm32-unknown-unknown
```

Then build and serve the game:

```bash
cargo rge web --serve
```

If the matching `wasm-bindgen` is missing, the command stops before building
and asks you to install it. This tool connects WebAssembly to the page's JavaScript.
It prints the line to run, for example:

```text
Install it with:
    cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

Run the line your terminal shows rather than this one. Its version must be
exactly the one your game uses, which Cargo chose when it first built the game
and wrote into `Cargo.lock`, so it can differ from the example. When you later
update your dependencies, the command tells you again if you need another
`wasm-bindgen`. Then run `cargo rge web --serve` again.

Open <http://127.0.0.1:3000/>: your character drifts across the page. Stop the
server with Ctrl+C when you are done.

The command builds the browser version of your game into one folder,
`target/rge-web/my-game/`: a web page, the game itself, and a copy of your
`assets` folder. To put the game online, upload that folder to any web host;
it works at any address, including a subfolder of a site.
[Browser games](@/advanced/web.md) shows how to use your own page and what a
web server needs.

## When Something Goes Wrong

- **Printing debug messages:** `println!` output is lost in the browser and on
  Android. Use `engine::log::info!("x = {}", self.position.x)` instead; it
  prints to the terminal on desktop and to the developer console in a browser.
  See [Logging](@/concepts/frame-context.md#logging).
- **The picture does not appear:** check the terminal (or the browser
  console) for a "not found" message. Paths are case-sensitive and start from
  your game's folder, so run `cargo run --features native` there, where
  `Cargo.toml` is.
- **`no such command: rge`:** install the tool with
  `cargo install rge-cli --locked`, and check that Cargo's `bin` folder
  (`~/.cargo/bin`, on Windows `%USERPROFILE%\.cargo\bin`) is on your `PATH`.
- **The desktop build says there is no window or `main`:** add
  `--features native`, and check `Cargo.toml` has the
  `native = ["engine/native"]` line.
- **The browser page stays blank:** open the developer console; it says
  which file failed to load.
- **No sound in the browser:** click, tap or press a key on the page, then
  try the sound again. A one-shot effect requested before audio is unlocked
  is dropped.

## Continue

Follow the [tutorials](@/tutorials/_index.md) next: they grow this game into
one where a character walks, animates, collects coins with a score and a
sound, and switches between a title screen and a level.

To run your game on a phone, see [Run on Android](@/tutorials/run-on-android.md)
or [iOS](@/advanced/ios.md). To read finished games, try the engine's own
[examples](@/examples/_index.md) in your browser.
