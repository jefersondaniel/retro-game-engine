# Patterns

This directory accretes recurring lessons from past plans. Each file is one short pattern: a Do/Avoid pair, the reason, and a pointer to where the lesson first showed up.

Patterns are the **middle tier** between one-off plan retrospectives and the engine constitution:

- A surprise during a single plan → noted in the implementation notes, possibly nowhere else.
- That surprise shows up *again* in another plan → time to write it down here as a pattern.
- A pattern becomes load-bearing across many plans → promote it into `spec/constitution.md` as a locked rule (constitutional amendment).

The goal is to stop re-discovering the same things.

## When to write a pattern

- The same surprise has shown up **at least twice** (or is genuinely likely to recur).
- Review or implementation caught a non-obvious failure mode.
- A reusable approach worked well and we want future plans to copy it without reverse-engineering.

The main assistant is responsible for authoring patterns after a plan merges. Implementation notes surface *candidates*; the main assistant decides whether the candidate is truly recurring (vs. one-off) and writes the file with the user's input if needed.

## When NOT to write a pattern

- The lesson is captured in the constitution already.
- The lesson is captured in the engine guide already.
- It happened exactly once and is unlikely to recur — leave it in the plan's own Status/Retrospective notes.

## How assistants use them

- Exploration, drafting, review, portability review, and implementation all read this directory and apply or cite applicable patterns.
- Review flags plans that re-invent something a pattern already covers.
- Drafting copies the pattern's *Do* line into the relevant section of the plan when it applies.
- Implementation follows patterns while writing code and references any that shaped a non-obvious choice in its output.

## File layout

- `README.md` (this file) — convention. Not a pattern.
- `TEMPLATE.md` — the pattern body schema. Not a pattern.
- `<kebab-case-slug>.md` — one file per pattern. Slug should read as a rule (`avoid-blocking-in-frame.md`, `dedup-loads-by-path-type.md`, `gate-on-handle-ready.md`). The frontmatter `id:` value must match this slug exactly (without the `.md` suffix), so cross-references resolve cleanly.

When workflow instructions say "read every pattern file", they mean the slugged files only — `README.md` and `TEMPLATE.md` are infrastructure and are ignored.

Keep each pattern terse — under ~30 lines. Long patterns are usually two patterns or a constitution candidate.
