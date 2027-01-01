# 0113. A game is told the heap it starts with

- Status: Accepted
- Date: 2026-12-31

## Context

On a PlayStation Vita the heap has a fixed size, 160 MiB
([0106](0106-playstation-vita-host.md)), and a program whose allocation does not
fit ends. A game that sizes caches or picks what to load needs the figure. It
could not ask: `/proc/meminfo` is not there, and games hold no platform code.

Godot's `OS.get_memory_info()` returns physical, free and available bytes at any
time, each -1 where the platform does not say (`core/os/os.cpp`,
godotengine/godot@b251066). LÖVE and Bevy leave it to the system.

## Decision

- `FrameContext::available_heap_bytes: Option<u64>` is what the game can allocate
  when `Game::new` is called, after the engine took its part. It has the same
  value in every later call.
- It is `None` on a host whose heap has no fixed size of its own. Today
  only `engine-vita` says a number.
- The engine leaves no part aside. The game knows what its plan does not count.
- It says nothing about GPU memory, which `TextureBudget` is for.

## Consequences

- A game plans once, in `new`, and needs no platform check.
- It cannot watch memory with this. A figure that moves invites a game to load
  until it is nearly zero, and free memory in pieces is not memory for one big
  file.
- Every host sets one more field. A host outside this repository has to add it.
- A host for a device with little memory can say a number later without a change
  to any game.
