---
id: 0031
title: Build Online Documentation and Wasm Example Gallery
layer: helper
locked_decisions:
  - "Documentation scope: should the first implementation ship a staged docs MVP with sync tooling and representative coverage, or attempt complete public coverage of every framework feature in one release?"
  - "Static site generator: should the docs site use Zola, mdBook, or a custom Rust/static generator?"
  - "Public information architecture: which stable section names and URL roots should the site expose for onboarding, concepts, runnable examples, advanced material, migration guides, and contribution docs?"
  - "Online hosting and deployment: should the first docs site target local/static builds only, GitHub Pages, Cloudflare Workers, Cloudflare Pages, or another deployment target?"
  - "Docs tooling placement and target policy: should docs tools be native-only workspace members with target-check exclusions, native-only non-workspace tools invoked by manifest path, or target-portable workspace crates?"
  - "Runnable wasm artifact distribution: should gallery artifacts remain local-only ignored output initially, or be packaged as release/deployment artifacts outside source control?"
  - "Wasm gallery build trigger: should runnable HTML5 examples be rebuilt on every docs change, or only through an explicit manual/release artifact build while normal docs checks stay fast?"
  - "Docs synchronization enforcement: should framework changes be blocked by generated-doc freshness and coverage checks in CI/scripts, or should sync remain a manual review checklist initially?"
  - "Quick Start teaching path: should the beginner path modify/run existing examples first, or create a new minimal game crate/template first?"
---

# Build Online Documentation and Wasm Example Gallery

## Context

The project has enough public framework surface and examples that manual README maintenance is becoming the wrong synchronization point. The user-facing docs should teach the engine from first contact through advanced topics, provide runnable HTML5 examples based on the existing platform-neutral examples, show each example's source with syntax highlighting, and keep docs honest whenever framework APIs or examples change.

This plan consumes the open `Docs Gallery and Example Metadata Generator` backlog item. It also aligns with the roadmap's wasm-first MVP and wasm example gallery direction: browser examples should become easy to run and compare while preserving the constitution's single `Game` implementation contract across native, mobile, wasm, and libretro. Relevant anchors are constitution §§2 and 8, guide §1 for the `Game` contract and host seams, guide §3.1-§3.12 for feature topics, guide §4 for an end-to-end example, and guide §6 for public API signatures. It applies `spec/patterns/platform-neutral-examples.md`, `spec/patterns/readable-game-facing-api.md`, and `spec/patterns/split-large-source-files.md` where child plans add examples or Rust tooling.

Reference research supports a phased child-plan implementation even though the first public launch should be complete. `spec/references/bevy-examples.md` shows a mature split between in-repo examples, Quick Start, Book/concepts, migration guides, and runnable web examples; metadata-driven README/gallery generation; compiled anchored snippets for tutorial code; and separate fast static-site checks from heavy wasm artifact builds. Current upstream verification against Bevy (`bevy@cbfaae46da0a10f69e1b60f60255c9aca8143a8a`) and Bevy website (`bevy-website@412933161d467de9722278e651569801bcda0953`) confirms the same patterns still exist in source: `Cargo.toml`, `tools/build-templated-pages/src/examples.rs`, and `.github/workflows/ci.yml` keep example metadata and generated README freshness connected; `tools/build-wasm-example/src/main.rs` owns wasm-bindgen builds; `bevy-website/config.toml`, `content/learn/`, `templates/layouts/example.html`, and `templates/shortcodes/file_code_block.md` provide the site, runnable example, syntax highlighting, and compiled-snippet precedents. These sources are advisory; this repo still preserves its own per-example crate metadata and platform-neutral example rule.

