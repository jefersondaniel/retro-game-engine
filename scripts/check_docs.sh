#!/usr/bin/env bash
set -euo pipefail

echo "checking generated docs freshness"
cargo run -p docs-generator -- check

echo "building Zola docs"
zola --root docs build

echo "docs checks passed"
