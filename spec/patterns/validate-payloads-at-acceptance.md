---
id: validate-payloads-at-acceptance
applies_to: [framework, host-runner]
related: []
---

# Pattern: Validate Payloads at Acceptance

**Do.** Validate externally constructible payloads at the owning subsystem's shared direct/asynchronous acceptance boundary before reserving backend resources or invoking unsafe code.

**Avoid.** Assuming callers used a checked constructor when public fields or enum variants allow direct construction.

**Why.** Constructor checks alone did not protect native image uploads from undersized backing buffers or native audio from zero-channel PCM. One subsystem preflight keeps custom loaders and direct game construction equally safe.

**When it applies.** Public image/audio/mesh data, custom loader outputs, and any safe API feeding unsafe graphics calls or indexing/division assumptions.

**Origins.** PR #1 review and plan `0033` found the same bypass independently in RGBA image and decoded PCM payloads; plan `0032.10` also established rollback for failed sound acceptance.

**Notes.** Keep checked constructors for useful early errors; share their validation logic with acceptance. Use checked size arithmetic and reject invalid mutations before changing retained state.
