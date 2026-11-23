// How `build.rs` reads NEON from the target and cargo's flags; included by
// it and by `src/build_script_tests.rs`, which tests it.

/// What separates the flags in `CARGO_ENCODED_RUSTFLAGS`.
const FLAG_SEPARATOR: char = '\u{1f}';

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