The repository already has useful starting points: example crates carry `[package.metadata.example]` blocks, root `Cargo.toml` has `workspace.metadata.example-category.basics`, `examples/README.md` states it is manual until a generator reads example metadata, and `examples/wasm/` is a shared static shell that imports ignored `wasm-bindgen` output from `examples/wasm/target/`. There is no existing `docs/` tree, no `tools/` workspace, and no GitHub workflow directory, so the implementation must introduce docs/tooling structure deliberately. The authoritative API/design contract remains `spec/references/game-engine-guide.md` plus the constitution and approved locked decisions; public docs are the teaching and publication layer and must not contradict those artifacts.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Documentation scope: should the first implementation ship a staged docs MVP with sync tooling and representative coverage, or attempt complete public coverage of every framework feature in one release? | Complete first release | The first public docs launch should cover every framework feature instead of shipping with intentional public-doc gaps; format-specific compatibility fixtures do not need public pages when generic docs teach the underlying API. |
| 2 | Static site generator: should the docs site use Zola, mdBook, or a custom Rust/static generator? | Zola | Zola matches the Bevy reference, supports shortcodes and syntax highlighting, and fits custom runnable example pages. |
| 3 | Public information architecture: which stable section names and URL roots should the site expose for onboarding, concepts, runnable examples, advanced material, migration guides, and contribution docs? | `/quick-start`, `/concepts`, `/examples`, and `/advanced`; no migration or contribute section for first launch | The first version has nothing to migrate from and should focus on teaching library users rather than contributor documentation. |
| 4 | Online hosting and deployment: should the first docs site target local/static builds only, GitHub Pages, Cloudflare Workers, Cloudflare Pages, or another deployment target? | Cloudflare Workers | The user explicitly pivoted the approved hosting target from GitHub Pages to a Cloudflare Worker named `retro-game-engine`. |
| 5 | Docs tooling placement and target policy: should docs tools be native-only workspace members with target-check exclusions, native-only non-workspace tools invoked by manifest path, or target-portable workspace crates? | Native-only workspace tools with target-check exclusions | Docs tools should be easy to run with Cargo while avoiding false wasm/mobile requirements for filesystem/site tooling. |
| 6 | Runnable wasm artifact distribution: should gallery artifacts remain local-only ignored output initially, or be packaged as release/deployment artifacts outside source control? | Release/deployment artifacts outside source control | Public gallery pages need runnable artifacts, but generated wasm-bindgen output and `.wasm` blobs must not become source files. |
| 7 | Wasm gallery build trigger: should runnable HTML5 examples be rebuilt on every docs change, or only through an explicit manual/release artifact build while normal docs checks stay fast? | Manual `workflow_dispatch` GitHub Actions build | A manual workflow keeps normal docs checks fast while giving maintainers an explicit path to rebuild gallery artifacts. |
| 8 | Docs synchronization enforcement: should framework changes be blocked by generated-doc freshness and coverage checks in CI/scripts, or should sync remain a manual review checklist initially? | Blocking scripts/CI checks | Framework changes should not merge with stale generated docs, missing metadata, or undocumented feature/API drift. |
| 9 | Quick Start teaching path: should the beginner path modify/run existing examples first, or create a new minimal game crate/template first? | Both paths | Users should get a fast win by modifying an existing example, then learn how to start their own minimal game. |

## Proposed Approach

Create the documentation system as a parent plan with child plans. The parent is not implemented directly; each child runs the full planning workflow before code/docs changes. The approved scope is a complete first public docs release: the first launch should include the site architecture, metadata-driven generation, runnable wasm gallery, synchronization checks, and public documentation coverage for every implemented framework feature.

Adopt a docs structure that separates audiences and validity guarantees. The first public URL roots are `/quick-start`, `/concepts`, `/examples`, and `/advanced`. Do not add public migration-guide or contribution sections in the first launch; the engine has no release migration story yet and this docs site is for users of the library, not contributor onboarding. Child `0031.01` must apply these roots, choose landing order, and define redirect/alias policy before publishing URLs so the project does not pay avoidable reorganization cost later.

Format-specific routes from the initial pre-release deployment may be retired without aliases when preserving the old route would keep excluded terminology in the public site. Generic replacements remain discoverable through the four stable section roots rather than exposing compatibility-fixture names indefinitely.

- `docs/quick-start/` teaches first contact through compiled anchored snippets. It starts by running and modifying an existing example, then shows how to create a minimal new game crate/template.
- `docs/concepts/` explains framework concepts by topic: game loop, assets/loading, sprites, atlases, meshes, text, audio, input, layers/transforms, viewport/projection, blend modes, clipping, palette/indexed images, custom loaders, resources/lifetime, host targets, and diagnostics.
- `docs/examples/` provides runnable HTML5 pages for publication-eligible wasm examples. Each page includes a canvas runner, build/run commands, troubleshooting notes where relevant, and syntax-highlighted source from the actual example crate without turning temporary sibling-host readiness into the learning path.
- `docs/advanced/` holds deeper game-agnostic pages and case studies after the basic concept page exists: batching/performance, custom asset pipelines, content-driven games, time and simulation, state snapshots, advanced audio/text, portability, and host integration.

Keep the docs aligned with existing examples instead of forking new host-specific game logic. Generic teaching examples become the initial gallery inventory. Format-, license-, or compatibility-specific fixtures may set `public_docs = false` with a required rationale; they remain buildable source examples but are omitted from public indexes, pages, coverage evidence, and deployment lists. Complete public coverage means every implemented framework feature is taught, not that every repository fixture receives a public route.

