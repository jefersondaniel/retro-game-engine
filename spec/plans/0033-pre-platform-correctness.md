---
id: 0033
title: Repair pre-platform engine review findings
layer: framework
locked_decisions:
  - "Scope: repair the sixteen PR review threads without new host runtimes or broad backend extraction"
  - "Binary unload: expose Assets::unload_binary(BinaryAsset) with generic unload semantics"
---

# Repair pre-platform engine review findings

## Context

The overall PR #1 review at `9f60b96` found sixteen actionable defects, published in review `5122553257`. The user requested publication followed by implementation and previously delegated routine solution choices. Guide §1 resource lifetime/loading/audio/host contracts, §§3.1–3.2 image and mutation examples, §3.10 text, and §6 Assets/AudioBackend are the anchors. Constitution §§1–8 remain unchanged.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Repair scope | Sixteen posted defects; deterministic regression CI included; backend extraction and new runtimes deferred | User approved fixing the reported findings after publication. |
| 2 | Binary unload | `Assets::unload_binary(BinaryAsset)` delegates to owner-scoped generic unload | Implements the explicit unload solution accepted with the findings, using the user's delegated choice of routine API naming. |

## Proposed Approach

1. Validate public RGBA and PCM payloads at subsystem acceptance seams, including async install.
2. Close native dependency reservations before joining startup workers on every error path.
3. End wasm RAF ownership on quit/error/scheduling failure; tear down active audio and owned event listeners.
4. Share glyph placement/preflight bounds and fail unsupported placement without panic.
5. Wrap native resident loop overshoot modulo its span and reject duration-invalid/empty rounded regions before playback installation.
6. Accumulate software voices in reusable wide scratch; clamp once at final output. Preserve stream behavior and warmed-fill allocation bounds.
7. Normalize integer WAV sample widths; bound native decoded OGG by the existing 30-second/8-MiB resident policy.
8. Check GL allocation/upload results at command boundaries; preserve successfully applied action prefixes and retry failed capacity/revision updates. Avoid per-draw queries.
9. Add binary unload, deduplicate missing-loader failures until unload, and encode wasm URL components without changing accepted virtual paths.
10. Preflight text mutations before retained changes.
11. Repair production verifier assertions and gallery discovery error propagation; add hardware-independent shell regressions and deterministic engine PR CI.

Use existing dependencies. Follow `split-large-source-files` and `readable-game-facing-api`: keep edits to existing large facades narrow and place substantial helpers/tests in cohesive modules. No broad file reorganization. Existing Godot reference (`fa6cad2`, `drivers/gles3` and `platform/web/display_server_web.cpp`, documented in `spec/references/godot-rendering.md`) supports keeping context ownership host-local; macroquad/miniquad reference illustrates explicit backend-owned lifetime. These are advisory precedents; no upstream architecture is adopted.

## Review

General/clean-code: repairs restore documented contracts; use narrow acceptance seams and separate regression modules. Portability: preserve one Game, pure loading payloads, and owner-local host resources; compile native, wasm, mobile and libretro. Performance: no per-frame allocation from mixing after warmup; bound resident decoding; GL checks only around fallible allocations/uploads. Ergonomics: named binary unload mirrors existing owner calls; rejected mutations leave state intact. No constitutional changes or new dependencies.

## Out of Scope

Actual mobile/libretro runtimes, additional streaming codecs, general upload budgets, browser decode workers, and broad mixer/GL executor extraction remain deferred. The latter and host conformance coverage are indexed in the backlog; these repairs add focused regression cases rather than a new cross-host framework.

## Verification

Run Cargo sequentially with `CARGO_BUILD_JOBS=2`. Run focused regressions for each repaired path; then `cargo fmt --all --check`, `cargo test --workspace`, native feature compilation, wasm workspace compilation, installed Android/mobile and libretro seam checks, docs-generator synchronization, and shell regressions. Use injected failures/no-device tests for driver and shutdown behavior. Record browser/display/audio hardware checks separately from compile and unit evidence. Review final diff for all sixteen threads, preserve untracked user files, push implementation commits, and reply to each thread with its commit and actual verification. Do not mark this plan merged until merge occurs.

## Implementation Review and Verification Record

Pre-merge review covered all sixteen published threads. Image/PCM acceptance, glyph/text behavior, audio transport/mixing/budgets, assets/startup/URLs, GPU outcome propagation, browser teardown, and tooling repairs are implemented. Binary unload and repair scope match the accepted decisions. Broad backend extraction and conformance infrastructure remain deliberately deferred in the backlog; focused deterministic CI is implemented.

- Tested: workspace suite (214 core, 83 shared GL, 112 native, 96 wasm unit tests plus example/tool/doc tests), then the additional native oversized-fill regression (113 native tests compiled). The latter proves >3 scratch chunks, stereo continuity, stable capacity, and zero warmed allocations.
- Checked: formatting, workspace/native compilation, wasm workspace excluding host-only docs-generator, Android mobile seam, libretro workspace feature compilation, generated docs freshness.
- Tested: smoke timeout shell regressions, failing/empty gallery discovery, and all 17 extracted production source assertions.
- Browser tested: temporary Chrome/SwiftShader harness with deterministic RAF scheduling, actual WebAudio looping sources, and DOM subscriptions. Quit, frame error, later scheduling failure, game startup failure, and initial scheduling failure release listeners/observers, close audio contexts, and stop started voices. This does not claim audible hardware or real display cadence verification.
- Not available: Zola executable and iOS target; full rendered docs build/iOS compilation not run. Native physical display/audio and mobile/libretro runtime checks not run; compile seams are not runtime proof. Real GPU OOM not induced; injected upload-action errors verify prefix handling.
- Independent final reviews found an exact-duration f32/f64 loop boundary issue; native/wasm precision and endpoint regressions were corrected before final checks. No remaining implementation blocker was found.
- Pattern capture: `validate-payloads-at-acceptance` records the recurring image/PCM constructor-bypass lesson.
