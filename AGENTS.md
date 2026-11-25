# AGENTS.md

`retro-game-engine` is a generic 2D Rust engine. One `Game` implementation per
project compiles to five hosts: native desktop, Android apps, iOS apps, web
(wasm), and libretro. It is
a prototype, so clean design matters more than preserving early APIs.

## Where the truth lives

| Path | Role |
|---|---|
| [`spec/principles.md`](spec/principles.md) | Rules every change must respect. Short; links to ADRs for the reasons. |
| [`spec/adr/`](spec/adr/README.md) | Architecture Decision Records: one decision per file, why it was made, what it costs. |
| [`spec/roadmap.md`](spec/roadmap.md) | Product direction and what to do next. |
| [`spec/backlog.md`](spec/backlog.md) | Work that was deliberately deferred. |
| [`spec/patterns/`](spec/patterns/README.md) | Short Do/Avoid lessons that keep recurring. |
| [`spec/references/`](spec/references/README.md) | Long-form references: the engine guide and research on Godot, macroquad, Bevy, and libretro. |
| [`spec/archive/`](spec/archive/README.md) | Historical plans. Read-only and not authoritative. |
| The code | Implementation detail and local rationale, in `//!` module comments, invariant comments, and tests. |

A directory's `README.md` holds local conventions. Read it before working in
that directory. When sources disagree, principles and ADRs win over the guide,
and the code wins over archived plans. Fix whichever source is wrong.

## How to work

Work autonomously. Read enough code and spec to understand the change, decide,
implement, verify, review your own diff, and report. Don't stop to ask the
user to approve design choices. Make the best-supported choice and record it.

Ask the user only when:

- a change would alter a rule in `spec/principles.md` (propose the superseding
  ADR and wait for acknowledgement before merging);
- an action is destructive or outward-facing: force-push, deleting branches or
  data, publishing, deploying, releasing, or posting to external services;
- product intent is missing and can't be inferred from the roadmap, backlog,
  ADRs, or code.

Recording decisions:

- Write an ADR in the same change when the work adds or removes a dependency,
  fixes a public API shape, defines a format, sets a cross-cutting invariant,
  or reverses an earlier ADR. The criteria are in
  [`spec/adr/README.md`](spec/adr/README.md). Anything else is explained in a
  code comment or the commit body.
- Put the sequencing of a large change in the PR description, not in a spec
  file. Split it into reviewable commits or PRs.
- Update `spec/backlog.md` when a change completes, narrows, or defers a
  backlog item. Check `spec/roadmap.md` before choosing what to work on next.
- When a lesson shows up a second time, add a short file under `spec/patterns/`.

Research precedent before deciding. This is a general-purpose engine, and
users arrive expecting the patterns of the engines they know. Before you
choose an API shape, a default, who owns a resource, or an automatic
behavior, find out how other open-source engines solve the same problem:
Godot, Bevy and LÖVE (love2d) first, then macroquad/miniquad and libretro
where they apply. Check `spec/references/` first. When it doesn't cover
the question, shallow-clone the engines under `.references/` (git-ignored; not
`/tmp`, which is tmpfs here, so clones there use up memory),
read the code rather than relying on memory, and cite the commit you read.
Follow the common pattern unless there is a reason not to, and record that
reason in the ADR or commit body. Precedent informs the design; a proposal
that goes against all of them needs a strong, stated reason.

## Writing code

- Write comments for the reader of the code. Start every non-trivial Rust file
  with a `//!` comment covering its purpose, main entry points, what belongs
  elsewhere, and target-specific constraints. Comment invariants, ownership,
  and non-obvious "why", not what the next line does.
- Split by responsibility before a file gets hard to scan. Around 800 lines is
  a warning sign. See `spec/patterns/split-large-source-files.md`.
- Game-facing API follows [ADR 0017](spec/adr/0017-game-facing-api-style.md)
  and `spec/patterns/readable-game-facing-api.md`. Replace weak APIs cleanly;
  add no compatibility shims unless persisted data or a shipped consumer needs
  them.
- Keep host-specific code in host crates behind the `engine_core::host` seam
  ([ADR 0003](spec/adr/0003-workspace-crate-boundaries.md)).
- Examples teach the engine. Each is one platform-neutral `Game` crate under
  `examples/<name>/`, wrapped by the shared host shells. Read
  `examples/README.md` and `examples/STYLE.md` before changing them, and never
  commit generated `.wasm`, bindgen output, or captures.
