---
id: 0032
title: Fix PR #1 Correctness Review Findings
layer: framework
locked_decisions: []
---

# Fix PR #1 Correctness Review Findings

## Context

PR #1 at head `9efe976` has 11 unresolved, non-outdated review comments covering renderer math, resource ownership, text-cache lifetime, audio routing/mixing/transport, wasm reset effects, native smoke timing, audio validation/rollback, and input diagnostics. The requested outcome is to fix every finding with the smallest regression test and exactly one fix commit per finding. The committed thread-to-child map in this plan is authoritative; `/tmp/opencode/pr1-review-fixes.md` is the disposable execution checklist used to record commit hashes while working.

This is a coordinating parent because the findings have independent implementation and verification boundaries. Child `0032.02` owns the resource-ownership and host-composition decisions. Child `0032.06` also records approved streamed-worker capacity, deferred playback, and native audio support amendment decisions discovered during final review. The remaining children preserve approved APIs and contracts while correcting local behavior. The parent itself is never implemented directly; one preparatory commit records this plan tree, followed by one implementation commit per child in thread order.

The tree preserves constitution §§2–8: one shared `Game`/`FrameContext` contract, single-threaded game state with pure `Send` loading payloads, store-backed `Copy` handles, submit-and-forget loading, retained/reset-safe rendering, direct-call audio, and one game source across native, mobile, wasm, and libretro. Applicable anchors include guide §1 loading/resource/audio/host-effect/reset contracts, §3.6 blending, §3.10 text, §6 public APIs, plans `0011`, `0012`, `0014`, `0016`, `0023`, `0025`, `0027.04`, `0028`, and `0029`, plus the split-large-source-files, readable-game-facing-api, and batch-compatible-2d-quads patterns.

## Locked Decisions

No parent-level locked decisions. The user already fixed the scope at the 11 current review threads and required one implementation commit per finding. Child `0032.02` gates the resource ownership, composition, compatibility-query, and foreign-handle contracts before implementation.

## Proposed Approach

Implement the children in review-thread order:

1. [`0032.01`](0032.01-weighted-alpha-blend.md) — weighted `AlphaSrcDst` lowering.
2. [`0032.02`](0032.02-owner-scoped-resource-handles.md) — owner-scoped built-in handles.
3. [`0032.03`](0032.03-ttf-cache-release.md) — TTF glyph-cache release.
4. [`0032.04`](0032.04-mp3-stream-routing.md) — MP3 resident/stream routing.
5. [`0032.05`](0032.05-stereo-mono-remix.md) — stereo-to-mono remix.
6. [`0032.06`](0032.06-late-stream-loop-restart.md) — late streamed loop restart.
7. [`0032.07`](0032.07-wasm-reset-host-effects.md) — wasm reset callback effects.
8. [`0032.08`](0032.08-native-smoke-timeout.md) — native smoke timeout boundary.
9. [`0032.09`](0032.09-audio-group-validation.md) — stale group validation.
10. [`0032.10`](0032.10-create-sound-rollback.md) — direct sound rollback.
11. [`0032.11`](0032.11-player-id-overflow.md) — extreme player diagnostic.

Phase 4 choices are written into child `0032.02` before the single preparatory plan-tree commit. Each child commit then includes its regression test and directly required docs/backlog synchronization. Do not make separate gate-update, cleanup, test-only, or formatting commits. Keep unrelated refactors out even where files are large; place new cohesive helpers/tests in responsibility-specific modules with `//!` orientation comments.

## Out of Scope

- Review comments outside the 11 listed thread IDs, unless separately planned.
- Public feature redesigns unrelated to a finding.
- Broad renderer/audio decomposition or host backend rewrites.
- Mobile/libretro visible or audible runtime implementation.

## Child Plans

The 11 children listed above are leaf plans and map one-to-one to the requested fix commits.

## Verification

- Run each child's focused regression before its commit.
- After all children: `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo check --target wasm32-unknown-unknown -p engine-core`, `cargo check --target wasm32-unknown-unknown -p engine-gl`, `cargo check --target wasm32-unknown-unknown -p engine-wasm`, `cargo check --target wasm32-unknown-unknown -p engine`, `cargo check -p engine-native`, `cargo check -p engine-mobile`, `cargo check -p engine-libretro`, and `cargo check --workspace --features libretro`.
- If an Android/iOS target is installed, run the applicable `engine-mobile` target check; otherwise record it as `not available` and do not claim runtime proof. Compile checks remain the available libretro/mobile seam proof until those backlog runtimes exist.
- Run `bash scripts/tests/smoke_native_desktop_timeout.sh` and `scripts/smoke_native_desktop.sh`, reporting unavailable display/audio surfaces honestly.
- Inspect `git log --reverse --format='%H %s' 9efe976..HEAD` for exactly one preparatory plan commit plus 11 child implementation commits, and inspect each with `git show --stat <commit>`.
- If child `0032.02` changes examples/docs, run `cargo run -p docs-generator -- generate`, `cargo run -p docs-generator -- check`, and `./scripts/check_docs.sh`; do not edit generated `docs/public` output as source.
- Final review maps every thread ID to one commit and confirms no generated artifacts or unrelated changes.