Introduce a docs/example generator without replacing the existing example metadata convention: per-example crate `[package.metadata.example]` remains the source of truth, with root category metadata for grouping and an optional rationale-bearing `public_docs` visibility flag. The child plan must decide only compatible implementation details: how structured metadata differs from human style comments and how rationale comments are validated. If implemented in Rust, avoid a single large CLI file: keep `main.rs` thin, put testable logic in modules such as workspace discovery, metadata validation, README rendering, gallery/frontmatter rendering, coverage, and filesystem command adapters, and start every non-trivial Rust file with a `//!` orientation comment. Generated markdown that is intended source, such as `examples/README.md` or checked-in docs index pages, should be committed and freshness-checked. Generated wasm-bindgen JavaScript, `.wasm` blobs, optimized artifacts, screenshots, and temporary gallery bundles remain ignored build/release/deployment output, never source-controlled files.

Introduce a wasm gallery builder separately from the metadata generator. It should wrap the existing manual pipeline from `examples/wasm/README.md`: `cargo build --target wasm32-unknown-unknown -p <example>`, `wasm-bindgen --target web`, and static serving from the workspace root so root-relative example asset paths work. Child `0031.03` must decide the production routing for `/examples/assets/...` before online deployment: either serve docs from an origin/root that preserves those paths or copy/mirror assets into equivalent docs output paths without rewriting example game asset paths. The shipped-gallery path should use a release/size-oriented wasm profile, correct `application/wasm` headers where hosting requires them, compression/cache expectations, and size/build-time reporting; debug wasm builds remain local-development only. The docs site runner UI can show loading/source tabs and browser troubleshooting, but it must remain docs-site wrapper UI: no engine diagnostics API, no host-specific game code, no persistent per-frame DOM polling outside the engine canvas, and no silent change to the console-first wasm diagnostics contract from plans `0026` / `0026.01`.

Make source-code rendering come from the actual code. For runnable example pages, copy or load curated example source into the generated page context and render it with the chosen site's syntax highlighter. Source tabs should prioritize shared game logic (`src/lib.rs` and the `Game` implementation), label thin host wrappers such as `src/main.rs` separately, show helper/parser files after game logic, exclude generated/build output, and define size/page-weight budgets before publishing a large inline source view. For Quick Start prose, use an anchored-snippet convention such as `// ANCHOR: name`, `// ANCHOR_END: name`, and optional `// HIDE` lines so beginner snippets are compiled but not burdened with hidden boilerplate. Heavy snippet markup should live in dedicated docs/tutorial code where possible; anchors in existing examples are allowed only when they do not obscure the example as clean game-facing teaching code. Concept and advanced pages may use short illustrative fenced snippets when compiling every fragment would add more machinery than value, but API-signature pages should link to or quote guide §6 and rustdoc when available.

Add a docs coverage matrix so "document every feature" is trackable rather than aspirational. The matrix should start from guide §3.1-§3.12 and §6 public API groups, map each feature/API area to a game-author task/question, public docs page, runnable example, source snippet, and verification status, and fail or warn according to the synchronization decision. At minimum it should track: `Game` lifecycle, `FrameContext`, assets/loading/loaders, images/indexed images/palettes, atlases, sprites, typed mutations, layers/z-order/transforms, viewport/projection/pointer mapping, blend modes, clipping, meshes, text/fonts, audio/playback/groups, input, resource release/stale handles, diagnostics/render stats, host targets, and examples.

Define synchronization and verification tiers before adding heavy checks. The expected split is a fast contributor path for metadata freshness, docs build, snippet checks, and targeted examples; a framework-change path for coverage updates and public API/docs drift checks; and a heavy manual `workflow_dispatch` GitHub Actions path for full workspace tests, all wasm gallery artifact builds, browser smoke, size reports, and optional visual evidence. CI failures should print exact local fix commands, identify the file/key/page that failed, and be documented in a maintainer-facing docs README or tooling README rather than a public contribution section.

Keep `spec/backlog.md` synchronized. This parent marks `Docs Gallery and Example Metadata Generator` as `Planned in 0031`; later child implementation should mark it `Done` only when generator/gallery implementation merges. If the chosen scope defers browser automation, screenshot diffs, versioned docs, docs.rs/rustdoc integration, mobile/libretro runnable gallery pages, migration guides, public contributor docs, or any advanced prose beyond implemented framework coverage, preserve or add backlog entries so future plans do not rediscover the gaps.

Out of scope for this parent unless a child plan explicitly gates it:

