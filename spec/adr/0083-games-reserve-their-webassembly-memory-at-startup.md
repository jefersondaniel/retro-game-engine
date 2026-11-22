# 0083. A game can reserve its WebAssembly memory at startup

- Status: Accepted
- Date: 2026-11-21

## Context

A WebAssembly memory only grows. The allocator of `wasm32-unknown-unknown`
(dlmalloc, through `std`) grows it by what each request needs, in 64 KiB
pages, so a game that loads tens of megabytes in pieces grows it dozens of
times: a fighting game's title, attract fight and menus grew it 88 times,
mostly by 320 KiB, from 1.8 to 57.7 MiB. Where the browser can't grow a
memory in place, as on 32-bit devices, each growth copies the whole memory:
measured under Chromium 108 on a 32-bit Mali-450 stick, frames with a growth
took 100 to 450 ms once the memory was past 30 MiB, and a Mali-G52 TV took
132 ms for 16 MiB at 64 MiB and 570 ms at 128 MiB.

Precedent: Godot's web export links with `-sINITIAL_MEMORY` (an
`initial_memory` build option, 32 MiB by default;
`platform/web/detect.py`, godotengine/godot@4.4-stable), and Emscripten
overgrows by 20% of the heap at each growth (`MEMORY_GROWTH_GEOMETRIC_STEP`,
capped at 96 MiB; emscripten 4.0.0 `src/settings.js`). A size set at link
time would not suit this engine:
its Web Workers instantiate the same module with memories of their own
(ADR 0022), and each would pay for it. The allocator is `std`'s, so the
engine can't make it overgrow.

## Decision

- `GameConfig::web_heap: WebHeap`, `WebHeap::GROWS_AS_NEEDED` by default or
  `WebHeap::reserve_mebibytes(n)`: how much memory the game expects to need in
  a browser. Other hosts ignore it.
- The web host grows the memory to that size once, first thing in its
  startup on the page's thread, by allocating what is missing and freeing it
  at once, so the allocator owns the new pages and hands them out before it
  grows the memory again. Workers never run that startup and reserve nothing.
- A browser that refuses the growth leaves the game growing as needed, with a
  console warning; the size reached is logged.

## Consequences

- A game whose need is known pays one growth of a small memory at startup in
  place of many growths of a large one while it loads. A game that needs more
  than it reserved grows past it as before.
- Untouched reserved pages cost address space, not RAM: browsers map new
  memory without writing it. On a 32-bit device a large reserve can be refused
  for want of contiguous address space, which falls back to growing as needed.
- Fragmentation can still make the allocator grow before the reserve is used
  up; a game that sees growths after startup reserves more.
