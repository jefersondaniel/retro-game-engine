#!/usr/bin/env bash
# Run cargo with the Android NDK linker and C toolchain configured (ADR 0031,
# ADR 0089, ADR 0103).
#
#   scripts/android/cargo.sh build --target thumbv7neon-linux-androideabi -p clear-color --features native --lib
#
# A thin wrapper over `cargo rge android-cargo`, run from this repository's
# own rge-cli (named by manifest, so it works from any folder). Arguments
# pass to cargo unchanged and its exit status is this script's.
#
# 32-bit ARM builds use `thumbv7neon-linux-androideabi`, which assumes NEON
# (ADR 0089); `aarch64-linux-android` is the 64-bit target. The NEON-free
# `armv7-linux-androideabi` stays configured for whoever asks for it
# explicitly. Each triple gets the NDK's clang, clang++, llvm-ar and linker
# unless the caller set its own, and thumbv7neon C gets `-mthumb -mfpu=neon`
# last in both spellings of CFLAGS/CXXFLAGS (the rules are in
# tools/rge-cli/src/android/ndk_env.rs).
#
# The NDK is found through ANDROID_NDK_HOME, then ANDROID_NDK_ROOT, then the
# newest NDK under ANDROID_HOME/ndk (ANDROID_SDK_ROOT, else the Android Studio
# default). ANDROID_API (default 22, Android 5.1, the minimum of ADR 0031)
# picks the API level to link against; linking against 22 keeps newer NDK
# symbols out.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# The tool is built for this machine without the caller's Rust flags, which
# are meant for the Android build (an Android-only link argument would break
# the host link): an empty CARGO_ENCODED_RUSTFLAGS overrides RUSTFLAGS and
# every rustflags of Cargo's config ([build], [target.<host>]). It then runs
# with the caller's environment unchanged, so the Android build gets them.
# Its path comes from Cargo's JSON messages, read with Python so that any
# path (spaces, quotes) works.
tool="$(env -u RUSTFLAGS -u CARGO_BUILD_RUSTFLAGS CARGO_ENCODED_RUSTFLAGS= \
  cargo build -q --manifest-path "$repo_root/Cargo.toml" -p rge-cli --target host-tuple \
  --message-format=json-render-diagnostics |
  python3 -c '
import json, sys
executable = ""
for line in sys.stdin:
    try:
        message = json.loads(line)
    except ValueError:
        continue
    if (message.get("reason") == "compiler-artifact"
            and message.get("target", {}).get("name") == "cargo-rge"
            and message.get("executable")):
        executable = message["executable"]
print(executable)
')"
if [[ -z "$tool" ]]; then
  echo "scripts/android/cargo.sh: building rge-cli failed or did not report its executable" >&2
  exit 1
fi
exec "$tool" android-cargo "$@"