- Changing the `Game` trait, `engine::run!`, host-runner contracts, or framework API solely to make docs easier.
- Adding host-specific example game logic or per-example HTML shells.
- Committing generated wasm-bindgen output, optimized `.wasm` blobs, screenshots, or temporary gallery bundles.
- Public engine diagnostics callbacks, DOM-visible engine error overlays, or game-facing loading/progress APIs.
- Claiming mobile or libretro runtime support for examples before those host runners are implemented and verified.
- Full visual-regression infrastructure or browser automation unless a child plan deliberately takes it on.
- Changing `spec/references/game-engine-guide.md` from the authoritative API/design contract into a secondary artifact; that would require a separate explicit amendment/update workflow.

## Child Plans

- [`0031.01-docs-architecture.md`](0031.01-docs-architecture.md) - Scaffold the Zola docs site, Cloudflare Workers deployment shape, directory layout, approved public URL roots, section taxonomy, page templates, syntax highlighting, local preview commands, and output directories.
- [`0031.02-example-metadata-generator.md`](0031.02-example-metadata-generator.md) - Build metadata validation and generation for `examples/README.md`, public gallery indexes/pages, and stale-output checks from existing example crate metadata.
- [`0031.03-wasm-gallery-runner.md`](0031.03-wasm-gallery-runner.md) - Build runnable HTML5 example pages and artifact pipeline around the existing shared wasm shell without committing generated wasm output, including asset routing, release artifact profile, source-tab curation, and page-load budgets.
- [`0031.04-code-snippets-and-tutorials.md`](0031.04-code-snippets-and-tutorials.md) - Add compiled Quick Start code examples, anchored snippet extraction, syntax-highlighted source embeds, and introductory walkthrough pages that both modify an existing example and create a minimal new game with copyable commands and expected success signals.
- [`0031.05-concept-and-api-coverage.md`](0031.05-concept-and-api-coverage.md) - Create the initial concept/advanced page set and coverage matrix for guide §3 and §6 feature/API areas.
- [`0031.06-docs-sync-verification.md`](0031.06-docs-sync-verification.md) - Add scripts and GitHub Actions checks that enforce generated-output freshness, metadata completeness, docs coverage status, example import rules, verification tiers, clear maintainer error output, and manual `workflow_dispatch` wasm docs artifact verification.

## Verification

Parent verification is a roll-up of the child plans. Each child should include concrete commands and source inspections appropriate to its scope. The final parent trace should prove:

- `spec/backlog.md` marks `Docs Gallery and Example Metadata Generator` as planned or done according to merged child scope.
- The docs site has `/quick-start`, `/concepts`, `/examples`, and `/advanced` sections matching the approved architecture, and does not add public migration/contribute sections for first launch.
- Cloudflare Workers deployment is implemented for Worker `retro-game-engine`, including asset routing for root-relative example asset paths.
- Every guide §3.1-§3.12 and §6 public API feature area has a coverage-matrix row with a page/example/status owner.
- Runnable wasm gallery pages are generated from publication-eligible platform-neutral examples and include syntax-highlighted source from the real example files.
- Generated wasm-bindgen artifacts and `.wasm` blobs are absent from git-tracked source and still live under ignored/build/release output.
- Existing per-example crate metadata remains the docs/example source of truth, and stale generated docs are detected by the approved sync mechanism.
- Example docs and gallery pages do not introduce host-specific game logic, direct host-runner imports, or false mobile/libretro runtime claims.
- Quick Start snippets that are declared compiled actually compile as part of the approved verification command.
- Quick Start provides a concrete beginner path with prerequisites, first successful run, one visible code change, wasm run, troubleshooting, and next-step links.
- Public docs do not contradict `spec/constitution.md`, approved locked decisions, or `spec/references/game-engine-guide.md`.
- The approved verification-tier split keeps ordinary docs checks fast and reserves full wasm artifact/browser/size verification for the manual `workflow_dispatch` path.

Expected child-level commands include, adjusted by implementation choices:

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- approved target-check command for framework/examples, excluding native-only docs tools if that is the chosen tooling policy
- docs generator check command, for example `cargo run -p docs-generator -- check`
- docs generator update freshness check followed by `git diff --quiet -- examples/README.md docs/`
- docs site build command, `zola build`
- representative wasm gallery build commands for `clear-color`, `sprite-animation`, `mesh-basics`, `text-hud`, and `platform-scene`
- full gallery artifact build for every `wasm = true` and `public_docs != false` example on the manual `workflow_dispatch` path
- native example verification for examples marked `native = true`, using existing native smoke scripts where practical
- libretro feature/target checks reported as compile-only until visible runtime support exists
- mobile target checks when Android/iOS Rust targets are installed, otherwise reported as `not available`
- page-size/source-size and wasm raw/compressed size reports for generated example pages on the manual `workflow_dispatch` path
- manual or automated browser smoke that serves the workspace root, opens generated gallery pages, verifies canvas startup, source-code rendering, asset loading, and console diagnostics
