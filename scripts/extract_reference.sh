#!/usr/bin/env bash
set -euo pipefail
# Only documentation extraction uses the dated nightly. The orchestrator is stable.
export CARGO_BUILD_JOBS=2
cargo run -p docs-generator -- reference-extract
