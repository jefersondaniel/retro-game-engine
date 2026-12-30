#!/usr/bin/env bash
# Build and package the example games for the PlayStation Vita (ADR 0106).
#
#   scripts/vita/build.sh                       # every example
#   scripts/vita/build.sh clear-color text-hud  # some of them
#   scripts/vita/build.sh --emulator [names]    # packages for Vita3K
#   scripts/vita/build.sh --list                # names and title ids
#
# Leaves one installable package an example in target/vita/<name>.vpk, or in
# target/vita-emulator/ with --emulator (under CARGO_TARGET_DIR when that is
# set). Nothing is installed or run.
#
# --emulator builds without NEON. Vita3K (0.2.1) skips NEON's 64-bit saturating
# add and subtract, which the compiler uses for ordinary code: `f64 %` and Ogg
# timestamps come out wrong there, with nothing but a log line to show for it.
# A console has those instructions, so packages for one keep NEON.
#
# Needs VitaSDK (https://vitasdk.org; install_sdk.sh gets the build this is
# tested with), found through VITASDK, and a nightly
# Rust with `rust-src`: the target is tier 3, so the standard library is built
# along with the game. RGE_VITA_TOOLCHAIN picks another nightly; the default
# is the one the workspace's docs are built with.
#
# A game's icon is `icon` in [package.metadata.rge.vita] of its Cargo.toml
# (settings.py says what it must be); without one the system shows its own.
# Reading it takes Python 3.11. A package holds the folders the game's `assets`
# list names, and the notices of the libraries in the program.
#
# Two libraries under rge-net need a small change to build for the console:
# patched_crates.py makes changed copies and a lock file for them.
#
# No other build of the workspace needs any of this.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
toolchain="${RGE_VITA_TOOLCHAIN:-nightly-2026-09-01}"
target=armv7-sony-vita-newlibeabihf
target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
out="$target_dir/vita"

# Every launcher, in the order their title ids were given. Add new ones at
# the end: an id that changes installs beside the old program.
examples=(
  clear-color bouncing-sprite text-hud sprite-animation palette-sprite
  blend-clip mesh-basics logical-viewport platform-scene
  custom-loader-sprite-sheet bitmap-font-mugen pcm-stream background-worker
  host-conformance two-player-link
)

fail() {
  echo "scripts/vita/build.sh: $*" >&2
  exit 1
}

title_id() {
  local index
  for index in "${!examples[@]}"; do
    if [[ "${examples[$index]}" == "$1" ]]; then
      printf 'RGEV%05d' "$((index + 1))"
      return
    fi
  done
  fail "no example named '$1' (--list shows them)"
}

if [[ "${1:-}" == --list ]]; then
  for name in "${examples[@]}"; do
    echo "$(title_id "$name") $name"
  done
  exit
fi

cpu_flags=
if [[ "${1:-}" == --emulator ]]; then
  shift
  out="$target_dir/vita-emulator"
  cpu_flags=" -C target-feature=-neon"
fi

wanted=("$@")
[[ ${#wanted[@]} -gt 0 ]] || wanted=("${examples[@]}")
for name in "${wanted[@]}"; do
  title_id "$name" >/dev/null
done

[[ -n "${VITASDK:-}" ]] || fail "set VITASDK to the VitaSDK folder"
[[ -x "$VITASDK/bin/arm-vita-eabi-gcc" ]] || fail "no compiler in $VITASDK/bin"
export PATH="$VITASDK/bin:$PATH"

# Checked before the build, which takes minutes.
declare -A icons
for name in "${wanted[@]}"; do
  icons[$name]="$(python3 "$repo_root/scripts/vita/settings.py" icon "$repo_root/examples/$name/Cargo.toml")"
done

# Before RUSTFLAGS, whose nightly options stop the stable cargo it runs.
patched="$("$repo_root/scripts/vita/patched_crates.py" "$target_dir/vita-crates")"
mapfile -t patched <<<"$patched"

flags=()
for name in "${wanted[@]}"; do
  flags+=(--example "vita_${name//-/_}")
done
# simd-adler32 (under the PNG decoder) turns its NEON code on for a nightly
# compiler, and on 32-bit ARM that code needs this feature. Set here and not in
# a Cargo config, so it reaches this build only.
export RUSTFLAGS="${RUSTFLAGS:-} -Zcrate-attr=feature(stdarch_arm_neon_intrinsics)$cpu_flags"
# For the C and assembly in ring, under rge-net.
export CC_armv7_sony_vita_newlibeabihf=arm-vita-eabi-gcc AR_armv7_sony_vita_newlibeabihf=arm-vita-eabi-ar
# Relative, as the linker runs at the repository root: RUSTFLAGS splits at spaces.
RUSTFLAGS+=" -C link-arg=-Wl,-T,scripts/vita/sce-data-room.ld"
cd "$repo_root"
cargo "+$toolchain" build --release --locked -p rge-vita "${flags[@]}" "${patched[@]}" \
  --target "$target" -Z build-std=std,panic_abort

work="$(mktemp -d "$target_dir/vita-package.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
cat LICENSE-MIT LICENSE-APACHE >"$work/LICENSES.txt"
# Without RUSTFLAGS, for the same reason.
env -u RUSTFLAGS python3 scripts/third_party_notices.py -p rge-vita --edges normal,dev --target "$target" \
  --vitasdk "$VITASDK" >"$work/THIRD-PARTY-NOTICES.txt"
for name in "${wanted[@]}"; do
  elf="$target_dir/$target/release/examples/vita_${name//-/_}"
  [[ -f "$elf" ]] || elf="$elf.elf"
  arm-vita-eabi-strip -g "$elf" -o "$work/game.elf"
  vita-elf-create "$work/game.elf" "$work/game.velf" >/dev/null
  # -s: the program asks for no extended permissions, so a player need not
  # allow "unsafe homebrew" to install it.
  vita-make-fself -s -c "$work/game.velf" "$work/eboot.bin" >/dev/null
  vita-mksfoex -s TITLE_ID="$(title_id "$name")" "rge $name" "$work/param.sfo"
  # The games name their assets by repository path, so they keep it.
  contents=(
    -a "$work/LICENSES.txt=LICENSES.txt"
    -a "$work/THIRD-PARTY-NOTICES.txt=THIRD-PARTY-NOTICES.txt"
  )
  if [[ -n "${icons[$name]}" ]]; then
    contents+=(-a "${icons[$name]}=sce_sys/icon0.png")
  fi
  python3 scripts/vita/settings.py files "examples/$name/Cargo.toml" >"$work/files.txt"
  while IFS= read -r file; do
    contents+=(-a "$file")
  done <"$work/files.txt"
  vita-pack-vpk -s "$work/param.sfo" -b "$work/eboot.bin" "${contents[@]}" \
    "$out/$name.vpk" >/dev/null
  echo "$(title_id "$name") $out/$name.vpk"
done
