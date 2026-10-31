#!/usr/bin/env bash
# Run cargo with the Android NDK linker and C toolchain configured (ADR 0024,
# ADR 0031).
#
#   scripts/android/cargo.sh build --target armv7-linux-androideabi -p clear-color --features native --lib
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
export CC_armv7_linux_androideabi="$toolchain/armv7a-linux-androideabi${ANDROID_API}-clang"
export AR_armv7_linux_androideabi="$toolchain/llvm-ar"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$CC_armv7_linux_androideabi"
export CC_aarch64_linux_android="$toolchain/aarch64-linux-android${ANDROID_API}-clang"
export AR_aarch64_linux_android="$toolchain/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"

exec cargo "$@"
