#!/usr/bin/env bash
set -euo pipefail

# The wasm-bindgen executable must be the version Cargo.lock resolves, as
# `cargo rge web` requires (ADR 0103). The gallery keeps its own build: its
# pages load wasm/<example>/wasm_example.js and one shared asset tree.
bindgen_version="$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"
if [ -z "${bindgen_version}" ]; then
  echo "Cargo.lock has no wasm-bindgen package." >&2
  exit 1
fi
if [ "$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }')" != "${bindgen_version}" ]; then
  echo "wasm-bindgen ${bindgen_version} is required (Cargo.lock). Install it with: cargo install wasm-bindgen-cli --version ${bindgen_version} --locked" >&2
  exit 1
fi

if ! rustup target list --installed | grep -qx "wasm32-unknown-unknown"; then
  echo "wasm32-unknown-unknown target is required. Install it with: rustup target add wasm32-unknown-unknown" >&2
  exit 1
fi

# DOCS_BASE_URL builds for another address than docs/config.toml's, such as
# a local preview under the same subpath as the deployed site.
zola --root docs build ${DOCS_BASE_URL:+--base-url "$DOCS_BASE_URL"}
cargo run -p docs-generator -- reference-stage
python3 scripts/pack_tutorial_assets.py

mkdir -p docs/public/wasm
mkdir -p docs/public/examples
rm -rf docs/public/examples/assets
cp -R examples/assets docs/public/examples/assets

report="docs/public/wasm/gallery-size-report.tsv"
printf "example\tpage_html_bytes\tsource_markdown_bytes\traw_wasm_bytes\twasm_gzip_bytes\tjs_bytes\n" > "${report}"

examples=("$@")
if [ "${#examples[@]}" -eq 0 ]; then
  # Process substitution hides the producer's exit status from `set -e`.
  # Capture successfully before splitting so a failed generator cannot deploy
  # a site with a header-only report and no runnable wasm artifacts.
  discovered_examples="$(cargo run -p docs-generator -- list-wasm)"
  if [[ -z "$discovered_examples" ]]; then
    echo "No wasm gallery examples were discovered." >&2
    exit 1
  fi
  mapfile -t examples <<< "$discovered_examples"
fi

for package in "${examples[@]}"; do
  crate_name="${package//-/_}"
  out_dir="docs/public/wasm/${package}"
  rm -rf "${out_dir}"
  mkdir -p "${out_dir}"

  echo "building wasm gallery artifact for ${package}"
  cargo build --release --target wasm32-unknown-unknown -p "${package}" --lib
  wasm-bindgen \
    --target web \
    --out-dir "${out_dir}" \
    --out-name wasm_example \
    "target/wasm32-unknown-unknown/release/${crate_name}.wasm"

  raw_wasm="${out_dir}/wasm_example_bg.wasm"
  js_file="${out_dir}/wasm_example.js"
  page_html="docs/public/examples/${package}/index.html"
  source_markdown="docs/content/examples/${package}.md"
  page_size="$(wc -c < "${page_html}")"
  source_size="$(wc -c < "${source_markdown}")"
  raw_size="$(wc -c < "${raw_wasm}")"
  gzip_size="$(gzip -c "${raw_wasm}" | wc -c)"
  js_size="$(wc -c < "${js_file}")"
  printf "%s\t%s\t%s\t%s\t%s\t%s\n" "${package}" "${page_size}" "${source_size}" "${raw_size}" "${gzip_size}" "${js_size}" >> "${report}"
done

echo "wrote ${report}"

# A full gallery is what gets deployed: check what its pages import and link
# against the files it really wrote. A build of named examples leaves the
# others' pages pointing at games it did not build, so it skips the check.
if [ "$#" -eq 0 ]; then
  cargo run -p docs-generator -- site-check
fi
