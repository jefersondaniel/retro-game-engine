#!/usr/bin/env bash
set -euo pipefail

./scripts/build_wasm_gallery.sh

if command -v wrangler >/dev/null 2>&1; then
  wrangler deploy
else
  npx wrangler@latest deploy
fi
