---
id: 0037
title: Limit supported hosts to native, web and libretro
layer: framework
locked_decisions:
  - "[amendment] Replace the four-host contract with native desktop, web (wasm) and libretro"
  - "Remove the mobile stub, launch route and documentation configuration"
---

# Limit supported hosts to native, web and libretro

## Context

The user cancelled mobile development. Constitution §8 currently requires
"all four host targets: native, mobile, wasm, libretro"; §2 and guide §6 and
Appendix B repeat that contract. This plan explicitly supersedes mobile scope
in earlier plans. The user's cancellation authorizes the amendment.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | [amendment] Supported hosts | Native desktop, web (wasm), libretro | Matches the user's product scope; mobile is cancelled, not deferred |
| 2 | Removal boundary | Delete engine-mobile and its routing, metadata, extraction and CI requirements | Avoid retaining an unusable public platform seam; preserve desktop exclusion guards and libretro GLES/ARM portability |

## Proposed Approach

1. Amend the constitution and current guide; update AGENTS, roadmap, backlog and
   patterns to the three-host contract. Keep historical plan evidence, with a
   directory-level supersession notice rather than rewriting historical results.
2. Delete engine-mobile, remove workspace/facade references, and provide a clear
   unsupported standalone Android/iOS launch diagnostic without blocking libretro.
3. Remove mobile example metadata and docs-generator fields; adapt existing fixtures.
   Remove Android reference extraction and its CI target installation. Regenerate
   reference inventory and published pages from their authored inputs.
4. Update public introduction/portability documentation, examples guidance and
   desktop verification so it no longer requires an installed mobile toolchain.

## Exploration and Review

The mobile runner only returns an unimplemented error. Existing native target
guards prevent desktop dependencies on Android/iOS and should remain. GLES2 is
required by libretro, so no capability or shared renderer removal follows from
this cancellation. Existing Bevy reference (`3cc7161`, examples/docs guidance)
supports shared game logic with thin host wrappers; no new upstream research is
needed to remove a cancelled host. Apply platform-neutral-examples and
split-large-source-files patterns: narrow deletions only in larger tooling files.

General/clean-code review favors removing fields and stubs over compatibility
aliases. Portability review preserves all three runners and ARM libretro checks.
Performance review finds no hot-path additions. Ergonomics review requires current
support pages and generated tables to agree, retaining introductions and API detail.
Backlog mobile runtime/audio/scaling work is cancelled; browser-on-phone references
and independent libretro frontend/device work are not standalone mobile hosts.

## Verification

- Workspace tests, formatting and docs generator/snippet checks.
- Native example, wasm workspace and ARM libretro example compile checks.
- GLES2/GLES3 plus installed RetroArch smoke validation.
- Regenerated reference lists only native, wasm and libretro configurations.
- Final source/docs search distinguishes historical and upstream/mobile-browser
  references from stale support promises; shell syntax checks for modified scripts.
- Record unavailable site-build/runtime checks separately from compile evidence.

## Implementation Review

The amendment and removal decisions are implemented. The workspace/lockfile no
longer include engine-mobile; the facade has no mobile reexport or stub. Its
Android/iOS standalone macro branch reports the unsupported host explicitly,
while libretro retains precedence and desktop exclusion guards remain intact.
Example metadata, generator models/fixtures, API extraction and docs CI now
cover three hosts. The compiler-derived inventory and reference pages were
regenerated; introductory prose, API tables and existing method details remain.

Current constitution, guide, roadmap, backlog, patterns and tracked reviewer
instructions agree on the supported hosts. Historical plans and upstream mobile
research are explicitly marked as superseded where they prescribe engine scope.
Browser-responsive documentation and libretro GLES/ARM support remain appropriate.
No replacement mobile backlog item or recurring pattern is needed.

Final general, clean-code, portability, performance and developer-ergonomics
reviews found no remaining blocker. Source changes remove a stub and fields;
no renderer/audio hot path changes or new dependencies are introduced. Existing
metadata fixtures test the reduced schema. Generated availability no longer
contains Android. Pre-existing untracked agent files and handoff notes are outside
this change.

| Surface | Check | Result |
|---|---|---|
| Workspace | `cargo test --workspace --offline` | Passed |
| Web | `cargo check --workspace --offline --target wasm32-unknown-unknown` | Passed; no browser runtime rerun |
| Native | `cargo check -p clear-color --features native --offline` | Passed; no native window/audio rerun |
| Libretro ARM | Host-conformance and platform-scene library checks for aarch64-unknown-linux-gnu and armv7-unknown-linux-gnueabihf | Passed; no ARM hardware run |
| Libretro runtime | `vblank_mode=0 scripts/smoke_libretro.sh` | GLES2/GLES3 lifecycle assertions and both installed RetroArch captures passed |
| Removed host | `cargo check -p clear-color --offline --target aarch64-linux-android` | Rejected with the intended unsupported standalone host diagnostic |
| Docs | Extraction, generate, check; generator tests and snippet checks in `scripts/check_docs.sh` | Passed; Zola site build unavailable because Zola is absent from PATH |
| Desktop verifier | Modified routing/backlog source checks and `bash -n` | Passed; full hardware verifier not rerun |
| Formatting | `cargo fmt --all -- --check`, `git diff --check` | Passed |

No internet binaries were downloaded or run. The existing cached downloaded Zola
binary was not used under the user's security constraint.
