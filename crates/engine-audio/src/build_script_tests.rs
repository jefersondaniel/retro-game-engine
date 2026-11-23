//! Tests of how `build.rs` reads NEON (`build/neon_flags.rs`), compiled into
//! the crate's tests because a build script's own tests do not run.

include!("../build/neon_flags.rs");

/// `CARGO_ENCODED_RUSTFLAGS` for these flags.
fn encoded(flags: &[&str]) -> String {
    flags.join(&FLAG_SEPARATOR.to_string())
}

#[test]
fn the_thumbv7neon_targets_have_neon() {
    assert!(neon_enabled("thumbv7neon-linux-androideabi", ""));
    assert!(neon_enabled("thumbv7neon-unknown-linux-gnueabihf", ""));
    assert!(!neon_enabled("armv7-linux-androideabi", ""));
    assert!(!neon_enabled(
        "thumbv7neon-linux-androideabi",
        &encoded(&["-C", "target-feature=-neon"])
    ));
}

#[test]
fn target_feature_flags_turn_neon_on_and_off_in_every_spelling() {
    let target = "armv7-linux-androideabi";
    for flags in [
        encoded(&["-C", "target-feature=+neon"]),
        encoded(&["-Ctarget-feature=+neon"]),
        encoded(&["--codegen", "target-feature=+v7,+neon"]),
        encoded(&["--codegen=target-feature=+neon"]),
        encoded(&[
            "-C",
            "opt-level=3",
            "-C",
            "target-feature=-neon",
            "-Ctarget-feature=+neon",
        ]),
    ] {
        assert!(neon_enabled(target, &flags), "{flags:?}");
    }
    for flags in [
        encoded(&[]),
        encoded(&["-C", "target-cpu=cortex-a7"]),
        encoded(&["-C", "target-feature=+neonx"]),
        encoded(&["-Ctarget-feature=+neon", "-C", "target-feature=-neon"]),
        encoded(&["--cfg", "target-feature=+neon"]),
    ] {
        assert!(!neon_enabled(target, &flags), "{flags:?}");
    }
}
