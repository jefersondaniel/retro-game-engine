+++
title = "Host Targets"
+++

The framework contract is a single game source that compiles through reference
host runners for native desktop, wasm, mobile, and libretro. Game code does not
implement host adapters and should not import host-specific crates.

Native desktop currently has visible rendering, filesystem loading, input,
audio output, and smoke scripts. Wasm has the browser runtime and shared shell.
Mobile and libretro crates preserve compile seams, but their visible/audible
runtimes are future work.

Examples therefore mark web and native as supported today, and mobile/libretro
as not visible runtimes. The docs must not claim mobile/libretro gallery runtime
support before those host runners are implemented and verified.
