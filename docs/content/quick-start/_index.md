+++
title = "Your first game window"
template = "index.html"
+++

Start with an empty folder. By the end of this page you will have a
character on screen, first in a desktop window and then in a browser.

![A small character in a round helmet stands near the left of a blue sky.](../course/00-window.png)

You will use this same folder through the
[course](@/tutorials/_index.md). Next you will make the character walk,
give it coins to collect and add a title screen.

You need a little Rust. If you can read a struct and a function, you
can start here.

## Install The Tools

Install Rust with [rustup](https://rustup.rs). Open a terminal and check
that both commands work.

```sh
rustc --version
cargo --version
```

Use Rust 1.91 or newer. If you already have an older installation from
rustup, run `rustup update`.

You also need the tools your computer uses to build a native program.

**Linux.** Install a C compiler, `pkg-config` and the development files
for sound and controllers. Choose the command for your distribution.

Debian or Ubuntu:

```sh
sudo apt install build-essential pkg-config libasound2-dev libudev-dev
```

Fedora:

```sh
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel
```

**Windows.** Accept the Microsoft C++ build tools offered by the Rust
installer.

**macOS.** If Apple's Command Line Tools are missing, run
`xcode-select --install`.

The desktop game also needs a working display and an audio output
device, even before you add sounds.

## 1. Create Your Game

Make a Rust library package and enter its folder.

```sh
cargo new --lib my-game
cd my-game
```

Run the rest of the commands from this folder.

Replace the contents of `Cargo.toml` with the following.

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

Cargo downloads the engine from [crates.io](https://crates.io/crates/rge-engine).
The package is published as `rge-engine`. Your Rust code calls it `engine`.

Why start with a library? The browser loads your game as a library.
The desktop runs a small program that starts the same library. The
two entries under `crate-type` let Cargo build both forms.

`native` selects the desktop and mobile host. Keep `libretro` for
[RetroArch](@/tutorials/create-a-libretro-core.md). You will use only
`native` for the first run.

## 2. Put A Picture On Screen

Download the
[tutorial asset pack](https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip)
and unzip it beside `Cargo.toml`. The pack contains all the pictures,
sounds and fonts you will need.

On Linux or macOS you can do this in the terminal.

```sh
curl -LO https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip
unzip rge-tutorial-assets.zip
```

In PowerShell on Windows:

```powershell
Invoke-WebRequest https://jefersondaniel.com/retro-game-engine/downloads/rge-tutorial-assets.zip -OutFile rge-tutorial-assets.zip
Expand-Archive rge-tutorial-assets.zip -DestinationPath .
```

Check that you can open `assets/characters/beige_idle.png`. It is
128 pixels wide and 128 pixels high.

Your folder should look like this after you make the two Rust files.

```text
my-game/
├── Cargo.toml
├── assets/
│   ├── characters/
│   │   └── beige_idle.png
│   ├── fonts/
│   ├── music/
│   ├── sounds/
│   └── tiles/
└── src/
    ├── lib.rs
    └── main.rs
```

### Give the game something to remember

Open `src/lib.rs`. Delete the sample code Cargo put there.

Start with these lines.

```rust
use engine::prelude::*;

pub struct Course {
    image: Image,
}
```

`use engine::prelude::*` brings the common engine names into scope.

`Course` is your game. Its fields are what it remembers between
frames. `pub` lets the desktop program name the type.

`Image` is a **handle**, a small value that refers to a picture the
engine manages. Keeping it lets you ask later whether the picture
loaded.

### Choose the size of the picture

Below the struct, add this block.

```rust
impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }
}
```

`Game` is a Rust trait. It describes the functions the engine can
call on your game. `impl Game for Course` supplies those functions
for your type.

`config` supplies the settings. `uvec2(640, 360)` is a pair of whole
numbers. Your game has 640 pixels across and 360 down.

`Logical` asks the engine to draw at that size and scale the result
to the window. A bigger window gives you a bigger view of the same
picture. It does not give the character more room to walk.

`..GameConfig::default()` fills in every setting you left out.

### Set up the first frame

Inside `impl Game for Course`, after `config` and before the last
closing brace, add `new`.

<!-- BEGIN COMPILED: course-00-new -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self { image })
    }
```
<!-- END COMPILED: course-00-new -->

The engine calls `new` once when the game starts.

`ctx` is the **frame context**. It gives your game access to the
renderer, files, input and other services. `&mut` means you borrow
it and can make changes through it. The `'_` lets Rust work out how
long that borrow lasts.

The first line chooses the sky color. The three numbers are red,
green and blue, each from zero to one.

`load_image` asks for a file. You get a handle immediately. The
picture can still be loading when the next line runs.

A **layer** holds things you put on screen. A **sprite** is one of
those things. It shows a picture at a position.

Here the sprite's source is the image you requested. The renderer
keeps the sprite between frames. Once the picture is ready, you can
see it without creating the sprite again.

Positions start at the top left. Moving right increases `x`. Moving
down increases `y`.

The sprite's **origin** is the point in its picture that sits at
its position. We put the middle of its top edge, `(64, 0)`, at
`(96, 168)`. Its left edge is therefore at `96 - 64`, or 32.

### Check that the file arrived

A missing file is easy to mistake for a mistake in your drawing
code. Ask the engine which happened.

Put this function above `pub struct Course`, outside the `impl`.

