//! Tells the mixer whether it is built for 32-bit ARM with NEON.
//!
//! The mixer applies its near-unity gains in one of two forms that give the
//! same value for every sample (`src/audio/mix_arithmetic.rs`): a 64-bit
//! product, fewer instructions on a core without vectors, or 32-bit
//! products, which vectorise four samples at a time where 64-bit products
//! don't. On 32-bit ARM, Rust's stable compiler does not expose NEON to
//! `cfg(target_feature)`, so this script reads it from what cargo passes:
//! the `thumbv7neon` targets, or `+neon` in `-C target-feature`. A build
//! that enables NEON another way (`-C target-cpu`) gets the 64-bit form:
//! slower there, not different.

use std::env;

/// The `cfg` the mixer reads.
const NEON_CFG: &str = "mix_on_arm_neon";

/// What separates the flags in `CARGO_ENCODED_RUSTFLAGS`.
const FLAG_SEPARATOR: char = '\u{1f}';

fn main() {
    println!("cargo::rustc-check-cfg=cfg({NEON_CFG})");
    println!("cargo::rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target = env::var("TARGET").unwrap_or_default();
    let flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    if arch == "arm" && neon_enabled(&target, &flags) {
        println!("cargo::rustc-cfg={NEON_CFG}");
    }
}

/// Whether the target has NEON, or the last `neon` in `-C target-feature`
/// turns it on.
fn neon_enabled(target: &str, flags: &str) -> bool {
    let mut enabled = target.starts_with("thumbv7neon");
    let mut flags = flags.split(FLAG_SEPARATOR);
    while let Some(flag) = flags.next() {
        let features = match flag {
            "-C" | "--codegen" => flags
                .next()
                .and_then(|value| value.strip_prefix("target-feature=")),
            _ => flag
                .strip_prefix("-Ctarget-feature=")
                .or_else(|| flag.strip_prefix("--codegen=target-feature=")),
        };
        for feature in features
            .into_iter()
            .flat_map(|features| features.split(','))
        {
            match feature {
                "+neon" => enabled = true,
                "-neon" => enabled = false,
                _ => {}
            }
        }
    }
    enabled
}
