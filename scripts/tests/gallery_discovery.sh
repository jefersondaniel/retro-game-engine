#!/usr/bin/env bash
# Verify packaging aborts on failed/empty discovery without building Rust.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixture_root="$(mktemp -d "${TMPDIR:-/tmp}/gallery-discovery.XXXXXX")"
trap 'rm -rf "$fixture_root"' EXIT
mkdir -p "$fixture_root/bin" "$fixture_root/examples/assets" "$fixture_root/docs"
for command in zola wasm-bindgen; do
  printf '#!/usr/bin/env bash\nexit 0\n' > "$fixture_root/bin/$command"
done
cat > "$fixture_root/bin/rustup" <<'SH'
#!/usr/bin/env bash
echo wasm32-unknown-unknown
SH
cat > "$fixture_root/bin/cargo" <<'SH'
#!/usr/bin/env bash
if [[ "$*" != 'run -p docs-generator -- list-wasm' ]]; then
  echo 'unexpected build after failed discovery' >&2
  exit 99
fi
exit "$DISCOVERY_STATUS"
SH
chmod +x "$fixture_root/bin/"*
cd "$fixture_root"
for status in 1 0; do
  if PATH="$fixture_root/bin:$PATH" DISCOVERY_STATUS="$status" \
      bash "$repo_root/scripts/build_wasm_gallery.sh" > "$fixture_root/result.log" 2>&1; then
    echo "gallery accepted failed or empty discovery (producer exit $status)" >&2
    exit 1
  fi
done
echo 'gallery discovery regressions passed'
