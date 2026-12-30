//! The `bitmap-font-mugen` example as a program for the console.
//!
//!     scripts/vita/build.sh bitmap-font-mugen

#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<bitmap_font_mugen::BitmapFontMugen>()
}

/// The host is for the Vita; elsewhere this builds to a program that says so.
#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("engine-vita runs on the PlayStation Vita only");
}
