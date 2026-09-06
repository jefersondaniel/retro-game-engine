---
id: 0036
title: Libretro runtime and portable GL validation
layer: host-runner
locked_decisions:
  - "Runtime scope"
  - "Graphics baseline"
  - "Wrapper dependency"
  - "Thread ownership"
  - "Timing and packaging"
  - "[amendment] Describe implemented libretro audio"
  - "Verification boundary"
---

# Libretro runtime and portable GL validation

## Context

The user requests a complete libretro runtime validated in RetroArch, including GLES2/GLES3 portability and core authoring documentation. This consumes the remaining libretro seams described in guide §6 and Appendix B while preserving the one-Game contract. Parent 0036 defines shared scope and verification boundaries.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime scope | Implement rendering, loading, resident/streamed audio, RetroPad input, lifecycle, geometry and diagnostics through the existing Game contract. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |
| 2 | Graphics baseline | Desktop compatibility GL 2.1, GLES2 and GLES3 using existing GLSL120/ES100 dynamic vertex path; no desktop core requirement. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |
| 3 | Wrapper dependency | Pin libretro-core Git revision from the sibling repository; never ship an absolute sibling path dependency. Fix proven wrapper bugs on a separate branch. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |
| 4 | Thread ownership | Keep engine runtime in thread-local storage behind a Send metadata proxy with explicit owner-thread validation; never make Game or engine subsystems Send. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |
| 5 | Timing and packaging | Advertise 60 Hz and configured sample rate; one Game frame per retro_run, fractional audio scheduling, mono/stereo support. Load a .rge marker whose parent is the asset root; no-content uses frontend system directory/retro-game-engine. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |
| 6 | [amendment] Describe implemented libretro audio | Update constitution sections 5/7 from future support to shared resident PCM/WAV/OGG and bounded MP3 decoding; retain synchronous asset load pump and direct-call audio. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |
| 7 | Verification boundary | Validate local RetroArch plus strict GLES2/GLES3 driver contexts, ARMv7/AArch64 compilation and linking where tools exist; report physical ARM runtime separately as unavailable. | Selected after exploration and review under delegated decision authority; preserves the portable Game contract. |

## Proposed Approach

Split implementation into shared GL execution, shared audio, libretro lifecycle, and documentation/validation leaves. Consume backlog runtime host, controller, output-scale and shared execution entries; preserve mobile, keyboard callbacks, savestates, netplay, non-GL graphics and bare-metal targets as deferred. Target Rust std platforms with threads; do not claim every libretro architecture.

The engine macro remains `engine::run!(MyGame)`. Host packaging is a cdylib with local `libretro = ["engine/libretro"]`; game source stays portable. Marker contents are ignored; the explicit path establishes asset location without relying on cwd. Frontend owns final scaling, core submits logical geometry. Quit maps to frontend shutdown; soft reset reconstructs game state; graphics reset preserves it.

Reference research: sibling libretro-core-rs commit `11a547b96f06434196f0da54d6978bc2c13b5711`, `crates/libretro-core/include/libretro.h` lines 5070–5082, 5126–5139, 5180–5199 require querying current framebuffer each frame and abandoning old GL names on reset without destroy. Its `Core` trait requires Send, so thread-affine runtime storage must remain outside that proxy. Existing engine-gl capabilities already map GLES2/3 to ES100. Guide §§2, 3.5, 3.11, 6 and Appendix B supply framework contracts. Existing macroquad/libretro references advise host ownership and small portable game-facing entry points.

## Child Plans

- [0036.01-shared-gl-executor.md](0036.01-shared-gl-executor.md) — Extract portable glow execution.
- [0036.02-shared-software-audio.md](0036.02-shared-software-audio.md) — Extract device-independent software audio.
- [0036.03-libretro-host.md](0036.03-libretro-host.md) — Implement frontend-driven libretro host.
- [0036.04-libretro-docs-validation.md](0036.04-libretro-docs-validation.md) — Teach and validate libretro core packaging.
- [0036.05-libretro-core-release.md](0036.05-libretro-core-release.md) — Adopt the released frontend glow integration.

## Verification

- Run focused crate regression tests with `CARGO_BUILD_JOBS=2`, then `cargo test --workspace`.
- Check libretro example libraries for native, ARMv7 and AArch64; retain wasm and Android seam checks.
- Exercise frontend lifecycle, current framebuffer/state, input and audio behavior using the integration harness and local RetroArch; record actual context versions and captures.
- Run `scripts/check_docs.sh`, formatting and `git diff --check`; record unavailable runtime surfaces explicitly.

## Decision review

General, clean-code, portability, performance and developer-ergonomics passes completed before implementation. Review refinements above are required implementation scope. Decisions selected by the main assistant under the user’s explicit delegation.

Security constraint: use installed validation tools or locally built source; do not download/run prebuilt internet binaries (user permits crates.io Rust crates). Missing ARM linkers/sysroots are reported unavailable instead of fetching toolchain binaries.

## Implementation review

All four leaves are implemented on `feat/libretro-platform` for PR review. The
main assistant selected decisions under delegated authority and completed final
general, clean-code, portability, performance and developer-ergonomics reviews.

### Plan trace

- Implemented: existing Game/run macro exports a loadable core through pinned
  `libretro-core` revision `edf0d6a099b18c317a18c4bb094ea1e0ab2b83b7`.
  The sibling default-framebuffer fix is pushed on `fix/default-framebuffer`.
- Implemented: shared `engine-glow` executor and `engine-audio` backend; native
  retains its context/device ownership. No desktop device dependencies enter
  the libretro engine dependency tree.
