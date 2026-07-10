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

echo "docs checks passed"
