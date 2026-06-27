+++
title = "Resource Lifetime And Stale Handles"
+++

Built-in assets are store-backed handles with explicit owner-side unload or
destroy methods. Runtime items, layers, and audio groups are ID-based and have
explicit destroy calls.

Destroy and unload calls are idempotent. Non-idempotent operations on stale
handles or IDs return a concrete `StaleHandle` error through `anyhow::Error`
instead of panicking. Generation checks prevent stale handles from resolving to a
new unrelated resource.

Destroying a layer cascades to its items. Destroying an audio group stops active
members. Unloading a sound tears down backend sidecars and stops or finishes
queued/active playbacks using that sound.