<!-- BEGIN COMPILED: course-00-ready -->

```rust
fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}
```
<!-- END COMPILED: course-00-ready -->

`anyhow::Result<bool>` means the function can return a yes or no
answer, or an error.

`if let Some(error)` enters the block only when the engine has an
error to report. `bail!` returns that error with the filename.

The `?` after a call passes an error back to the caller. When the
call succeeds, you get its value and continue.

Now add `frame` inside `impl Game for Course`, after `new`.

<!-- BEGIN COMPILED: course-00-frame -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        image_ready(ctx, self.image, "assets/characters/beige_idle.png")?;
        Ok(())
    }
```
<!-- END COMPILED: course-00-frame -->

The engine calls `frame` repeatedly. For now the character has
nothing to do. We check for a loading error and let the renderer
keep showing the sprite.

`Ok(())` means the work succeeded and there is no value to return.
In `new`, `Ok(Self { image })` returned the game itself. Inside this
implementation, `Self` means `Course`.

### Tell the engine which game to start

After the closing brace of `impl Game for Course`, add this line.

```rust
engine::run!(Course);
```

The `!` marks a Rust macro. This one gives the library the entry
points its hosts need.

Create `src/main.rs` with just this line.

<!-- BEGIN COMPILED: course-launcher -->

```rust
engine::run!(my_game::Course);
```
<!-- END COMPILED: course-launcher -->

Here the same macro creates the desktop program's `main` function.
It names your game through its library. Rust turns the dash in
`my-game` into the underscore in `my_game`.

Keep this file as it is throughout the course.

### Open the window

Save both files and run:

```sh
cargo run --features native
```

The first build can take a few minutes. Cargo downloads and compiles
the dependencies. Later builds can reuse that work.

Look for the character near the left edge of a blue window. It stands
still. Make the window taller and then wider. The character should
keep its shape.

If your file got tangled, replace `src/lib.rs` with the
[complete file](#the-complete-game) below.

## 3. Run Your Game In A Browser

Close the desktop window. Install the engine's build tool and Rust's
WebAssembly target. You only need to install them once.

```sh
cargo install rge-cli --locked
rustup target add wasm32-unknown-unknown
```

Build the browser version and start a local web server.

```sh
cargo rge web --serve
```

The command checks for a matching `wasm-bindgen` tool. It connects
the WebAssembly program to the page's JavaScript.

If the command stops and prints an install command, run the exact
line it gives you. It can look like this:

```text
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

The number on your computer can differ. It must match the version
your game uses. Then run `cargo rge web --serve` again.

Open <http://127.0.0.1:3000/>.

![The browser shows the same blue picture and the character in the same place.](../course/00-browser.png)

The build produced a page, the game and a copy of its assets in
`target/rge-web/my-game/`. The server lets the browser fetch those
files. Press Ctrl+C in the terminal to stop it.

[Browser games](@/advanced/web.md) explains how to serve the folder
elsewhere.

## When Something Goes Wrong

Start with the first error in the terminal. For a game that built
but does not appear in a browser, open the browser's developer
console too.

| What you see | What to check |
| --- | --- |
| `cargo` or `rustc` is missing | Finish installing Rust. Open a new terminal and try the version commands again. |
| A missing linker, C compiler, `pkg-config`, ALSA or udev | Check [the build tools for your system](#install-the-tools). On Linux you need the development packages. |
| `native audio startup failed` | The desktop host needs an audio output device even for this silent game. Check that your system can play sound and has an output selected. If this computer has no audio device, try the browser build. |
| No window opens | Read the terminal. Check that you have a graphical desktop, that `src/main.rs` exists and that you included `--features native`. The audio error above can also stop startup. |
| `Could not load` or a file was not found | Check the full path in the message. Run from the folder containing `Cargo.toml`. Check spelling and capitals. The path should be `assets/characters/beige_idle.png`, with only one `assets` folder. |
| `no such command: rge` | Run `cargo install rge-cli --locked`. Check that Cargo's `bin` directory is on your `PATH`. |
| Two different `wasm-bindgen` versions | Run the install line printed by `cargo rge web --serve`, even if you already have the tool. Then repeat the build. |
| The browser shows only the sky | Check the console for a failed file request. Rebuild after adding a missing file. A missing `favicon.ico` alone does not prevent the game from running. |

For your own messages, use `engine::log::info!("started")`. You can
read them in the desktop terminal and the browser console.
[Logging](@/concepts/errors-logging.md#where-to-look) covers the other platforms.

## Continue

Try these changes one at a time. Run the game after each one.

1. Change the sky color. What do you get with `Color::rgb(0.1, 0.1, 0.2)`?
2. Move the character to `vec2(320.0, 168.0)`. Which part of the picture is centered?
3. **A little harder.** Put a second sprite on the same layer at
   `vec2(480.0, 168.0)`. Use the image handle you already have.
   How many files did you have to load?

Undo the experiments before continuing.

Next, [walk with the arrow keys or a controller](@/tutorials/move-a-sprite.md).

## The Complete Game

This is all of `src/lib.rs`. It includes the final `engine::run!`
line. Keep the one-line `src/main.rs` you made above.

<!-- BEGIN COMPILED: course-00-game -->

```rust
use engine::prelude::*;

fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}

pub struct Course {
    image: Image,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self { image })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        image_ready(ctx, self.image, "assets/characters/beige_idle.png")?;
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-00-game -->
