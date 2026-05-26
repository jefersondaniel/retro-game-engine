---
id: readable-game-facing-api
applies_to: [framework, helper]
related: []
---

# Pattern: Prefer Readable Game-Facing APIs

**Do.** Design public and example-facing APIs around named domain/math types, direct intent-revealing methods, clear defaults, and builder-style initialization for values with several optional fields.

**Avoid.** Making game code spell common intent through anonymous tuples, repeated mutable field assignment, boolean traps, or generic transformation methods when a small named operation would read better.

**Why.** Game examples are the API's teaching surface; tuple-heavy positions, verbose init blocks, and names like `set_non_uniform_scale` for ordinary flips make simple game logic look mechanical and hide intent from reviewers.

**When it applies.** Any plan or implementation that changes `Game`-facing types, renderer/audio/asset constructors, sprite/text/layer initialization, transform APIs, examples, or guide snippets.

**Origins.** Surfaced after sprite flip and initialization work: `SpriteInit` examples required multiple field assignments with tuple positions, origins, and scales, while flip behavior was exposed through a generic non-uniform scale API instead of direct horizontal/vertical flip operations.

**Notes.** A math crate such as `glam` is a likely public-API improvement, but adding it is an external dependency and should be a locked decision. Prefer examples that read like `SpriteInit::new(layer).position(vec2(420.0, 185.0)).origin(vec2(9.0, 9.0)).scale(vec2(1.5, 0.75))` and direct methods like `flip_h` / `flip_v` when those concepts are first-class.
