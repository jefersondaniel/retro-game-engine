# 0007. Submit-and-forget loading over channels

- Status: Accepted
- Date: 2026-10-29
- Origin: guide §1 "Loading: Submit-and-Forget", [0002](../archive/plans/0002-bouncing-sprite.md), [0016](../archive/plans/0016-image-readiness-install-semantics.md), [0018](../archive/plans/0018-custom-asset-resource-ergonomics.md), [0034](../archive/plans/0034-host-contract-stabilization.md)

## Context

Hosts fetch and parse at very different speeds (browser fetch, native disk,
libretro synchronous reads). Game code should not have to wait for loads, and
`frame` must never block.

## Decision

- `ctx.assets.load_image` / `load_audio` / `load_ttf` / `load_binary` /
  `load::<T>` return a store-backed handle synchronously. Fetch, parse, and
  install finish asynchronously.
- Loads are deduplicated by `(path, asset type)`. Completions arrive out of
  order.
- Framework and host communicate through `Assets::load_channels()`, which
  returns `LoadChannels { requests, completions }` exactly once. There is no
  per-frame drain/deliver call in game code.
- `Assets::prepare()` settles completions, and hidden host bridges hand
  parsed payloads to `Renderer` and `Audio` for installation between frames.
- Pending handles are usable right away: sprites made from a loading image
  draw nothing until ready, and playback of a loading sound queues. Creating
  renderer resources from pending images is the normal pattern.
- Readiness of renderer resources means the CPU-side resource can be built,
  not that the GPU upload has finished. Generic assets report readiness
  through `AssetReadiness`.

## Consequences

- No loading screens are required by the API. Games that want one poll
  owner-side status.
- Installing images drains everything per frame, which is cheap because
  pixels are shared. GPU uploads are paced separately
  ([ADR 0020](0020-per-frame-texture-upload-budget.md)).
