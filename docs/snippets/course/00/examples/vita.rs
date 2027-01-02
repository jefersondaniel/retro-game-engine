//! Vita launcher copied into the separate package in the packaging guide.
// ANCHOR: vita-launcher
#[cfg(target_os = "vita")]
fn main() -> anyhow::Result<()> {
    engine_vita::run::<my_game::Course>()
}

#[cfg(not(target_os = "vita"))]
fn main() {
    eprintln!("Build this launcher for Vita.");
}
// ANCHOR_END: vita-launcher
