---
id: split-large-source-files
applies_to: [framework, host-runner, helper]
related: []
---

# Pattern: Split Large Source Files

**Do.** Keep source files cohesive; when adding meaningful behavior to a file approaching ~800 lines or already mixing responsibilities, extract named modules and give each non-trivial file a `//!` orientation comment covering purpose, boundaries, key types/functions, and target constraints.

**Avoid.** Appending new systems to thousand-line files or scattering tiny single-item files with no module narrative.

**Why.** Oversized files overload agents and reviewers, hide cross-target invariants, and make targeted edits risky; purposeful module boundaries plus upfront orientation comments make code easier to search even when spread across more files.

**When it applies.** Any plan or implementation that adds or materially changes Rust source, especially `crates/**/src/*.rs`, `examples/**/src/*.rs`, files above ~700 lines, or files gaining a second responsibility.

**Origins.** Surfaced during workflow maintenance after `crates/engine-core/src/lib.rs` and `crates/engine-wasm/src/lib.rs` grew past a thousand lines.

**Notes.** Mention this pattern in the PR description when decomposition is part of scope; self-review should flag changes that grow large files without reducing responsibility boundaries.
