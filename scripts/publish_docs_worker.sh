#!/usr/bin/env bash
# Deploy the docs site from a local checkout with your own `wrangler login`.
# The public site only shows releases (ADR 0029): this refuses to run unless
# HEAD is exactly a release tag (v*) with no local changes. Normal deploys
# happen in the Release workflow; use this to republish a release by hand.
set -euo pipefail

if ! tag="$(git describe --exact-match --tags --match 'v*' HEAD 2>/dev/null)"; then
  echo "Refusing to deploy: HEAD is not a release tag. Check out one first, for example: git switch --detach v0.2.0" >&2
  exit 1
fi
if [[ -n "$(git status --porcelain --untracked-files=no)" ]]; then
  echo "Refusing to deploy $tag: the checkout has local changes." >&2
  exit 1
fi
echo "Deploying the docs for $tag"

./scripts/build_wasm_gallery.sh

if command -v wrangler >/dev/null 2>&1; then
  wrangler deploy
else
  npx wrangler@latest deploy
fi
