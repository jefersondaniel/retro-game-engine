---
id: platform-neutral-examples
applies_to: [framework, host-runner, helper]
related: []
---

# Pattern: Keep Examples Platform-Neutral

**Do.** Put shared example game logic in a neutral `examples/<feature-name>/` crate that uses only `engine::prelude::*` and the public `Game` API; keep reusable host shells centralized, such as `examples/wasm/`, and record per-example metadata.

**Avoid.** Naming or structuring an example around one host (`html5-*`, `desktop-*`, `libretro-*`) unless the example specifically teaches that host runner.

**Why.** Examples are part of the public API surface; host-specific examples teach users to fork game logic by platform and hide portability regressions until later.

**When it applies.** Any plan or implementation that adds or reshapes files under `examples/`, docs example metadata, wasm gallery shells, native launchers, mobile manifests, or libretro packaging.

**Origins.** Surfaced during `0001-html5-bootstrap`: `examples/html5-clear` was corrected to `examples/clear-color`, and per-example web boilerplate was moved to a shared `examples/wasm/` shell.

**Notes.** Follow `spec/references/bevy-examples.md` for example layout: shared Rust example first, shared static shells for host packaging, `//!` summary matching metadata, and per-host support flags. Generated wasm-bindgen output belongs under ignored build output, not source-controlled example directories.
