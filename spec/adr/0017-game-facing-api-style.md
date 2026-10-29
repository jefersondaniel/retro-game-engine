# 0017. Game-facing API style

- Status: Accepted
- Date: 2026-10-29
- Origin: [0010](../archive/plans/0010-readable-api-ergonomics.md), [0018](../archive/plans/0018-custom-asset-resource-ergonomics.md), [0019](../archive/plans/0019-six-button-fighter-input.md), [0020](../archive/plans/0020-per-item-color-transform.md), [0032.02](../archive/plans/0032.02-owner-scoped-resource-handles.md); pattern [readable-game-facing-api](../patterns/readable-game-facing-api.md)

## Context

Examples are the main teaching surface. Tuple-heavy signatures, mutable
setup blocks, and boolean flags made them read like engine plumbing.

## Decision

- Math types are `glam` types (`Vec2`, `UVec2`, …) re-exported through the
  prelude. There are no engine-owned math wrappers.
- Multi-field values use builder-style construction with named required
  fields (`SpriteInit::new(...).z(..).flip_h(true)`), and methods that reveal
  units (`LoopRegion::seconds`).
- Effects are named values with intent constructors (`ColorTransform::flash`,
  `::grayscale`) rather than parallel setters or boolean traps.
- Vocabulary is concrete: build/create/load/unload/destroy, not
  "materialize".
- This is a prototype with no external users, so APIs are replaced cleanly.
  No deprecated aliases or compatibility shims, unless persisted data or a
  shipped consumer needs them.

## Consequences

- Breaking changes are cheap and expected, so the guide, docs snippets, and
  examples must change in the same commit.
- New public API should be checked against
  `spec/patterns/readable-game-facing-api.md`.
