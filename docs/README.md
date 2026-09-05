# Documentation Site

The public documentation is a Zola site. Public content lives under the approved
roots: `/quick-start`, `/concepts`, `/examples`, `/advanced`, `/tutorials`, and
`/reference`. Plan `0035` adds the last two while preserving existing routes.

Useful commands:

```bash
cargo run -p docs-generator -- generate
cargo run -p docs-generator -- check
zola --root docs serve
zola --root docs build
./scripts/check_docs.sh
./scripts/publish_docs_worker.sh
```

Runnable wasm gallery artifacts are deployment output, not source. Build them
with:

```bash
./scripts/build_wasm_gallery.sh
```

The script writes generated wasm-bindgen files under `docs/public/wasm/` after a
Zola build and mirrors committed `examples/assets/` into
`docs/public/examples/assets/` so root-relative example asset paths keep working.

The public site is deployed as the Cloudflare Worker `retro-game-engine`.
`wrangler.jsonc` points the Worker static assets binding at `docs/public`; the
manual `Docs Worker Deploy` GitHub Actions workflow builds the full gallery and
runs `wrangler deploy`.
