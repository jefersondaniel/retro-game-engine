//! The `platform-scene` example as a program for the stick.
//!
//!     cargo build --release -p engine-sunxi --example platform_scene \
//!         --target thumbv7neon-unknown-linux-gnueabihf
//!
//! Run it on the device with the repository root (the directory that holds
//! `examples/assets/`) or a copy of it as the first argument.

fn main() -> anyhow::Result<()> {
    engine_sunxi::run::<platform_scene::PlatformScene>()
}
