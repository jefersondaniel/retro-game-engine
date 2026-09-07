# Plans

This directory contains plan files for non-trivial work. Plans are the bridge between the constitution/reference docs and implementation.

Read `AGENTS.md` before creating, reviewing, gating, or implementing a plan. This README only summarizes the local directory conventions.

## File Layout

- Keep plans flat in this directory.
- Use zero-padded IDs and kebab-case slugs.
- Top-level plan example: `0001-engine-bootstrap.md`.
- Child plan example: `0001.01-window-loop.md`.
- Grandchild plan example: `0001.01.01-event-queue.md`.
- Parent/child relationships live in YAML frontmatter via `parent:`, not only in filenames.

## Before Drafting

- Read `AGENTS.md`.
- Read `spec/constitution.md`.
- Read `spec/roadmap.md` and account for current product direction.
- Read `spec/backlog.md` and account for relevant deferred work.
- Read `spec/references/README.md` and then the relevant reference files.
- Read `spec/patterns/README.md` and applicable pattern files.
- For example or docs work, apply `spec/references/bevy-examples.md` and `spec/patterns/platform-neutral-examples.md` when relevant.
- For code work that touches large or mixed-responsibility Rust source, apply `spec/patterns/split-large-source-files.md` and make decomposition explicit in the plan.

## Status

Do not add a `status` frontmatter field. A plan is done when its implementation is merged. After merge, append a trailing `Status` section with PR or commit references and any follow-ups.

## Platform scope supersession

Plan [0037](0037-remove-mobile-platform.md) cancels standalone mobile support.
Earlier plans retain their original four-host decisions and verification history;
the current constitution requires native desktop, web (wasm), and libretro only.
Mobile work in older out-of-scope lists is cancelled rather than pending.
