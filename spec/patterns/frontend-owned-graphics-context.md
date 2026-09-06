---
id: frontend-owned-graphics-context
applies_to: [host-runner]
related: [batch-compatible-2d-quads]
---

# Pattern: Separate graphics loss from live destruction

**Do.** Give host executors explicit live-context deletion and context-loss abandonment paths, and reestablish externally mutable state at every frontend handoff.

**Avoid.** Deleting GL names from an unconditional destructor or assuming cached bindings survive another renderer using the context.

**Why.** A frontend may replace a context without a destruction callback; old names can identify unrelated objects in its replacement. Shared state can also silently corrupt presentation even when the core's own rendering looks correct. Releasing bindings before presentation is as important as restoring state before drawing.

**When it applies.** Shared GL executors, libretro hardware callbacks, mobile context loss, browser graphics restoration, and teardown paths that can run after a context disappears.

**Origins.** Plans `0027`/`0028` separate pure rendering plans from host objects; `0036.01` and `0036.03` required distinct live deletion, loss abandonment, and bidirectional state cleanup to share native execution with libretro.

**Notes.** Verify reset without destroy, destroy without immediate reset, zero-sized surfaces, and contaminated state with actual driver calls. Preserve CPU resources and within-frame batching caches; abandon only invalid GPU objects.
