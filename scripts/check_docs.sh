#!/usr/bin/env bash
set -euo pipefail

echo "extracting compiler API inventory (cached for unchanged API inputs)"
./scripts/extract_reference.sh
cargo run -p docs-generator -- reference-fixture

echo "checking generated docs freshness"
cargo run -p docs-generator -- check

echo "testing docs tooling and compiled snippets"
cargo test -p docs-generator
# Check every crate that supplies published Rust blocks, then compile both
# runnable snippet packages with their native launchers (including all tutorials).
cargo check -p minimal-game-snippet -p learning-paths-snippet \
  -p reference-core-snippet -p reference-audio-input-snippet
cargo check -p minimal-game-snippet -p learning-paths-snippet --features native --all-targets
# The course's checkpoints (docs/snippets/course/): desktop with the launcher,
# the browser library, and each checkpoint's own tests.
cargo check -p 'course-*' --features native --all-targets
cargo check -p 'course-*' --target wasm32-unknown-unknown --lib
cargo test -p 'course-*' --lib
# The snippets' own tests (the reference snippets check runtime results).
cargo test -p minimal-game-snippet -p learning-paths-snippet \
  -p reference-core-snippet -p reference-audio-input-snippet

echo "checking the prose the production verifier asserts on"
bash scripts/tests/production_source_checks.sh

echo "checking the versions the Vita guide names against the patches"
for patch in scripts/vita/patches/*.patch; do
  crate="$(basename "$patch" .patch)"
  grep -qxF "${crate%-*} = \"=${crate##*-}\"" docs/content/advanced/playstation-vita.md \
    || { echo "docs/content/advanced/playstation-vita.md does not name $crate" >&2; exit 1; }
done

echo "building Zola docs"
zola --root docs build
cargo run -p docs-generator -- reference-stage
python3 scripts/pack_tutorial_assets.py

echo "checking the built site's links against its base URL"
cargo run -p docs-generator -- site-check

if rg -q "Welcome to Zola" docs/public/examples/index.html; then
  echo "examples index rendered Zola's fallback page; set its section template" >&2
  exit 1
fi

if ! rg -q '<span style="color:' docs/public/examples/clear-color/index.html; then
  echo "syntax highlighting is missing from generated example source" >&2
  exit 1
fi

echo "docs checks passed"
