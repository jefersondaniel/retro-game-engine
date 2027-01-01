#!/usr/bin/env bash
# Build and package games for the PlayStation Vita (ADR 0106, ADR 0114).
#
#   scripts/vita/build.sh                       # every example of this repository
#   scripts/vita/build.sh clear-color text-hud  # some of them
#   scripts/vita/build.sh --list                # their names and title ids
#
#   scripts/vita/build.sh --game ../my-game                  # a game of its own
#   scripts/vita/build.sh --game ../my-game -p my-game-vita  # its Vita package
#   scripts/vita/build.sh --game ../my-game -- --features x  # more for Cargo
#
# What follows `--` goes to `cargo metadata` and `cargo tree` too, so it can only choose
# features or configuration. CARGO_BUILD_JOBS and the like are read as usual.
#
# Leaves one installable package a game in target/vita/<name>.vpk (under
# CARGO_TARGET_DIR when that is set; a game's own target folder otherwise).
# Nothing is installed or run.
#
# A game of its own is any package whose `main` calls `engine_vita::run` or
# `run_from`. It builds with its own Cargo.lock and release profile. Its title id,
# name, icon and files are in [package.metadata.rge] of its Cargo.toml, and
# settings.py says how. The program is taken with its symbols, whatever the profile
# says: VitaSDK's tools need them to make the console's format and leave them out.
#
# The Vita3K emulator (0.2.1) skips NEON's 64-bit saturating add and subtract,
# which the compiler uses for ordinary code: `f64 %` and Ogg timestamps come out
# wrong there, with nothing but a log line to show for it. Test with a Vita3K
# that has them: https://github.com/jefersondaniel/Vita3K/tree/dynarmic-vqadd-vqsub-64
#
# Needs VitaSDK (https://vitasdk.org; install_sdk.sh gets the build this is
# tested with), found through VITASDK, and a nightly
# Rust with `rust-src`: the target is tier 3, so the standard library is built
# along with the game. RGE_VITA_TOOLCHAIN picks another nightly; the default
# is the one the workspace's docs are built with. Python 3.11 reads the settings.
#
# A package also holds the notices of the libraries in the program.
#
# Two libraries under rge-net need a small change to build for the console:
# patched_crates.py makes changed copies, for a game that links them.
#
# No other build of the workspace needs any of this.
set -euo pipefail

# Without symbolic links, as the compiler writes them: see `private` below.
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"
toolchain="${RGE_VITA_TOOLCHAIN:-nightly-2026-09-01}"
target=armv7-sony-vita-newlibeabihf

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

