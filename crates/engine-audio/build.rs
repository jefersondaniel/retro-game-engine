//! Tells the mixer whether it is built for 32-bit ARM with NEON.
//!
//! The mixer applies its near-unity gains in one of two forms that give the
//! same value for every sample (`src/audio/mix_arithmetic.rs`): a 64-bit
//! product, fewer instructions on a core without vectors, or 32-bit
//! products, which vectorise four samples at a time where 64-bit products
//! don't. On 32-bit ARM, Rust's stable compiler does not expose NEON to
//! `cfg(target_feature)`, so this script reads it from what cargo passes:
//! the `thumbv7neon` targets, or `+neon` in `-C target-feature`. A nightly
//! compiler, which the PlayStation Vita needs, does name it among the
//! target's features. A stable build that enables NEON another way
//! (`-C target-cpu`) gets the 64-bit form: slower there, not different.
//!
//! The `thumbv7neon` target is the supported route (rustc calls `neon` an
//! unstable feature in `-C target-feature`), but the flag is kept: builds
//! for `armv7-linux-androideabi` with `+neon` are one of the variants the
//! mixer is measured in, and without it they would run a mix of forms no
//! other build uses. The parsing is in `build/neon_flags.rs`, tested from
//! `src/build_script_tests.rs`.

use std::env;

/// The `cfg` the mixer reads.
const NEON_CFG: &str = "mix_on_arm_neon";

fn main() {
    println!("cargo::rustc-check-cfg=cfg({NEON_CFG})");
    println!("cargo::rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target = env::var("TARGET").unwrap_or_default();
    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    let features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
    let named = features.split(',').any(|feature| feature == "neon");
    if arch == "arm" && (named || neon_enabled(&target, &flags)) {
        println!("cargo::rustc-cfg={NEON_CFG}");
    }
}

include!("build/neon_flags.rs");
