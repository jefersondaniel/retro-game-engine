//! The `clear-color` example as a program for the stick: the smallest thing
//! that shows the display path works.

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    engine_sunxi::run::<clear_color::ClearColor>()
}

/// The host is for Linux; elsewhere this builds to a program that says so.
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("engine-sunxi runs on Linux only");
}
