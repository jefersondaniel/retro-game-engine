---
id: 0035
title: Connect Learning Paths to a Complete Construct Reference
layer: helper
locked_decisions:
  - "Public information architecture: add /tutorials and /reference beside the four approved roots, or nest them under /quick-start and /concepts?"
  - "Reference presentation and tooling: generate complete Godot-style tables inside Zola with a pinned docs-only rustdoc JSON toolchain, or use stable rustdoc pages for complete member details?"
  - "Reference completeness: cover all implemented game-facing constructs and members, classify host-only APIs separately, and link dependency-owned APIs to their upstream documentation?"
---

# Connect Learning Paths to a Complete Construct Reference

## Context

The user wants an overview that explains the engine, intermediate pages that
teach practical work, and a page for each construct that starts with its purpose
and a small tutorial before listing methods, enum variants, and features. The
current site has useful prose and runnable examples, but little support for
looking up a construct or discovering its complete API.

Exploration used `feat/bootstrap` at
`8aa0c91d5a0b5ee7556d581506fa06ef6bb7b5a4`. The current generator tracks 26
topic-level coverage rows, not public members. Its teaching-depth check counts
headings and words; the evidence strings are curated labels. Only two managed
compiled snippets are embedded, both in Quick Start. An actual missed mismatch
is `concepts/atlases-sprites.md` recommending `is_ready` and `is_failed` where
the implemented region query is `Renderer::atlas_region_status`.

Plan `0031` already approves complete implemented-feature coverage, Zola,
blocking docs checks, and a separate manual gallery/deployment build. It locks
the public roots to `/quick-start`, `/concepts`, `/examples`, and `/advanced`.
The user subsequently delegated all plan decisions to the main assistant. The
choices below deliberately extend that URL decision and introduce docs-only
extraction tooling; they do not change engine toolchains or runtime contracts.

Reference anchors: constitution §§2–8; guide §1 (lifecycle, ownership, loading,
audio), §§3.1–3.12 (tasks), §6 (API groups), and Appendix B (host authors).
Guide §6 explicitly contains a selected renderer surface, so it cannot serve as
an exhaustive member inventory. Implementation declarations supply signatures;
the constitution and approved guide/plans remain authoritative for promised
behavior. A disagreement must be resolved, not hidden by generation.

Apply `readable-game-facing-api`, `platform-neutral-examples`, and
`split-large-source-files`. Consult `spec/references/bevy-examples.md` §§8–10
for checked tutorial sources and the distinction between teaching and reference.

### External reference research

Godot was inspected at `6220ead4fa06611918e371e6f51d7b9a3aefe53c`:

