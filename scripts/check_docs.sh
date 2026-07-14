#!/usr/bin/env bash
set -euo pipefail

echo "checking generated docs freshness"
cargo run -p docs-generator -- check

echo "testing docs tooling and compiled snippets"
cargo test -p docs-generator
cargo check -p minimal-game-snippet
cargo check -p minimal-game-snippet --features native

echo "building Zola docs"
zola --root docs build

if rg -q "Welcome to Zola" docs/public/examples/index.html; then
  echo "examples index rendered Zola's fallback page; set its section template" >&2
  exit 1
fi

if ! rg -q '<span style="color:' docs/public/examples/clear-color/index.html; then
  echo "syntax highlighting is missing from generated example source" >&2
  exit 1
fi

echo "docs checks passed"
