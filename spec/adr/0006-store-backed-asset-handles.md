# 0006. Store-backed, owner-scoped `Copy` asset handles

- Status: Accepted
- Date: 2026-10-29
- Origin: [0011](../archive/plans/0011-centralized-resource-stores.md), [0015](../archive/plans/0015-custom-loaders-and-kenney-atlas-example.md), [0032.02](../archive/plans/0032.02-owner-scoped-resource-handles.md), [0033](../archive/plans/0033-pre-platform-correctness.md)

## Context

Refcounted handles made examples full of `.clone()` and `&sound`, made it
unclear when memory was freed, and let a handle from one runtime resolve to an
unrelated entry in another runtime.

## Decision

- Asset resources (`Image`, `Sound`, `Font`, `Atlas`, `AtlasRegion`,
  `IndexedImage`, `PaletteVariant`, `BinaryAsset`, `Handle<T>`) are slim
  `Copy` keys into centralized, generation-checked stores (`thunderdome`
  arenas behind engine newtypes). They are passed by value.
- Runtime items (`Sprite`, `Mesh`, `Text`, `Layer`, `AudioGroup`,
  `PlaybackHandle`) are ID-based with explicit, cascading, idempotent
  `destroy_*`.
- Every handle and ID is owner-scoped to one runtime. Hosts compose a runtime
  through the one-shot `RuntimeBuilder`. A handle from another runtime gets a
  contextual `StaleHandle` error ([0004](0004-error-handling.md)).
- Lifetime is explicit: owners expose `unload_*` / `destroy_*`. Status and
  queries go through the owning subsystem (`Renderer` for images, fonts, and
  atlases; `Audio` for sounds; `Assets` for generic and binary assets).
  There is no handle-only lookup.
- Unloading a sound whose install is still pending cancels backend work
  through an `AudioBackend` cancellation hook.

## Consequences

- Handles are cheap to store in game structs and pass around.
- Games must unload what they no longer need. Nothing is freed implicitly.
- Stale handles are reported, never resolved to a reused slot.