- A public API change also updates the guide
  (`spec/references/game-engine-guide.md`), docs content and snippets under
  `docs/`, and any affected examples, in the same change.

## Verifying

Keep local runs light; this is someone's workstation. While working on a change,
run `cargo fmt` and the unit tests of the crates you touched, with
`CARGO_BUILD_JOBS=2` and one heavy command at a time:

```sh
CARGO_BUILD_JOBS=2 nice -n 19 cargo test -p <crate>
CARGO_BUILD_JOBS=2 nice -n 19 cargo check --target wasm32-unknown-unknown -p engine-wasm  # wasm-only code
CARGO_BUILD_JOBS=2 nice -n 19 scripts/android/cargo.sh check --target thumbv7neon-linux-androideabi -p engine-native  # Android-only code (needs the NDK)
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo check --target aarch64-apple-ios -p engine-native  # iOS-only code (macOS with Xcode)
```

Leave the full suite below to CI, once a branch is ready for review. CI does
not start on its own: it runs when the user adds the `run-ci` label to a PR
(or starts the workflows by hand), because Actions minutes cost money. Don't
add the label or start CI workflows yourself unless the user asks; say in
the PR that CI has not run yet. Run a heavier tool locally (for example
headless Chrome) only when you need it to investigate behavior that unit
tests can't show.

```sh
cargo fmt --check
cargo test --workspace
cargo check --target wasm32-unknown-unknown --workspace --exclude docs-generator
cargo build -p clear-color --features libretro --lib   # libretro compile/link
scripts/android/cargo.sh build --target thumbv7neon-linux-androideabi -p clear-color --features native --lib  # Android compile/link
scripts/android/build_apk.sh -p clear-color --run        # Android APK on a connected device (adb)
scripts/ios/build_app.sh -p clear-color --run            # iOS app in the Simulator (macOS with Xcode)
bash scripts/tests/production_source_checks.sh          # CI source checks
scripts/smoke_native_desktop.sh                          # native window/audio smoke (display needed)
NATIVE_DESKTOP_SMOKE_RENDERER=software scripts/smoke_native_desktop.sh  # the same captures drawn by the CPU renderer
NATIVE_DESKTOP_SMOKE_TARGET=x86_64-pc-windows-msvc scripts/smoke_native_desktop.sh  # Windows build under Wine (cargo-xwin)
scripts/smoke_libretro.sh                                # RetroArch + Mesa GLES2/3 smoke
scripts/check_docs.sh                                    # docs freshness (nightly-2026-09-01)
```

When reporting, say for each host whether it was run, only compiled, or not
available. Green compilation does not prove visible or audible behavior.

Before finishing, review the full diff for:

- unintended scope, stray or generated files, and stale docs or comments;
- portability: all five hosts and the WebGL1/GLES2 baseline;
- performance on hot paths: per-frame allocations, uploads, batching, the
  audio callback, and loading;
- readability of any game-facing API or example you touched;
- ADR, backlog, guide, and docs updates the change requires.

Use a subagent only for broad read-only searches or for a second review you
want independent of your own reading.

## Commits

Commit and push every completed change to the current branch without asking.
Force-pushing, rewriting
published history, and deleting branches still need the user's go-ahead.

Use Conventional Commits: `type(scope): imperative description`, with a
lowercase type (`feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`,
`ci`, `chore`, `revert`), an optional scope (`renderer`, `audio`, `wasm`,
`libretro`, `docs`, …), and no trailing period. Mark breaking changes with `!`
and a `BREAKING CHANGE:` footer that explains the migration. Use the body for
the reason behind the change, the decisions made, and the verification run.
PR titles used as squash messages follow the same format. Don't rewrite
published history to fix old messages.

Commit types decide releases ([ADR 0029](spec/adr/0029-releases-and-docs-deploys.md)):
release-please turns `feat`, `fix`, `perf`, `revert`, and `docs` commits on
`main` into the next release PR and `CHANGELOG.md`; the other types appear in
no release unless marked breaking. Never edit `CHANGELOG.md`, the version in
`Cargo.toml`, or `.release-please-manifest.json` by hand, and don't merge the
release PR without the user's go-ahead: merging it publishes a release and
deploys the docs site.
