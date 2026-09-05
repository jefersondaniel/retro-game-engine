# Construct reference authoring

Author `<slug>.md` here with ordinary Zola frontmatter, a purpose paragraph,
a checked usage example, and `<!-- API: engine::Type -->` where the compiler-derived
member tables belong. Generated pages live in `docs/content/reference/`; do not
edit those outputs. Every game-facing construct has one canonical API marker.

`catalog.json` has `schema_version: 1`, an `exports` map keyed by `engine::Type`,
an optional `members` map keyed by `engine::Type::member`, and a `member_docs` map
of supplemental Markdown descriptions. Export entries contain `audience`
(`game`, `host`, `dependency`, `hidden`), `page` (slug), `family`, optional
`owner_operations`, `reason`, `upstream_url`, and `alias_of`. Game entries require
a page/family; host/hidden entries require a reason; dependency entries require
a version-matched upstream URL. Member overrides contain audience/reason.

Use exact compiler symbols for owner operations. Fields and methods with the
same name use distinct canonical keys: fields use `engine::Type::field::name`,
methods use `engine::Type::name`. Enum variants use `engine::Type::Variant`.
Trait implementations are listed separately using their full trait identity;
engine-authored implementations remain discoverable without expanding blanket
trait boilerplate. Compiler inventory errors print the available symbol.

Member explanations come from declaration rustdoc and supplemental `member_docs`.
Write useful behavior, units, failure and ownership details; never copy signatures
or use generic placeholder sentences to satisfy coverage. Principal introduction
paragraphs and examples belong in the Markdown templates before the API marker.

Checked snippets retain `// ANCHOR: name` / `// ANCHOR_END: name` in Rust and
`<!-- BEGIN COMPILED: name -->` / `<!-- END COMPILED: name -->` in Markdown.
`docs/snippets/manifest.json` maps `{page, source, anchor, block}`; page may point
here or to authored tutorial content. The generator expands snippets before APIs.

Run `CARGO_BUILD_JOBS=2 ./scripts/extract_reference.sh`, then
`cargo run -p docs-generator -- generate` and `cargo run -p docs-generator -- check`.
The extraction uses the dated toolchain in `extraction.json`; normal tooling and
engine checks remain stable. Raw compiler JSON is ignored under `target/`.
`inventory.json` is generated and committed; it never contains transient compiler
IDs, timestamps, machine paths or the current Git commit hash. `check` does not
write tracked documentation, but extraction may update ignored compiler caches.

The docs compiler may expose internal/nightly upstream trait implementations.
The normalized inventory records these in `compiler_trait_exclusions`; they do
not appear as stable game operations. Standard trait paths use public reexports
and link to their own upstream trait pages. Engine-authored trait members retain
the full implementation context and generic bounds.
