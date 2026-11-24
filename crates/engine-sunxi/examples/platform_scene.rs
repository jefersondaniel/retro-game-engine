//! The `platform-scene` example as a program for the stick.
//!
//!     cargo build --release -p engine-sunxi --example platform_scene \
//!         --target thumbv7neon-unknown-linux-gnueabihf
//!
//! Run it on the device with the repository root (the directory that holds
//! `examples/assets/`) or a copy of it as the first argument.

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    engine_sunxi::run::<platform_scene::PlatformScene>()
}

/// The host is for Linux; elsewhere this builds to a program that says so.
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("engine-sunxi runs on Linux only");
}
