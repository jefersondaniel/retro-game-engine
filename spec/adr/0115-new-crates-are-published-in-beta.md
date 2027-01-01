# 0115. New crates are published in beta

- Status: Accepted
- Date: 2026-12-31
- Amends: [0106](0106-playstation-vita-host.md), [0107](0107-a-webrtc-link-between-two-players.md) and [0114](0114-vita-games-outside-the-engine.md) (`rge-vita` and `rge-net` are published)

## Context

`rge-vita` and `rge-net` were kept off crates.io until they had been tried on more
hosts. A game had to take them from the engine's repository, and `rge-engine` with
them, or Cargo builds the engine twice and the two do not fit together. Such a game
cannot follow the releases as others do.

## Decision

- Both are published with the other crates, in their version
  ([0102](0102-crates-io-and-github-pages.md)). A new crate meant for games is from now
  on published with the first release that has it.
- One that has not been tried where it is meant to run says that it is in beta, in its
  description, at the top of its readme and in the guide, with what was tested.
- `rge-vita` is empty for every other target, so a machine without VitaSDK can publish it.
  Cargo's own check before the upload then builds nothing of it: on pull requests that
  change it, CI checks the packaged crate for the Vita.

## Consequences

- A game names a version of these crates, as for `rge-engine`.
- The Vita's linker script, packaging and corrected libraries stay in the repository, so
  a program is still built with the scripts of the tag of that version.
- `scripts/check_standalone_game.py` builds a game with `rge-net`, which no other
  published crate brings in.
- The first publish of a name needs a token, and trusted publishing set up after it. The
  Release workflow stops before the tag while a name is missing on crates.io. It cannot see
  whether trusted publishing is set up: without it the release stops halfway, and a run with
  the tag finishes it.
