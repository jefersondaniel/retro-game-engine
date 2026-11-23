#!/usr/bin/env bash
# Run cargo with the Android NDK linker and C toolchain configured (ADR 0024,
# ADR 0031, ADR 0089).
#
#   scripts/android/cargo.sh build --target thumbv7neon-linux-androideabi -p clear-color --features native --lib
#
# 32-bit ARM builds use `thumbv7neon-linux-androideabi`, which assumes NEON
# (ADR 0089); `aarch64-linux-android` is the 64-bit target. The NEON-free
# `armv7-linux-androideabi` stays configured for whoever asks for it
# explicitly, for example to measure what NEON changes. Only its Rust code
# is NEON-free: C that a crate builds with the NDK's clang, which defaults to
# NEON, can use NEON there too. Both 32-bit triples link with the same NDK
# clang, `armv7a-linux-androideabi<API>-clang`.
#
# The NDK is found through ANDROID_NDK_HOME, then the newest NDK under
# ANDROID_HOME/ndk (default ~/Android/Sdk). API level 22 (Android 5.1) is the
# minimum (ADR 0031); building against it keeps newer NDK symbols out.
set -euo pipefail

ANDROID_API="${ANDROID_API:-22}"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
ndk="${ANDROID_NDK_HOME:-}"
if [[ -z "$ndk" ]]; then
  ndk="$(find "$sdk/ndk" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | sort -V | tail -n 1 || true)"
fi
if [[ -z "$ndk" || ! -d "$ndk/toolchains/llvm/prebuilt" ]]; then
  echo "Android NDK not found. Set ANDROID_NDK_HOME or install one under $sdk/ndk." >&2
  exit 1
fi
toolchain="$(find "$ndk/toolchains/llvm/prebuilt" -mindepth 1 -maxdepth 1 -type d | head -n 1)/bin"

export ANDROID_NDK_HOME="$ndk"
# Each triple gets the NDK's C and C++ compilers by name: without CXX_<triple>
# the `cc` crate looks for `<triple prefix>-clang++`, which the NDK does not
# ship, so a dependency that builds C++ would fail.
armv7_clang="$toolchain/armv7a-linux-androideabi${ANDROID_API}-clang"
export CC_thumbv7neon_linux_androideabi="$armv7_clang"
export CXX_thumbv7neon_linux_androideabi="$armv7_clang++"
export AR_thumbv7neon_linux_androideabi="$toolchain/llvm-ar"
export CARGO_TARGET_THUMBV7NEON_LINUX_ANDROIDEABI_LINKER="$armv7_clang"
# With the NDK's clang wrapper the `cc` crate adds no instruction-set flags,
# and that clang alone builds ARM-mode code. `-mthumb -mfpu=neon` builds C as
# the Rust target does: Thumb-2, NEON and VFPv3 with 32 D registers, without
# VFPv4 (which a Cortex-A9 lacks). They go after the caller's own flags for
# the triple, which are kept. Nothing in the workspace builds C for Android
# today; this holds for the first dependency that does.
c_flags_thumbv7neon="-mthumb -mfpu=neon"
export CFLAGS_thumbv7neon_linux_androideabi="${CFLAGS_thumbv7neon_linux_androideabi:+$CFLAGS_thumbv7neon_linux_androideabi }$c_flags_thumbv7neon"
export CXXFLAGS_thumbv7neon_linux_androideabi="${CXXFLAGS_thumbv7neon_linux_androideabi:+$CXXFLAGS_thumbv7neon_linux_androideabi }$c_flags_thumbv7neon"
export CC_armv7_linux_androideabi="$armv7_clang"
export CXX_armv7_linux_androideabi="$armv7_clang++"
export AR_armv7_linux_androideabi="$toolchain/llvm-ar"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$CC_armv7_linux_androideabi"
export CC_aarch64_linux_android="$toolchain/aarch64-linux-android${ANDROID_API}-clang"
export CXX_aarch64_linux_android="$CC_aarch64_linux_android++"
export AR_aarch64_linux_android="$toolchain/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"

exec cargo "$@"