- [Sprite2D.xml](https://github.com/godotengine/godot/blob/6220ead4fa06611918e371e6f51d7b9a3aefe53c/doc/classes/Sprite2D.xml)
  separates purpose, explanation, tutorial links, members, and member descriptions.
- [AudioStreamPlayer.xml](https://github.com/godotengine/godot/blob/6220ead4fa06611918e371e6f51d7b9a3aefe53c/doc/classes/AudioStreamPlayer.xml)
  places units, defaults, and control interactions beside the relevant members.
- [make_rst.py](https://github.com/godotengine/godot/blob/6220ead4fa06611918e371e6f51d7b9a3aefe53c/doc/tools/make_rst.py)
  generates summary/detail sections and validates symbolic references. The
  [published Sprite2D page](https://docs.godotengine.org/en/stable/classes/class_sprite2d.html)
  demonstrates the resulting navigation. A small tutorial on every principal
  construct page is our adaptation, not a claim about every Godot class page.
- Bevy's pinned
  [file_code_block.md](https://github.com/bevyengine/bevy-website/blob/98b5d77/templates/shortcodes/file_code_block.md)
  illustrates extracting displayed code from checked Rust sources.

Godot's nodes, inheritance, signals, and ownership semantics are not engine
requirements. Our sprite is an `ItemId` operated on through `Renderer`; the docs
must not invent a `Sprite` object or `SpriteId` type to imitate Godot.

The official [Cargo rustdoc documentation](https://doc.rust-lang.org/cargo/commands/cargo-rustdoc.html)
identifies JSON output as experimental/nightly-only. Stable HTML supports a
complete normal Rust API reference, but does not expose a stable structured
inventory for generating custom Zola member tables. These are distinct options.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Public information architecture: add `/tutorials` and `/reference`, or nest them under `/quick-start` and `/concepts`? | Add `/tutorials` and `/reference`; preserve existing routes | Separate learning by task from lookup by construct, using the user's delegated decision authority. |
| 2 | Reference presentation and tooling: custom Zola tables from pinned docs-only rustdoc JSON, or stable rustdoc member pages? | Integrated Zola tables from pinned docs-only rustdoc JSON | Meets the requested complete, readable tables while deriving signatures from compiler output; engine builds remain stable Rust. |
| 3 | Reference completeness: all implemented game-facing constructs/members, separate classification for host APIs, upstream links for dependency APIs? | Complete game-facing coverage with explicit host/dependency classifications | Covers what game authors can use, including non-prelude types, without presenting host plumbing as game setup. |

### Alternatives considered

1. **Recommend separate `/tutorials/` and `/reference/` sections.** Readers can
   choose learning by task or lookup by name directly. Preserve all existing
   routes and cross-link them. The compatible alternative is
   `/quick-start/tutorials/` and `/concepts/reference/`; it keeps the existing
   top-level URL decision but makes these two new purposes less visible.
2. **Recommend custom Zola construct pages to match the requested experience.**
   Generate member signatures and inventories from compiler-resolved rustdoc
   JSON; author rationale, tutorials, and semantic explanations. This requires
   a pinned nightly used only for docs extraction and native docs-tool
   dependencies for JSON/schema handling (`serde`, `serde_json`, and compatible
   `rustdoc-types`). Exact compatible versions are selected and recorded in the
   pipeline child after approval. The engine and its normal checks stay on
   stable. The lower-maintenance alternative is stable rustdoc, enriched with
   purpose/tutorial prose and linked from Zola: it provides complete member
   details, but does not supply the requested complete summary tables in the
   custom site layout. Do not promise those two results are identical.
3. **Recommend complete game-facing coverage.** Include types reachable through
   the public facade even when absent from the prelude. Account for every export
   as game-facing, host-facing, dependency-owned, or intentionally hidden, with
   an explanation. Host-only API expansion remains a separate follow-up; retain
   and link the current advanced host guide. The larger alternative is a full
   host-author reference in this same delivery. A smaller alternative covers
   only the common game types first, explicitly leaving a coverage backlog.

## Proposed Approach

This is a parent plan. Draft and review three leaf plans using the selected
options; this parent itself is not implemented. The decision table supersedes
the earlier alternative discussion wherever that discussion remains conditional.

### Reading paths and intermediate tutorials

Reshape `docs/content/_index.md` around three explicit reader needs: understand
the engine, build something step by step, and look up an API. Keep Quick Start's
run-an-example and start-a-new-crate paths. Expand the engine overview with a
small glossary and relationships: `Game` receives `FrameContext`; it submits
loads through `Assets` and uses the resulting handles through `Renderer` or
`Audio`; input snapshots are read each frame; retained IDs are updated rather
than recreated. Explain handle, owner, retained item, configuration, mutation,
loading/installing/ready, and logical coordinates before relying on those terms.

Add intermediate walkthroughs with prerequisites, a visible goal, short ordered
steps, expected result, troubleshooting, and next steps:

- Load an image, create a layer and sprite, then move it from input.
- Turn a spritesheet into an animation by changing its source region.
- Add text and sound feedback, including browser audio unlock and cleanup.
- Build and release a small scene with clear resource ownership.

Reuse the existing neutral example crates and dedicated docs snippet sources;
do not fork a game by host. Each tutorial should teach a bounded task without
requiring the reader to decipher `platform-scene` first. API names link to
construct/member anchors; construct pages link back to tutorials and runnable
examples. Concepts remain the place for deeper mental models, and Advanced
retains game-owned policies and host integration.

Update `docs/templates/base.html`, `page.html`, `partials/docs-nav.html`, and
`docs/static/site.css` with a task-oriented tutorial path, alphabetical and
subsystem reference indexes, breadcrumbs, and an on-page contents list. Long
tables must scroll within their content column on small screens. Use native
links and accessible HTML; no new frontend framework or hosted search service.
A reference index must support browser find by type/member name even without
JavaScript. Search enhancements beyond that are not prerequisites.

### The construct-page contract

Each principal construct page should answer these questions in this order:

1. **Why does it exist?** One short explanation, the problem it solves, and when
   to choose it. State whether it is a subsystem, handle, ID, configuration,
   value, trait, or error, and identify its owner.
2. **How do I use it?** A small checked tutorial with explicit setup and
   create/load → use → update → cleanup where applicable. Supporting enums and
   value types can embed a small usage example and link the owning workflow;
   do not inflate each trivial type into a full game tutorial.
3. **What is available?** Tables of methods/functions, public fields, enum
   variants (including tuple/named payload fields), associated constants/types,
   and engine-defined trait members.
   Each row has the real name/signature, a useful description, and a detail
   anchor. Link standard/blanket trait implementations rather than burying
   game operations under repeated boilerplate.
4. **What exactly happens?** Detail parameters, units, defaults where defined,
   return values, failures, loading behavior, mutation versus replacement,
   ownership/stale-handle behavior, and relevant target/feature limitations.
   A generated signature cannot establish those behavioral facts by itself.
5. **Where next?** Related constructs, task guides, runnable examples, and
   source links tied to the built revision.

Handle pages need an additional **owner operations** table: for `Sound`, show
`Audio::play`, `Audio::sound_status`, and `Audio::unload_sound`. Generate the
signature from the actual owning type, then link to its canonical detail entry.
Owner relationships are curated and validated against the compiler inventory;
they are not inferred from arbitrary parameter-name searches.

For example, the **Sprites** construct page would introduce a retained textured
quad identified by `ItemId`, teach creation with `SpriteInit` and later patches
with `SpriteMutation`, and include these rows in its complete owner table:

| Operation | Description |
|---|---|
| `Renderer::create_sprite(source, init) -> Result<ItemId>` | Create a retained sprite from an image, atlas region, or palette variant. |
| `Renderer::update_sprite(item, mutation) -> Result<()>` | Patch selected sprite properties without recreating it. |
| `Renderer::destroy_item(item) -> Result<()>` | Release the retained item through its owner. |

This is a presentation sample, not an exhaustive inventory or a proposed new
API. Separate generated tables account for all `SpriteInit`/`SpriteMutation`
builders and all three `SpriteSource` variants. Related-type anchors must make
the sprite-specific page discoverable from `ItemId` without implying that every
`ItemId` is a sprite.

### Coverage inventory

Start from `crates/engine/src/lib.rs` and the resolved exports of `engine-core`,
not only `engine::prelude`. Classify non-hidden exports and their reachable
members. These families define editorial coverage, not a hard-coded substitute
for the actual inventory:

| Family | Examples and important boundaries |
|---|---|
| Lifecycle | `Game`, `FrameContext`, `GameConfig`, `run!`, `HostEffect`, package features |
| Loading | `Assets`, `Asset`, `Handle<T>`, readiness/borrow/binary types, `Loader`, `LoadDeps`, streams, paths and load errors |
| Images | `Image`, `ImageData`, indexed data, palettes, variants and masking |
| Retained rendering | `Renderer`, layers, `ItemId`, sprite builders/mutations/sources, atlases and regions |
| Geometry and draw state | Mesh types, transforms, colors, blending, clipping, filtering and wrapping |
| Viewport | Viewport configuration, projection, bounds/errors and logical coordinates |
| Text | Text builders/options, fonts, bitmap pages/glyphs/metrics, alignment and snapping |
| Audio | `Audio`, sound payloads/data, PCM, parameters, loop regions, playback handles and groups |
| Input | Config/bindings/control enums/constants and all snapshots exposed by `FrameContext.input` |
| Diagnostics | Readiness, stale-handle errors, render statistics and relevant error variants |

Mixed-purpose types need member-level audience labels. Construction, load
transports, backend traits and extraction internals must not appear as steps
game authors should perform. Reexported `glam` APIs link to version-matched
upstream documentation; document the engine's coordinate/unit conventions here.
The inventory must distinguish a missing page from a deliberate exclusion.

### Generation and authored content

For the recommended custom-page option, add cohesive modules under
`tools/docs-generator/src/reference/` for importing the pinned JSON schema,
resolving public exports, audience/owner mappings, rendering, and validation.
Keep CLI orchestration thin and use `//!` orientation comments. Existing modules
are below 500 lines; extract reference responsibilities instead of adding them
to `metadata.rs` or `validate.rs` as a second subsystem.

Compiler output supplies identities, exact signatures, fields, variants,
associated items, documentation and links. Author method descriptions beside
Rust declarations where practical; construct introductions/tutorials belong in
clearly identified authored content. Generated content must have explicit
ownership and a reproducible `generate`/`check` path. Do not hand-edit generated
tables, scrape rustdoc HTML, or expand the current small metadata reader into a
Rust parser. Check rustdoc schema/toolchain compatibility before writing any
output, and report the pinned local regeneration command on failure.

Use canonical public export/member paths for persistent links, with explicit
aliases where needed; compiler-local JSON IDs must not become public anchors.
Fixture-test multiple reexports and collisions. Track generated reference
outputs separately from authored pages. Removing a construct must fail freshness
checks for its old generated page, and regeneration must remove only known
generated orphans. The current example-only orphan detection is insufficient.

The pipeline child must prove reexports, split `impl` blocks, generic types,
trait/default methods, macros, cfg/feature differences, and hidden items on a
small fixture before scaling content. Derive a canonical inventory from relevant
feature/target configurations; do not label a native-only export universally
available. Record a readable generated inventory and its provenance; raw JSON,
compiler scratch, rendered site files and gallery artifacts remain ignored.

Bound extraction configurations to those needed to establish the chosen public
surface. Separate compiler extraction from prose rendering; a prose-only edit
should reuse a validated local inventory. Any cache key must include the pinned
toolchain/schema, target/features, Cargo manifests/lockfile, and all contributing
Rust/build inputs. A stale or incomplete cache must regenerate or fail clearly,
never pass freshness silently. Measure cold and warm docs-check time and output
sizes in the pipeline child before setting a repeatable regression budget.
Do not embed the whole inventory or source tree in every construct page.

Extend `snippets.rs` beyond the two hard-coded Quick Start blocks using explicit
page/source/anchor mappings. Compile complete tutorial sources and extract
their displayed portions. Each intermediate checkpoint must also compile in its
stated context; a working final program does not prove that earlier steps include
the necessary setup. Verify source and anchor existence, duplicates,
stale rendered output, missing type/member coverage and broken symbolic links.
Adding a method or enum variant must produce a generated reference change or an
actionable coverage failure. Removing a referenced member must fail. Editorial
review still checks semantics and teaching quality; word counts are not proof.

If stable rustdoc is chosen, revise the pipeline child to generate and package
normal HTML, enrich declaration docs, validate links and compile examples. Keep
Zola concept summaries concise and link to complete member pages. Do not retain
custom-table acceptance criteria that this alternative cannot satisfy.

### Backlog and boundaries

This extends `Docs Gallery and Example Metadata Generator` from `0031` rather
than replacing it. After gating, link this plan there, distinguishing existing
implementation from this new depth/member-coverage work. The documentation
roadmap should place the approved work before the next platform implementation
if that remains the user's sequencing choice. Do not mark any plan merged.

Preserve the mobile/libretro runtime backlog and current evidence limitations.
Do not alter engine APIs, threading, asset lifetime or renderer/audio semantics
to make documentation easier. No runtime dependency, new site framework,
automatic deployment, gallery rebuild on every prose edit, or engine-wide
refactor belongs to this plan.

If full host-author member documentation is excluded by decision 3, record a
specific follow-up backlog entry. Versioned releases, localization, hosted
search and interactive documentation sandboxes remain outside this request;
do not create backlog entries for speculative enhancements without a recurring
need. Preserve the current advanced host guide and existing public URLs.

## Child Plans

Each child runs phases 0–6 under the delegated decision policy and uses the
selected reference strategy.

- [`0035.01-reference-generation.md`](0035.01-reference-generation.md) — Reference generation, coverage inventory, checked-snippet pipeline,
  fixture tests, CI integration and static artifact packaging.
- [`0035.02-learning-experience.md`](0035.02-learning-experience.md) — Overview, navigation, intermediate tutorials and responsive page
  templates, using the pipeline and existing platform-neutral example sources.
- [`0035.03-construct-documentation.md`](0035.03-construct-documentation.md) — Complete construct prose/member descriptions, owner-operation
  mappings, semantic audit, links, coverage completion and backlog updates.

The first child validates representative `Game`, sprite, audio and enum cases;
the third finishes all chosen inventory families. Partial generation alone is
not parent completion. Children must consume that distinction explicitly.

## Verification

Keep every Cargo invocation sequential with `CARGO_BUILD_JOBS=2`, including
docs-only nightly extraction. Record the selected toolchain/version commands
in the pipeline child; no unpinned nightly and no `RUSTC_BOOTSTRAP` workaround.

- `CARGO_BUILD_JOBS=2 cargo test -p docs-generator`: fixture tests must reject
  missing/duplicate member coverage, broken owner references, unsupported schema,
  missing snippet anchors and stale generated output.
- `CARGO_BUILD_JOBS=2 cargo run -p docs-generator -- generate`, then `check`:
  generation is repeatable; check performs no writes. Existing gallery metadata
  and generated example pages remain correct.
- `CARGO_BUILD_JOBS=2 ./scripts/check_docs.sh`: extend the existing fast path
  for the chosen reference pipeline without rebuilding the wasm gallery.
- Compile tutorial fixtures on stable native and wasm; check mobile/libretro
  API seams when fixtures change. Run meaningful doctests for new item examples.
  These checks prove snippets compile, not runtime support on pending hosts.
- `zola --root docs build`: validate site links/anchors, all existing routes,
  new section indexes, generated member tables and syntax highlighting.
- Browser-check a beginner path through one intermediate tutorial into a
  construct/member detail; verify keyboard navigation, browser find, back links
  and narrow-screen tables. Check the final static output and deployment staging
  locally without publishing a Worker.
- Record cold/warm reference-generation time and representative page/index byte
  sizes; verify prose-only rendering does not trigger an unnecessary target
  matrix and no reference page loads the full source inventory.
- Manually inspect complete pages for `Game`, `Assets`, sprites/`ItemId`,
  `Audio`/`Sound`, input snapshots and one enum. Confirm every required inventory
  family is accounted for, real owner methods are used, and no prose introduces
  unsupported platform behavior.
- Phase 6 reports diff review, approved-decision trace and a surface-by-surface
  matrix separating generated/freshness checks, compiled snippets, browser
  observations and unavailable device verification. Audit generated artifacts
  and run final clean-code, developer-ergonomics and docs-build performance
  reviews. Review cross-target claims inline; no portability agent is needed.


## Implementation Review — 2026-09-05

Implemented in the three child workstreams for PR #1; not yet merged.

- Decision trace: new tutorial/reference roots preserve prior routes; 109 authored
  construct pages introduce purpose and checked usage before compiler-derived
  members. The catalog classifies 183 exports and supplies 651 supplemental
  member descriptions. Host-author completeness remains explicitly in backlog.
- Pipeline: docs-only dated nightly/schema extraction covers native, wasm,
  libretro and Android; stable engine/tool builds remain unchanged. Complete
  engine-defined members, owner operations, enum payloads, fields and stable
  trait links remain discoverable. Compiler-only traits are recorded separately.
- Learning experience: four incremental tutorials share checked Game code and
  native packaging. Search loads on the first query. Desktop navigation and
  closed native mobile navigation/contents work without JavaScript.
- Final diff/clean-code/ergonomics review corrected synthetic impl-Trait syntax,
  case-colliding anchors, private upstream paths, stale snippet mappings and the
  BinaryAssetTaken demonstration. The docs importer is split by extraction,
  inventory, signatures, content and validation; no engine runtime source changed.
- Portability/performance review: all runtime changes are absent; native, wasm,
  Android and libretro snippet seams compile. No full inventory or search index
  is loaded on initial page navigation. Native/mobile audio-device and libretro
  frontend runtime verification remain outside this documentation change.

Verification evidence:

| Surface | Result |
| --- | --- |
| `scripts/check_docs.sh` with Zola 0.22.1 | Passed: 28 tooling tests, compiled rustdoc fixture, freshness, all snippet crates/native bins, site build and revision staging |
| Stable workspace native and wasm checks | Passed; wasm excludes the native-only docs generator |
| New snippets on Android; tutorial libretro feature | Compile checks passed; no device/frontend runtime claim |
| Four tutorial wasm games in local Chrome software WebGL | Started without exceptions or asset-load failures; movement, animation rendering, score update and scene replacement observed |
| Audible playback | Not verified; browser unlock diagnostics observed |
| Site at 1440 and 390 CSS pixels | No document overflow, intro before tables, local search and valid contents links |
| JavaScript disabled and keyboard | Native navigation toggles, visible skip-link focus and main-content jump verified |
| All 157 rendered HTML files | No broken local/same-origin hrefs, missing fragments, duplicate IDs or revision placeholders |
| Formatting and diff whitespace | Passed |

Cold full-matrix extraction took approximately 55 seconds; unchanged extraction
reused the cache in under 0.01 seconds. The largest construct HTML is Renderer at
132,606 bytes; reference index Markdown is 87,544 bytes. Search is 3,776,445 bytes
raw (264,791 bytes gzip measured locally), fetched only after a query. Enforced
limits are 512 KiB per construct Markdown, 256 KiB index Markdown and 2 MiB per
rendered reference page; coverage must never be reduced to satisfy a size limit.

Pattern review: compiler identity and authored context must remain separate;
this is documented in the authoring README and regression fixtures. No new
repository-wide engine pattern or constitutional amendment was needed.


CI follow-through: the first pushed revision exposed an existing race in
`worker_shutdown_cancels_active_decode_and_joins`. Queue activation happens
before the worker's cancellation check, so dropping immediately could correctly
cancel before decoder entry. The test now waits for a channel message from the
decoder before shutdown, then verifies exit after join. This is a narrow test-only
correction in the existing 660-line decoder module; runtime behavior is unchanged.
The focused five decoder tests and full `cargo test --workspace` passed locally.
Documentation CI completed successfully on the initial revision.


Completion audit follow-through: standard blanket trait declarations now retain
rustdoc's `blanket_impl` self type (`T`, for example), rather than combining a
concrete engine self type with unrelated original generic bounds. A regression
covers both blanket and ordinary implementations; regenerated pages preserve
all authored introductions and member details. This is documentation rendering
only. The complete warm documentation check measured 4.61 seconds in the local
completion audit (including fixture checks, snippets, Zola and source staging).