- Implemented: GLES2/3 and desktop compatibility execution, actual caps,
  frontend framebuffer queries, inbound/outbound state cleanup, zero-surface
  skip, live destruction/loss abandonment, preserved CPU state, soft reset and
  geometry restoration, and safe owner-thread/TLS teardown.
- Implemented: synchronous dependency-aware load pump, marker/system asset roots,
  RetroPad/left-stick/pointer mapping, 60 Hz fractional mono/stereo push audio,
  bounded partial-consumption recovery, and frontend error reporting.
- Implemented: authored tutorial and detailed host guide, generated example
  launch commands, all existing example support metadata, private deterministic
  conformance fixture and maintained local smoke/hardware harness.
- Preserved: platform-neutral game APIs, existing native/wasm behavior,
  save-state/determinism non-goals and mobile compile seam.
- Explicitly deferred in backlog: ARM device execution and cross linking without
  installed toolchains, VFS-only/threadless/std-less frontends, raw keyboard,
  haptics, non-GL APIs and desktop core-profile GL.

### Verification matrix

| Surface | Evidence | Result |
|---|---|---|
| Workspace | `CARGO_BUILD_JOBS=2 cargo test --workspace` | Tested, passes |
| Native smoke feature tests | `cargo test -p engine-native --features smoke` | 63 tests pass |
| Native runtime | `vblank_mode=0 ... scripts/smoke_native_desktop.sh` | Six visual captures and real audio callback pass; initial default-vblank runs stalled inside Mesa Wayland `eglSwapBuffers`, confirmed by bounded debugger stack |
| RetroArch 1.22.2 | `scripts/smoke_libretro.sh` and all shared example libraries | Tested locally; screenshots show sprites, meshes, atlas content, text and platform scene; installed frontend reports desktop GL4.6 compatibility |
| GLES2 and GLES3 | Installed Mesa surfaceless EGL + `scripts/tests/libretro_frontend.py --host-conformance` | Actual ES2.0/ES3.0; each final run55 frames,44000 stereo frames,88000 nonzero samples; input causality, FBO0/1/2, contaminated state, controlled/lost resets and soft-reset geometry pass |
| Rich GLES scenes | mesh-basics, text-hud, custom-loader-atlas, platform-scene × GLES2/GLES3 | Eight runs pass; matching pixel hashes across APIs and visual inspection |
| ARMv7/AArch64 GNU Linux | `cargo check -p host-conformance --features libretro --lib --target ...` | Checked; no installed cross linker/sysroot or physical ARM runtime, not claimed linked/device-tested |
| Android | host-conformance library `aarch64-linux-android` | Mobile API seam checked; no mobile runtime claim |
| Wasm | Workspace check excluding docs-generator on wasm32-unknown-unknown | Checked |
| Documentation | Extraction/generation + `scripts/check_docs.sh` using installed Zola | Compiler inventory, snippets,29 generator tests and151 authored/generated pages pass |
| Shell verification | production source checks, native smoke orchestration, gallery discovery |17 source checks and7 orchestration cases pass |

The optional RetroArch FFmpeg recording attempt timed out and yielded no valid
recording; it is not audio evidence. Nonzero sample delivery is proven by the
controlled frontend and native real-device callback, while RetroArch's installed
PulseAudio path was initialized during the successful local runs. No prebuilt
internet tools were downloaded after the user's security constraint.

Frame scratch/residency and within-frame caching remain retained. Full audio
fills retain allocation-free regression coverage. Loading is count-bounded, not
time-bounded; individual decoding can delay a frontend tick. Captures and logs
live in ignored build output or `/tmp/libretro-validation/`, not source control.
The reusable graphics lifetime lesson is captured in
`spec/patterns/frontend-owned-graphics-context.md`.

### Post-PR adversarial review loops

Three independent review loops covered the PR's graphics, audio, lifecycle/FFI,
loading, input, and host integration. Two high-severity graphics defects were
reproduced and fixed:

- Default-VAO instancing divisors could collapse ordinary game triangles.
  The strict GLES3 pixel regression failed before the fix; the strengthened
  harness also exercises GLES2 EXT-instanced-array divisors when available.
- GLES2 EXT_unpack_subimage row/skip state could make the driver read past a
  packed texture allocation. The pre-fix upload interceptor rejected stale
  row length 17 before forwarding any unsafe driver read.

Related fixes remove constructor shader binding across reset callbacks and
clear supported primitive-restart state. The final independent pass found no
remaining proven high/critical issue in the reviewed paths. This is a bounded
review result, not a guarantee that the engine has no undiscovered defects.

Regression evidence: workspace tests and strict GLES2/GLES3 conformance pass;
57 frames each include input, nonzero audio, contaminated state, context loss,
soft reset, and game-requested graphics reset. Wasm, ARMv7, AArch64, and Android
compile checks and documentation checks pass. ARM device/link limitations remain
as recorded above.

Native revalidation exposed an existing smoke assertion error: its Sky color
range excluded the actual clear color (26,41,61); the former passing capture
matched only 21 antialiased HUD pixels. The check now matches the scene's actual
background with rounding tolerance and saves captures before validation for
diagnosis. No scene rendering behavior was changed for that assertion.

The native readiness regression captured the complete scene at frame569 in one
run, confirming that frame8 was not a valid loading boundary. The helper now
uses a 6000-frame fallback bound plus the smoke script's wall-clock timeout and
exits immediately when ready. All six visual surfaces and real audio output
have passing checks; the platform scene's final targeted capture validates its
actual sky, ground, gem, 55 quads, and settled uploads.


## Released dependency follow-up

[`0036.05-libretro-core-release.md`](0036.05-libretro-core-release.md) adopts the
released frontend glow adapter and preserves live-context graphics/soft resets.
