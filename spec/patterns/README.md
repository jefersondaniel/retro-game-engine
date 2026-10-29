# Patterns

Each file here is one short, recurring lesson: a Do/Avoid pair, why it matters,
when it applies, and where it came from. Patterns sit between a one-off code
comment and a principle:

- A surprise that happens once goes in a code comment or the commit body.
- When the same lesson shows up a second time, or will clearly recur, write a
  pattern here.
- When a pattern becomes a rule every change must follow, write an ADR and add
  it to [`../principles.md`](../principles.md).

Don't write a pattern for something already covered by a principle, an ADR, or
the engine guide.

## Using patterns

Before changing an area, check for patterns that apply to it, and follow them
during self-review. When a pattern shaped a non-obvious choice, mention it in
the code comment or PR description.

## File layout

- `README.md` (this file) and `TEMPLATE.md` are infrastructure, not patterns.
- `<kebab-case-slug>.md`: one pattern per file. The slug reads as a rule and
  matches the frontmatter `id:`.

Keep each pattern under about 30 lines. A longer pattern is usually two
patterns, or an ADR.
