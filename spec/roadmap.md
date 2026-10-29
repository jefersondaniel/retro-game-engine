# Roadmap

This roadmap records product direction and sequencing. It does not override
`spec/principles.md` or the ADRs in `spec/adr/`. Read it with `spec/backlog.md`
before choosing what to work on next. An implemented PR is not a merged release
or physical runtime proof. Plan ids such as `0036` refer to the archived plans
in `spec/archive/plans/`.

## Current Baseline

PR #1 implements the shared retained 2D framework and reference **native desktop
and wasm runtimes**. PR #2 (plan `0036`) adds the libretro runtime with shared GL/software-audio
execution; further frontend/device evidence is tracked in the backlog. One `Game` implementation must
continue to serve all three hosts.

The initial wasm MVP work is present: sprites/atlases, text, viewport/projection,
DPR and text scaling, diagnostics/lifecycle, audio unlock, and gamepad input.
Native desktop runtime, audio output and controller support are covered by
`0028`–`0030`. The generated docs and example gallery are covered by `0031`.
Consult those plans and the code before proposing the same work again.

## Near-Term Order

1. **Stabilize the existing host contracts.** Plans `0032`–`0034` address PR
   correctness reviews, resource ownership/lifetime, loading/dispatch, audio
   transport, GPU failure reporting and developer-facing guidance. Use PR
   threads as the issue/fix registry and re-review after fixes. Require concrete
   regression evidence and keep deterministic engine tests in PR CI.
2. **Make the documentation useful for learning and lookup.** Plan `0035`
   connects introductory concepts and progressive tutorials to a complete
   game-facing construct reference. Each construct page must introduce its
   purpose and usage before the compiler-derived member tables and detailed
   descriptions. Finish and verify the reading experience before returning to
   further platform refinement.
3. **Complete libretro validation.** Plan `0036` owns
   libretro runtime integration, GLES2/GLES3 coverage and core authoring docs. Preserve the
   shared Game contract while deciding each host's context/lifecycle, asset I/O,
   frame/audio scheduling, controls and packaging. No platform-specific game
   examples or silent changes to the approved framework contract.
4. **Evaluate shared implementation before copying it.** Consult the backlog's
   Host Conformance and Shared Execution Internals entry. Reuse tested pure
   behavior where it improves the next host; do not require a speculative broad
   backend rewrite before a concrete platform plan establishes the need.

## Evidence Required for Platform Readiness

Workspace/target compilation and deterministic tests establish API and behavior
seams. Browser checks establish the specific paths actually exercised; native
window/audio and libretro frontends require their own runtime
verification. Green CI alone does not prove visible or audible behavior. Record
unavailable toolchains/devices and residual risks in the PR description.

New platform work must check the principles and ADRs, current guide Appendix B,
applicable patterns and implemented reference runners. It must name which
backlog entries it consumes and which remain deferred, and include developer
API/example ergonomics alongside performance and cross-target correctness.

## Relationship to Backlog

- **Libretro Runtime and Device Coverage:** native desktop
  and libretro runtimes are implemented (libretro in PR #2, plan `0036`);
  additional frontend/device evidence remains.
- **Host Conformance and Shared Execution Internals:** retain the tested common
  semantics. Plan `0036` extracts `engine-glow` and `engine-audio` and
  adds a deterministic conformance fixture; broader host/device coverage remains.
- **Browser Audio Automation Coverage:** focused temporary browser checks do
  not replace a maintained cross-browser automation suite.
- **Advanced 2D Renderer Features**, **Advanced Text Rendering**, **Wasm Loader
  Main-Thread Decode Budgeting**, input/IME/rebinding, and broader audio codecs
  remain explicit deferrals; they are not prerequisites by default.

Update this document and the backlog when a change shifts sequencing or
consumes a deferred item.

Standalone mobile development is cancelled by plan `0037`. The supported product
scope is native desktop, web (wasm), and libretro; mobile is not deferred work.
