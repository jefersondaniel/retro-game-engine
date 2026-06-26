# retro-game-engine

`retro-game-engine` is a portable 2D Rust game framework with one shared
`Game` implementation per project and host runners for desktop, wasm, mobile,
and libretro.

## Desktop Quick Start

Desktop games launch through the public engine facade:

```rust
engine::run!(MyGame);
```

Shared examples that are marked native-supported have a thin desktop launcher
that calls the same macro. Run one from the workspace root with the `native`
feature:

```bash
cargo run -p clear-color --features native
```

Audio-bearing native examples use the operating system output device through
the desktop audio backend. Missing devices, unsupported formats, or permission
errors are reported as startup/runtime errors.
Production desktop launch does not fall back to silent playback.
The private visual smoke fixtures may use a smoke-only silent backend so
rendering can be captured on virtual-display machines, but real audio proof is
handled by the separate audio callback smoke.

## Desktop Verification

For the desktop production-readiness gate, run:

```bash
./scripts/verify_production_desktop.sh
```

The verifier runs workspace tests, native example launch checks, native visual
capture checks, real-device native audio callback smoke, wasm checks, libretro
dependency-isolation checks, source inspections for platform routing, and a
mobile target check when an Android or iOS Rust target is installed. It is
strict by default: unavailable display/audio hardware or missing mobile targets
are recorded separately and still make the command fail because they do not
prove production support.

For headless diagnostics that should keep a report without claiming full
production proof:

```bash
PRODUCTION_DESKTOP_VERIFY_ALLOW_UNAVAILABLE=1 ./scripts/verify_production_desktop.sh
```

More example-specific commands and smoke-test details live in
[`examples/README.md`](examples/README.md).
