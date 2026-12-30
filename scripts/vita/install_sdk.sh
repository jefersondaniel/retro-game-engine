#!/usr/bin/env bash
# Install the VitaSDK build this repository is tested with (ADR 0106).
#
#   scripts/vita/install_sdk.sh ~/vitasdk
#   export VITASDK=~/vitasdk
#
# Downloads one release of https://github.com/vitasdk/autobuilds, refuses it
# unless its SHA-256 is the one below, and unpacks it into a folder that does
# not exist yet. x86_64 Linux only. To move to a newer release, change the
# three values together and run the examples again.
set -euo pipefail

release=sdk-snapshot-20261226.1046.1
archive=vitasdk-x86_64-linux-gnu-2026-12-26_13-29-54.tar.bz2
sha256=e6fcf05efed3d9c1680f30fa47b367ec37d68dde6b6141a6e50213c1408fdf18

fail() {
  echo "scripts/vita/install_sdk.sh: $*" >&2
  exit 1
}

[[ $# -eq 1 ]] || fail "name the folder to install into"
[[ ! -e "$1" ]] || fail "$1 exists already"
[[ "$(uname -s)-$(uname -m)" == Linux-x86_64 ]] || fail "this release is for x86_64 Linux"

work="$(mktemp -d "$1.XXXXXX")"
trap 'rm -rf "$work"' EXIT
curl --fail --silent --show-error --location --retry 3 --output "$work/$archive" \
  "https://github.com/vitasdk/autobuilds/releases/download/$release/$archive"
echo "$sha256  $work/$archive" | sha256sum --check --quiet || fail "the download is not the expected file"
tar -xjf "$work/$archive" -C "$work"
mv "$work/vitasdk" "$1"
echo "VitaSDK is in $1"
