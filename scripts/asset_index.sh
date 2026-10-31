#!/bin/sh
# Write asset-index.txt at the root of a content directory (ADR 0039).
#
#   scripts/asset_index.sh <content-dir>
#
# Hosts that cannot list their content (a web server, the Android APK) read
# this file to answer Assets::list, Assets::probe, and case-insensitive
# lookups. Run it on the directory served as the web asset root before
# deploying; scripts/android/build_apk.sh runs it on the packaged assets.
# Each line is `<size in bytes> <path>`, with paths relative to the root.
# Hidden files and directories are skipped.
set -eu

root=${1:?usage: scripts/asset_index.sh <content-dir>}
cd "$root"
tmp=asset-index.txt.tmp
{
  echo "# <size in bytes> <path>; written by scripts/asset_index.sh"
  find . -type f ! -name 'asset-index.txt*' ! -path '*/.*' |
    sed 's|^\./||' |
    LC_ALL=C sort |
    while IFS= read -r path; do
      size=$(wc -c <"$path" | tr -d ' ')
      printf '%s %s\n' "$size" "$path"
    done
} >"$tmp"
mv "$tmp" asset-index.txt
