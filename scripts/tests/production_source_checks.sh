#!/usr/bin/env bash
# Exercise the production verifier's source assertions without Cargo or devices.
# Execute the original shell arguments so this test cannot drift into a second
# copy of those assertions. Every check runs, so one stale check can't hide a
# real failure behind it; the script fails at the end if any of them did.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
log_dir="$(mktemp -d "${TMPDIR:-/tmp}/production-source-checks.XXXXXX")"
trap 'rm -rf "$log_dir"' EXIT
cd "$repo_root"
checked=0
failed=0
run_source_check() {
  local surface="$1" log="$3" script="$4"
  if ! bash -c "$script" > "$log" 2>&1; then
    cat "$log" >&2
    echo "production source assertion failed: $surface" >&2
    failed=$((failed + 1))
    return 0
  fi
  checked=$((checked + 1))
}
# Source checks use a single-quoted multiline final argument terminated on its
# own line. Preserve that call verbatim, including embedded shell quoting.
awk '
  /^run_source_check \\$/ { active = 1 }
  active { print }
  active && /^\047$/ { active = 0 }
' scripts/verify_production_desktop.sh > "$log_dir/checks.sh"
source "$log_dir/checks.sh"
(( failed == 0 )) || { echo "production source checks: $checked passed, $failed failed" >&2; exit 1; }
(( checked > 0 )) || { echo 'No production source checks were discovered.' >&2; exit 1; }
echo "production source checks passed: $checked"
