#!/usr/bin/env bash
# Run cargo with the Android NDK linker and C toolchain configured (ADR 0031,
# ADR 0089, ADR 0103).
#
#   scripts/android/cargo.sh build --target thumbv7neon-linux-androideabi -p clear-color --features native --lib
#
# A thin wrapper over `cargo rge android-cargo`, run from this repository's
# own rge-cli (the command the `cargo rge` alias in .cargo/config.toml runs,
# named by manifest so it works from any folder). Arguments pass to cargo
# unchanged and its exit status is this script's.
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
exec cargo run -q --manifest-path "$repo_root/Cargo.toml" -p rge-cli --target host-tuple -- \
  android-cargo "$@"
