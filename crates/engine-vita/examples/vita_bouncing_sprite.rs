//! The `bouncing-sprite` example as a program for the console.
//!
//!     scripts/vita/build.sh bouncing-sprite

#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<bouncing_sprite::BouncingSprite>()
}

/// The host is for the Vita; elsewhere this builds to a program that says so.
#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("engine-vita runs on the PlayStation Vita only");
}