# What to build: a workspace, Cargo's choice of programs there, and for each program
# its package, manifest, file, title id, name and version.
names=() manifests=() elves=() title_ids=() labels=() versions=()
extra=()
if [[ "${1:-}" == --game ]]; then
  [[ $# -ge 2 ]] || fail "--game needs the game's folder"
  [[ -f "$2/Cargo.toml" ]] || fail "no Cargo.toml in $2"
  workspace="$(cd "$2" && pwd -P)"
  shift 2
  package=()
  while [[ $# -gt 0 ]]; do
    case "$1" in
      -p) [[ $# -ge 2 ]] || fail "-p needs a package"; package=("$2"); shift 2 ;;
      --) shift; extra=("$@"); break ;;
      *) fail "unknown argument '$1' after --game" ;;
    esac
  done
  settings="$(python3 "$repo_root/scripts/vita/settings.py" program "$workspace" "${package[@]}")"
  { read -r name; read -r program; read -r manifest; read -r game_target
    read -r title_id; read -r label; read -r version; } <<<"$settings"
  target_dir="${CARGO_TARGET_DIR:-$game_target}"
  names=("$name") manifests=("$manifest") title_ids=("$title_id") labels=("$label") versions=("$version")
  elves=("$target_dir/$target/release/$program")
  packages=(-p "$name")
  build=(-p "$name" --bin "$program")
else
  workspace="$repo_root"
  target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
  wanted=("$@")
  [[ ${#wanted[@]} -gt 0 ]] || wanted=("${examples[@]}")
  # The launchers are examples of rge-vita, so Cargo builds what it is tested with.
  packages=(-p rge-vita --dev)
  build=(-p rge-vita)
  for name in "${wanted[@]}"; do
    title_ids+=("$(title_id "$name")")
    names+=("$name")
    manifests+=("$repo_root/examples/$name/Cargo.toml")
    labels+=("rge $name")
    versions+=(01.00)
    elves+=("$target_dir/$target/release/examples/vita_${name//-/_}")
    build+=(--example "vita_${name//-/_}")
  done
fi
mkdir -p "$target_dir"
target_dir="$(cd "$target_dir" && pwd -P)"
out="$target_dir/vita"

[[ -n "${VITASDK:-}" ]] || fail "set VITASDK to the VitaSDK folder"
[[ -x "$VITASDK/bin/arm-vita-eabi-gcc" ]] || fail "no compiler in $VITASDK/bin"
export PATH="$VITASDK/bin:$PATH"

work="$(mktemp -d "$target_dir/vita-package.XXXXXX")"
trap 'rm -rf "$work"' EXIT

# Checked before the build, which takes minutes.
icons=()
for index in "${!names[@]}"; do
  icons+=("$(python3 "$repo_root/scripts/vita/settings.py" icon "${manifests[$index]}")")
  python3 "$repo_root/scripts/vita/settings.py" files "${manifests[$index]}" >"$work/files-$index.txt"
done

# As typed, for the notices: `extra` gets this script's own arguments too.
given=""
[[ ${#extra[@]} -eq 0 ]] || given="$(printf '%q ' "${extra[@]}")"
# One Cargo for everything, so that all of it sees the same crates.
export RUSTUP_TOOLCHAIN="$toolchain"
patched="$("$repo_root/scripts/vita/patched_crates.py" --out "$target_dir/vita-crates" \
  --workspace "$workspace" "${packages[@]}" -- "${extra[@]}")"
[[ -z "$patched" ]] || mapfile -t -O "${#extra[@]}" extra <<<"$patched"

# simd-adler32 (under the PNG decoder) turns its NEON code on for a nightly
# compiler, and on 32-bit ARM that code needs this feature. Set here and not in
# a Cargo config, so it reaches this build only. The variable splits at a byte no path
# has, unlike RUSTFLAGS, whose flags it replaces.
separator=$'\x1f'
flags="${RUSTFLAGS:+${RUSTFLAGS// /$separator}$separator}"
flags+="-Zcrate-attr=feature(stdarch_arm_neon_intrinsics)"
flags+="$separator-Clink-arg=-Wl,-T,$repo_root/scripts/vita/sce-data-room.ld"
# A panic names its source file on the player's screen. Leave out the folders of this
# computer, which can hold a person's name: what stays starts at a crate's own folder or at
# the game's. The last match counts, so the general ones are first.
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
game_root="$(git -C "$workspace" rev-parse --show-toplevel 2>/dev/null || echo "$workspace")"
home="$(cd "$HOME" && pwd -P)"
listed="$(python3 "$repo_root/scripts/vita/settings.py" folders "$workspace" "${extra[@]}")"
mapfile -t crates <<<"$listed"
private=("$HOME" "$home" "$cargo_home" "$repo_root" "$game_root" "$workspace" "$target_dir" "${crates[@]}")
flags+="$separator--remap-path-prefix=$HOME=~$separator--remap-path-prefix=$home=~"
for folder in "${crates[@]}" "$repo_root" "$game_root" "$workspace" "$target_dir" "$target_dir/vita-crates" \
  "$(rustc --print sysroot)/lib/rustlib/src/rust" \
  "$cargo_home"/registry/src/* "$cargo_home"/git/checkouts/*/*; do
  flags+="$separator--remap-path-prefix=$folder="
done
(
  cd "$workspace"
  # For the C and assembly in ring, under rge-net.
  export CC_armv7_sony_vita_newlibeabihf=arm-vita-eabi-gcc AR_armv7_sony_vita_newlibeabihf=arm-vita-eabi-ar
  # Rust strips by asking the linker to, which refuses while it keeps relocations.
  export CARGO_PROFILE_RELEASE_STRIP=none
  # The error screen, saving after a panic and a worker that may fail need unwinding.
  export CARGO_PROFILE_RELEASE_PANIC=unwind
  CARGO_ENCODED_RUSTFLAGS="$flags" CARGO_TARGET_DIR="$target_dir" \
    cargo build --release --locked "${build[@]}" "${extra[@]}" --target "$target" -Z build-std=std,panic_abort
)

mkdir -p "$out"
# Programs that hold a path of this computer all the same. It can be in a library that the
# developer cannot change, so it is no error.
leaks=()
cat "$repo_root/LICENSE-MIT" "$repo_root/LICENSE-APACHE" >"$work/LICENSES.txt"
for index in "${!names[@]}"; do
  name="${names[$index]}"
  elf="${elves[$index]}"
  [[ -f "$elf" ]] || elf="$elf.elf"
  linked=(-p "$name")
  [[ "$workspace" != "$repo_root" ]] || linked=(-p rge-vita -p "$name")
  python3 "$repo_root/scripts/third_party_notices.py" --workspace "$workspace" "${linked[@]}" \
    --target "$target" --vitasdk "$VITASDK" --build-arguments="${given% }" -- "${extra[@]}" >"$work/THIRD-PARTY-NOTICES.txt"
  # Only the debug symbols: vita-elf-create needs the others.
  arm-vita-eabi-strip -g "$elf" -o "$work/game.elf"
  for folder in "${private[@]}"; do
    # One name after the root, such as /root, is also in a program by chance.
    [[ "$folder" == /*/* ]] || continue
    grep -qaF -- "$folder" "$work/game.elf" || continue
    found="$(LC_ALL=C grep -aoP -m 1 -- "\Q$folder\E[\w./~-]*" "$work/game.elf" || true)"
    leaks+=("$name: ${found%%$'\n'*}")
    break
  done
  vita-elf-create "$work/game.elf" "$work/game.velf" >/dev/null
  # -s: the program asks for no extended permissions, so a player need not
  # allow "unsafe homebrew" to install it.
  vita-make-fself -s -c "$work/game.velf" "$work/eboot.bin" >/dev/null
  # ATTRIBUTE2: 12 asks for 365 MiB of main memory in place of the usual 256. Images
  # go there when video memory is full. Written here so that the tool's own default
  # does not decide it (ADR 0114).
  vita-mksfoex -d ATTRIBUTE2=12 -s TITLE_ID="${title_ids[$index]}" -s APP_VER="${versions[$index]}" \
    "${labels[$index]}" "$work/param.sfo"
  contents=(-a "$work/THIRD-PARTY-NOTICES.txt=THIRD-PARTY-NOTICES.txt")
  # The licence of the engine and its examples. What a game's is, is not ours to say.
  [[ "$workspace" != "$repo_root" ]] || contents+=(-a "$work/LICENSES.txt=LICENSES.txt")
  if [[ -n "${icons[$index]}" ]]; then
    contents+=(-a "${icons[$index]}=sce_sys/icon0.png")
  fi
  # A game names its files by path from its content folder, so they keep that path.
  while IFS= read -r file; do
    contents+=(-a "$file")
  done <"$work/files-$index.txt"
  vita-pack-vpk -s "$work/param.sfo" -b "$work/eboot.bin" "${contents[@]}" \
    "$out/$name.vpk" >/dev/null
  echo "${title_ids[$index]} $out/$name.vpk"
done
# Last, so that Cargo's output does not hide it.
if [[ ${#leaks[@]} -gt 0 ]]; then
  {
    echo
    echo "warning: a path of this computer is in the program, where players can find it:"
    printf '  %s\n' "${leaks[@]}"
    echo "It comes from your code, such as env!(\"CARGO_MANIFEST_DIR\"), or from a dependency or"
    echo "a C library that keeps the path it was built at. The package works all the same."
  } >&2
fi
