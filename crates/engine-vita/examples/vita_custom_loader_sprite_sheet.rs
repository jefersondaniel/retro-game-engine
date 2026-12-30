//! The `custom-loader-sprite-sheet` example as a program for the console.
//!
//!     scripts/vita/build.sh custom-loader-sprite-sheet

#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<custom_loader_sprite_sheet::CustomLoaderSpriteSheet>()
}

/// The host is for the Vita; elsewhere this builds to a program that says so.
#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("engine-vita runs on the PlayStation Vita only");
}
