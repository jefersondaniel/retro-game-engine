# 0008. Custom loaders, `Asset` marker, and virtual asset paths

- Status: Accepted
- Date: 2026-10-29
- Origin: [0015](../archive/plans/0015-custom-loaders-and-kenney-atlas-example.md), [0016](../archive/plans/0016-image-readiness-install-semantics.md)

## Context

Retro games bring their own formats (Kenney XML atlases, M.U.G.E.N files). The
framework has to let them plug in parsers without exposing the host filesystem
or the renderer to loader code.

## Decision

- A `Loader` has one parsing method,
  `fn load(&self, stream, deps) -> anyhow::Result<Self::Output>`, plus
  `fn extensions(&self) -> &'static [&'static str]`. Streams are
  `Box<dyn ReadSeek + Send + 'static>`.
- Loaders never receive `&mut Renderer` or `&mut Audio`. They produce pure
  data that owners turn into resources later.
- Custom value types opt in with an explicit `impl Asset`. Games register
  loaders through `Game::loaders()` / `Assets::register_loader`. A duplicate
  `(extension, output type)` registration is rejected at startup.
- Loaders request dependencies through `LoadDeps` using typed `AssetPath`
  values (root-relative or parent-relative virtual paths) and never touch the
  filesystem directly. Parent loaders return child handles without waiting
  for them.
- Format-specific parsers (Kenney XML, M.U.G.E.N FNT) live in examples or
  helpers, not in the framework.

## Consequences

- Hosts keep full control of I/O, which keeps the wasm and libretro sandboxes
  intact.
- Pure-data dependencies are awaited through owner status APIs. Image-backed
  dependencies are built into pending renderer resources instead of waited on.
- Asset sources, labels, and hot reload are deferred.
