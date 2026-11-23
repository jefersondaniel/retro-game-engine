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
# Each triple gets the NDK's C and C++ compilers, archiver and linker by name,
# unless the caller set its own. Without a C++ compiler the `cc` crate looks
# for `<triple prefix>-clang++`, which the NDK does not ship, so a dependency
# that builds C++ would fail.
# The NDK's C++ compiler is the default only when the caller chose none in any
# of the places `cc` looks, in its order: CXX_<triple> with hyphens, with
# underscores, TARGET_CXX, CXX. Setting CXX_<triple> ourselves when one of the
# later ones is set would put the NDK's compiler ahead of the caller's.
default_cxx() {
  local underscores="CXX_$1" hyphens="CXX_$2" compiler="$3"
  if [[ -z "${!underscores:-}" && -z "${TARGET_CXX:-}" && -z "${CXX:-}" ]] &&
    ! printenv "$hyphens" >/dev/null; then
    export "$underscores=$compiler"
  fi
}
armv7_clang="$toolchain/armv7a-linux-androideabi${ANDROID_API}-clang"
aarch64_clang="$toolchain/aarch64-linux-android${ANDROID_API}-clang"
export CC_thumbv7neon_linux_androideabi="${CC_thumbv7neon_linux_androideabi:-$armv7_clang}"
default_cxx thumbv7neon_linux_androideabi thumbv7neon-linux-androideabi "$armv7_clang++"
export AR_thumbv7neon_linux_androideabi="${AR_thumbv7neon_linux_androideabi:-$toolchain/llvm-ar}"
export CARGO_TARGET_THUMBV7NEON_LINUX_ANDROIDEABI_LINKER="${CARGO_TARGET_THUMBV7NEON_LINUX_ANDROIDEABI_LINKER:-$armv7_clang}"
export CC_armv7_linux_androideabi="${CC_armv7_linux_androideabi:-$armv7_clang}"
default_cxx armv7_linux_androideabi armv7-linux-androideabi "$armv7_clang++"
export AR_armv7_linux_androideabi="${AR_armv7_linux_androideabi:-$toolchain/llvm-ar}"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="${CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER:-$armv7_clang}"
export CC_aarch64_linux_android="${CC_aarch64_linux_android:-$aarch64_clang}"
default_cxx aarch64_linux_android aarch64-linux-android "$aarch64_clang++"
export AR_aarch64_linux_android="${AR_aarch64_linux_android:-$toolchain/llvm-ar}"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER:-$aarch64_clang}"

# With the NDK's clang wrapper the `cc` crate adds no instruction-set flags,
# and that clang alone builds ARM-mode code. `-mthumb -mfpu=neon` builds C as
# the Rust target does: Thumb-2, NEON and VFPv3 with 32 D registers, without
# VFPv4 (which a Cortex-A9 lacks). The caller's own flags are kept and the pair
# goes last. `cc` reads both spellings of the triple, underscores and then
# hyphens, so a hyphenated variable would come after the pair: bash cannot
# assign that name, so it is re-exported through `env` with the pair appended.
# Nothing in the workspace builds C for Android today; this holds for the first
# dependency that does.
c_flags_thumbv7neon="-mthumb -mfpu=neon"
export CFLAGS_thumbv7neon_linux_androideabi="${CFLAGS_thumbv7neon_linux_androideabi:+$CFLAGS_thumbv7neon_linux_androideabi }$c_flags_thumbv7neon"
export CXXFLAGS_thumbv7neon_linux_androideabi="${CXXFLAGS_thumbv7neon_linux_androideabi:+$CXXFLAGS_thumbv7neon_linux_androideabi }$c_flags_thumbv7neon"
hyphenated_flags=()
for name in CFLAGS_thumbv7neon-linux-androideabi CXXFLAGS_thumbv7neon-linux-androideabi; do
  if value="$(printenv "$name")"; then
    hyphenated_flags+=("$name=${value:+$value }$c_flags_thumbv7neon")
  fi
done

exec env ${hyphenated_flags[@]+"${hyphenated_flags[@]}"} cargo "$@"
