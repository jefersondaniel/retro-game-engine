---
id: 0034
title: Stabilize host contracts and authoring guidance
layer: framework
locked_decisions: []
---

# Stabilize host contracts and authoring guidance

## Context

The active user goal alternates review and fixes using PR #1 comments until the existing engine provides a stable base for new platforms, including developer ergonomics. A second review at `7e2cb0e` published seven issues in review `5122641529`. This leaf restores existing approved behavior rather than introducing platform features. Anchors: guide §1 loading/audio/reset, §6 Assets and AudioBackend, Appendix B; plans `0013.01`, `0015`, `0023`, `0025`, `0033`; constitution §§3–8.

## Locked Decisions

No new locked decisions. Keep plan `0015`'s default-loader registry participation, duplicate rejection, typed output routing, asynchronous dependencies and wasm built-in MP3 optimization. Do not weaken the approved contract into documentation of the incomplete implementation. Preserve existing pause/resume/parameter and lower-cap reset semantics.

## Proposed Approach

1. Normalize wasm resident playback position under its old loop mode before mode changes, including paused updates. Test loop-to-one-shot transport.
2. Make core parameter updates failure-atomic and document the same expectation for backend implementations. Verify original group membership and resumed parameters on backend rejection.
3. Revalidate retained image/palette dimensions at reset. Mark unsupported resources failed/non-drawable with contextual diagnostics as already required for variants by `0013.01`; validate new variant creation/update against refreshed caps. Keep native/browser context recreation itself deferred.
4. Finish default-loader registry/dispatch participation from `0015`: defaults and custom typed payload loaders share selection rules, generic root/dependency loads work consistently, dedicated built-in handles still use subsystem installs, and only the selected built-in MP3 route uses browser URL streaming. Keep no-blocking dependent reservations and owner isolation intact. Split cohesive dispatch helpers from large request code where needed.
5. Repair Appendix B's full install order, configuration and host-owned GPU reset explanation. Add a checked no-device recipe fixture rather than trusting prose alone.
6. Parse metadata comment markers outside quoted strings; keep the deliberately limited dependency-free parser and its existing diagnostics.
7. Refresh roadmap implementation facts and sequencing; retain meaningful deferrals in the backlog.

## Review

General/plan trace: all changes repair documented requirements; actual platform implementations, shared backend extraction and new public loading policy remain out of scope. Clean-code: narrow facade edits, cohesive registry adapters/tests, `//!` comments for new Rust modules per `split-large-source-files`. Portability: worker payloads remain pure `Send` data; wasm routing must honor selected loader identity; libretro dependencies stay queued rather than recursively waited on. Performance: default registry construction happens once, loop normalization is constant time, caps scans occur only during reset. Ergonomics: dedicated and generic loader paths match the guide; failed operations preserve prior state; host recipes show actual APIs. Existing `spec/references/macroquad.md` loader/host layering and Godot `fa6cad2` GLES3 CPU-mirror/reset reference remain advisory anchors, not new architecture.

## Verification

Use sequential `CARGO_BUILD_JOBS=2` commands. Reproduce and regress all seven issues through focused tests: audio transport/spy backend, lower-cap extraction, default/custom loader selection and dependencies, no-device host initialization/prepare, quoted metadata. Run workspace tests, format, docs synchronization, native/wasm workspace and Android/libretro compile checks. Review changed paths independently, publish commits, and reply to each registered issue with actual evidence. Existing browser shutdown checks remain valid unless their implementation changes; new browser transport tests should distinguish pure math from real playback observations. Final readiness requires another review with no unresolved prerequisite blockers; CI alone is not sufficient.

## Pre-Merge Verification and Readiness Audit

All seven registered findings are implemented. The loader changes preserve the
approved registry participation, duplicate policy, nonblocking dependencies and
selected-loader MP3 route. Generic payload handles and dedicated installed
handles share decoding selection while retaining distinct typed stores and
lifetimes; binary wrappers share one reservation. The guide now makes this
existing type distinction explicit rather than calling incompatible handles
aliases.

- Tested: full workspace suite, including 225 core, 83 shared GL, 113 native,
  99 wasm and 13 docs-generator unit tests, plus example and documentation tests.
  New tests exercise default/custom/root/dependency loading, binary fallback,
  failed backend updates, lower-cap image/palette/atlas state, complete host
  preparation with queued audio, and quoted metadata comment markers.
- Browser tested: Chrome/SwiftShader with a controlled clock and scheduling,
  actual WebAudio nodes. Loop-to-one-shot transitions resume at 0.25 seconds
  when changed while paused and 0.5 seconds when changed live; contexts close
  on quit. This verifies requested browser source offsets, not audible hardware
  timing or cross-browser behavior.
- Checked: formatting, workspace/native builds, wasm workspace, Android mobile
  seam, libretro workspace, generated documentation freshness, all three shell
  regression surfaces including the 17 production source assertions.
- Independent final reviews: audio changes, registry routing/ownership, reset
  state/extraction, and authoring guidance reviewed by separate reviewers.
  No unresolved implementation blocker remained. An inferred constructor-effect
  issue was rejected against the existing frame/reset-only contract, which is
  now explicit on FrameContext rather than silently broadening host behavior.
- Requirement trace: PR review/fix registry maintained for both rounds; all
  defects receive pushed-commit replies. Developer ergonomics is checked through
  the corrected host recipe/fixture, explicit generic versus installed handle
  guidance, metadata authoring, and current roadmap/backlog sequencing.
- Platform readiness: the common framework and implemented native/wasm hosts
  provide the tested baseline for new mobile/libretro plans. Actual context
  recreation, physical target devices, iOS compilation, broader browser audio
  automation, and shared executor extraction remain explicitly scoped future
  work. No claim is made that the unimplemented hosts already run games. Zola
  is unavailable locally; rendered docs are covered by the PR Docs workflow.

The completion criterion is no known unresolved prerequisite defect after the
review/fix passes and verification above, with published fixes and green checks
at the final PR head. This is permission to start the next platform's normal
planning/implementation workflow, not a claim that arbitrary programs cannot
expose further bugs or that all backlog features are implemented.
