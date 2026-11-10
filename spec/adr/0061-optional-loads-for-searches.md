# 0061. Optional loads for searches, and a content root that says where it came from

- Status: Accepted
- Date: 2026-11-09
- Amends: [0047](0047-missing-assets-fail-with-asset-not-found.md) (its consequence that every miss logs a warning)

## Context

[ADR 0047](0047-missing-assets-fail-with-asset-not-found.md) lets a game
search several places for a file by loading each one and moving on when it
fails with `AssetNotFound`. Every failed load also logs a warning, before the
game has seen the answer. A search that finds its file in the third place
therefore logs two warnings for files nobody needed, and one that finds it
nowhere logs one per place but never says what was being looked for. Changing
the game's own message cannot fix that, because the warnings come first.

Precedent separates the question from the load. Godot's
`ResourceLoader.exists` answers without an error, while `ResourceLoader.load`
"prints an error if no file is found at the specified path"
([docs](https://docs.godotengine.org/en/stable/classes/class_resourceloader.html)).
Bevy (v0.16.0, `crates/bevy_asset/src/server/mod.rs`) logs every failed
`AssetServer::load` with `error!` and has no quiet load; a quiet existence
check goes to the `AssetReader`, whose `read` returns
`AssetReaderError::NotFound` without logging. Probing before loading is what
ADR 0047 avoided: it costs a second request per place on the web.

The desktop content root has the same kind of problem. A missing file's
message always advised running from the workspace or passing `--content`,
even when `--content` or `RGE_CONTENT_DIR` had chosen the root.

## Decision

- **Required and optional loads.** `load`, `load_binary` and
  `load_binary_range` are required loads: every failure is a warning, as
  before. `load_optional::<T>`, `load_optional_binary` and
  `load_optional_binary_range` load the same way, share handles with them,
  and keep the typed `AssetNotFound` error, but log a missing file at debug
  level only. The game owns the search and reports its outcome.
- **Only a missing file is quiet.** Any other failure of an optional load
  (I/O, network, server, decode, `AssetRangePastEnd`) is a warning.
- **A required load is never quietened by an optional one.** A required
  request that joins an optional one in flight makes it required. One that
  reuses a handle whose miss was quiet reports that miss then, once.
- **Generic handles only.** Pictures, sounds and fonts report errors as
  strings and cannot carry `AssetNotFound` yet, so they have no optional
  form; their loads stay required.
- **The root says what chose it.** Desktop takes `--content`, else
  `RGE_CONTENT_DIR`, else the working directory, and a missing file's message
  names which. Only the working-directory root suggests passing `--content`.
  iOS names the app bundle.

## Consequences

- A search logs nothing for the places it passes and one message of its own
  when it ends, whichever way it ends. A game that wants the old behaviour
  keeps using `load_binary`.
- A game that loads optionally and never reports a miss hides it. The debug
  log still names every place tried.
- The bookkeeping is a set of handles in flight and a map of unreported
  misses, cleared when a handle is unloaded; it costs nothing per frame.
