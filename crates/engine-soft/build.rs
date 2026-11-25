//! Tells the crate whether it is being built for a 32-bit ARM target that
//! assumes NEON, so it can include its NEON assembly (`src/span/neon.rs`).
//!
//! The usual test, `cfg(target_feature = "neon")`, is never true on 32-bit ARM
//! with stable Rust (ADR 0089). What does say "this code may use NEON" there is
//! the target itself: the `thumbv7neon-*` triples. The assembly is Thumb-2 with
//! NEON, which is exactly what those triples build.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(engine_soft_neon)");
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.starts_with("thumbv7neon-") {
        println!("cargo::rustc-cfg=engine_soft_neon");
    }
    println!("cargo::rerun-if-changed=build.rs");
}
