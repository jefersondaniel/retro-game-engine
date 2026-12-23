+++
title = "Windows"
weight = 110
+++

On Windows, your game is the same desktop program as on Linux and macOS,
with no code changes. This page covers building it on Windows, building a
Windows `.exe` from Linux or macOS, hiding the console window, giving the
program an icon, and where saved data goes.

## Build on Windows

Install Rust with the default MSVC toolchain (`rustup` asks for the Visual
Studio C++ Build Tools), then run your game as in the
[quick start](@/quick-start/_index.md):

```bash
cargo run --features native
```

Asset paths are read from the folder the game was started in. Started by
double-clicking in Explorer, that is the folder of its `.exe`, so ship your
asset folders next to the `.exe`, laid out as your paths expect.

## Build For Windows From Linux Or macOS

[`cargo-xwin`](https://github.com/rust-cross/cargo-xwin) cross-compiles for
the MSVC target with `clang-cl` and `lld-link`. On first use it downloads the
Microsoft C runtime and Windows SDK, which accepts Microsoft's license for
them.

```bash
cargo install --locked cargo-xwin
rustup target add x86_64-pc-windows-msvc
cargo xwin build --target x86_64-pc-windows-msvc --features native --bin my-game
```

The program is `target/x86_64-pc-windows-msvc/debug/my-game.exe`; add
`--release` for the build you ship. `--bin my-game` builds only the program,
not the library your crate also makes for the web and Android (on Windows
the two would write the same debug file and Cargo would warn).

## Try It Under Wine

With [Wine](https://www.winehq.org/) installed on Linux or macOS,
`cargo xwin run` starts the Windows build in it:

```bash
cargo xwin run --target x86_64-pc-windows-msvc --features native --bin my-game
```

This shows the Windows build drawing and playing sound. It does not replace
a test on a real Windows PC, whose graphics drivers differ.

## Release Builds Without A Console Window

A Rust program opens a console window next to the game window unless it uses
the Windows GUI subsystem. Add this line at the top of your game's `main.rs`
to drop the console from release builds and keep it in debug builds, where
it shows log messages and crash reports:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

engine::run!(my_game::MyGame);
```

Without a console, startup errors and log messages are not shown anywhere,
so try the release build before you ship it.

## Give The Program An Icon

Windows shows an icon in two places, and each has its own source.

The **window** takes its icon from your game's configuration, for the title
bar and the taskbar:

```rust
GameConfig {
    title: "My Game",
    icon: Some(WindowIcon::png(include_bytes!("../icon.png"))),
    ..GameConfig::default()
}
```

The **`.exe` file** has an icon in Explorer when an `.ico` file is built into
it. A build script does that with the
[`winresource`](https://crates.io/crates/winresource) crate. Add it to
`Cargo.toml`:

```toml
[build-dependencies]
winresource = "0.1"
```

Then write `build.rs` beside `Cargo.toml`:

```rust
fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("icon.ico")
            .compile()
            .expect("adding the icon to the program");
    }
}
```

The icon is compiled by the Windows SDK's `rc`. When you build from Linux or
macOS, `winresource` needs LLVM's `llvm-rc` on the `PATH` instead.

## Saved Data

`ctx.storage` saves under `%APPDATA%\<storage id>\`. See
[Saving data](@/concepts/saving-data.md).

## Libretro Cores

Build a Windows core the same way, with the `libretro` feature:

```bash
cargo xwin build --target x86_64-pc-windows-msvc --features libretro --lib
```

RetroArch loads `my_game.dll`. See [Libretro](@/advanced/libretro.md).
