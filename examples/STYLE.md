# Example Style

Before adding examples, read the relevant directory READMEs first: `spec/references/README.md`, `spec/patterns/README.md`, `examples/README.md`, and host-shell READMEs such as `examples/wasm/README.md`.

## Rules

- Use neutral names such as `clear-color`, `sprite-basics`, or `audio-playback`.
- Put shared game logic in `examples/<name>/` and import the engine through `use engine::prelude::*`.
- Keep host-specific files as wrappers only. Prefer the shared wasm shell in `examples/wasm/` over per-example HTML.
- Start Rust example sources with a `//!` one-line summary that matches `package.metadata.example.description`.
- Treat `cfg` inside example game logic as a smell. Prefer host wrappers, Cargo features, or metadata flags.
- Record example metadata in the example crate's `Cargo.toml` under `[package.metadata.example]`.
- Use `public_docs = false` only for a format/product-specific compatibility fixture that should remain in the source tree but not appear in generated generic documentation inventories or the deployed gallery. Include an inline rationale comment.
- If a host flag is `false`, include a comment explaining why.

## Metadata Shape

```toml
[package.metadata.example]
name = "Clear Color"
description = "Clears the output to a fixed color."
category = "Basics"
public_docs = true
wasm = true
native = false   # Explain why.
libretro = false # Explain why.
android = false  # Explain why.
ios = false      # Explain why.
```
