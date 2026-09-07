# Bevy Examples & Documentation — Reference

A practical reference distilled from the Bevy game engine's example suite and
documentation site, written to teach future agents how to organize, author,
build, test, and publish runnable examples and prose docs for this retro
engine across native desktop, web (wasm), and libretro.

> Scope update: plan `0037` cancels this engine’s standalone mobile support.
> Bevy’s mobile implementation below remains upstream research. Earlier adaptation
> examples with four hosts or mobile metadata are historical; current engine
> metadata and packaging cover only native, wasm, and libretro.

All file paths and quoted snippets cite two upstream repositories at fixed
commits:

- **Engine**: [`bevyengine/bevy`](https://github.com/bevyengine/bevy) at commit `3cc7161`.
- **Website**: [`bevyengine/bevy-website`](https://github.com/bevyengine/bevy-website) at commit `98b5d77`.

> **How to use this doc.** Each section names a Bevy pattern, cites the
> concrete files where it lives, and ends with an "**Adapt for this engine**"
> note giving a concrete recommendation for our workspace. To dive deeper,
> `git clone --depth 1 https://github.com/bevyengine/bevy.git` and
> `git clone --depth 1 https://github.com/bevyengine/bevy-website.git`, then
> open the cited files.

---

## Table of contents

1. [Mental model: three asset types](#1-mental-model-three-asset-types)
2. [The `examples/` folder layout](#2-the-examples-folder-layout)
3. [Per-example metadata (the dual Cargo block)](#3-per-example-metadata-the-dual-cargo-block)
4. [Example file conventions: skeleton, style, two tiers](#4-example-file-conventions-skeleton-style-two-tiers)
5. [Cross-platform portability mechanics](#5-cross-platform-portability-mechanics)
6. [CI & QA gates for examples](#6-ci--qa-gates-for-examples)
7. [The runnable WASM examples pipeline](#7-the-runnable-wasm-examples-pipeline)
8. [Documentation site structure (`learn/`)](#8-documentation-site-structure-learn)
9. [Cross-linking conventions and shortcodes](#9-cross-linking-conventions-and-shortcodes)
10. [Rustdoc and `docs.rs` integration](#10-rustdoc-and-docsrs-integration)
11. [Versioning examples and docs across releases](#11-versioning-examples-and-docs-across-releases)
12. [Recipe: adapt for the retro engine](#12-recipe-adapt-for-the-retro-engine)
13. [Reference index of file paths](#13-reference-index-of-file-paths)

---

## 1. Mental model: three asset types

Bevy maintains three intentionally separate kinds of teaching material, each
with its own folder, its own audience, its own contract for code validity,
and its own publication pipeline.

| Asset | Location | Audience | Code validity | Publication |
|---|---|---|---|---|
| **In-repo examples** | `examples/*.rs` (Bevy repo) | "How do I do X?" — feature drills | Compile in every CI, run headlessly with frame cap, screenshot diff | Auto-generated `examples/README.md` + auto-built WASM gallery on website |
| **Quick Start** | `content/learn/quick-start/` (website repo) | Beginners building first game | Code lives in real `.rs` files under `learning-code-examples/examples/`, type-checked & clippy'd in CI | Static site (Zola), prose embeds anchored slices |
| **Book** | `content/learn/book/` (website repo) | Engineers learning concepts | Inline ```rust fences are illustrative, *not* compiled | Same static site, separate template |

The split is encoded explicitly in
[`content/learn/contribute/helping-out/writing-docs.md`](https://github.com/bevyengine/bevy-website/blob/98b5d77/content/learn/contribute/helping-out/writing-docs.md)
as a 2×2 audience matrix (Beginner/Professional × Example-first/Definition-first).

There is also a fourth, half-built category — `content/learn/advanced-examples/`
— intended to host long-form polished case studies (`sudoku/`, `text-adventure/`).
Both entries are currently `status = "hidden"` stubs, so we have a documented
*intent* for the bucket but no shipping pattern to copy.

A fifth surface is the rustdoc output published to
[`docs.rs/bevy`](https://docs.rs/bevy) — see [§10](#10-rustdoc-and-docsrs-integration).

**Adapt for this engine.** Mirror the three live buckets from day one:

- `examples/` in the workspace for one-feature drills (this is what we already
  scaffolded with `examples/html5-clear/`).
- `docs/quick-start/` (or a future `engine-website/`) for a guided "build a
  retro game" walkthrough whose code lives in a sibling Cargo-checked folder.
- `docs/book/` for conceptual prose with illustrative — not necessarily
  compiled — snippets.

Decide on the three-bucket split *before* the first guide is written; Bevy
paid a documented retrofit tax (`aliases = [...]` on every old URL) when it
reorganized `book/getting-started/` into `quick-start/getting-started/`.

---

## 2. The `examples/` folder layout

Bevy's `examples/` has **one category per subdirectory**. There is exactly
one `.rs` file at the root (`hello_world.rs`); every other example lives under
a category folder. Categories observed:

```
examples/
├── hello_world.rs            # the only root file
├── 2d/             27 files  # sprite, mesh2d, bloom_2d, texture_atlas, ...
├── 3d/             64 files  # 3d_scene, pbr, skybox, ssao, meshlet, solari, ...
├── animation/      13 files
├── app/            18 files  # empty, headless, plugin_group, custom_loop
├── asset/          ~14 +     # asset_loading, embedded_asset, custom_asset
├── async_tasks/     3 files
├── audio/           8 files
├── camera/          9 files
├── dev_tools/       3 files
├── diagnostics/     3 files
├── ecs/            35 files  # hierarchy, observers, system_param, ecs_guide
├── gizmos/          9 files
├── gltf/            9 files
├── helpers/         1 file   # SHARED LIB, not a runnable example
├── input/          12 files
├── large_scenes/    sub-dirs # heavy external models (bistro, caldera_hotel)
├── math/            5 files
├── mobile/         non-.rs   # full iOS/Android scaffolding crate
├── movement/        2 files
├── no_std/          sub-crate
├── picking/         6 files
├── reflection/      8 + sub
├── remote/          4 files  # Bevy Remote Protocol
├── scene/           2 files
├── shader/         17 files  # user-facing shader/material demos
├── shader_advanced/ 11 files # lower-level render-graph plumbing
├── showcase/        7 files  # mini-games: breakout, alien_cake_addict
├── state/           4 files
├── stress_tests/   21 files  # perf benchmarks, separate README
├── testbed/         5 files  # multi-scene visual regression harness
├── time/            3 files
├── tools/           2        # gamepad_viewer, scene_viewer
├── transforms/      5 files
├── ui/              7+nested # the only category with deep nesting (layout/, text/, widgets/)
├── usage/           3 files  # "patterns" (context_menu, cooldown)
├── wasm/            assets   # static hosting shell: index.html, favicon, assets/
└── window/         13 files
```

Folders that are **not** runnable examples:

- `helpers/widgets.rs` — a shared mini-library. Its own doc comment makes the
  distinction explicit (`examples/helpers/widgets.rs`):

  > "Unlike other examples, which demonstrate an application, this
  > demonstrates a plugin library."

- `testbed/helpers.rs` — same role inside testbed.
- `mobile/`, `no_std/library/`, `large_scenes/*/`, `wasm/` — sub-crates or
  hosting scaffolding (see [§5](#5-cross-platform-portability-mechanics)).

A few structural rules to lift:

1. **Categories are flat.** Only `ui/` and `large_scenes/` nest; everything
   else is one level deep so `examples/2d/move_sprite.rs` is a self-contained
   address.
2. **One file per example.** No `mod` declarations, no sibling helper files
   per category. The two exceptions (`scene_viewer/`, `mobile/`) are
   *applications*, not examples.
3. **Stress tests are their own category** with a separate `README.md`
   (`examples/stress_tests/README.md`) warning to use `--profile stress-test`.
4. **A testbed category exists for visual regression** — see [§6](#6-ci--qa-gates-for-examples).

**Adapt for this engine.** Start with this minimum set of categories matched
to the four hosts:

```
examples/
├── hello_world.rs              # one root-level minimal example
├── 2d/                         # the primary retro surface
├── input/                      # gamepad / keyboard / touch
├── audio/
├── assets/
├── tilemap/                    # retro-specific
├── palette/                    # retro-specific (paletted rendering)
├── platform/                   # one-per-host runner demos
│   ├── html5.rs                # already scaffolded as `html5-clear`
│   ├── native.rs
│   ├── mobile/                 # sub-crate (see §5)
│   └── libretro/               # sub-crate
├── stress_tests/
├── testbed/                    # multi-scene regression harness
└── tools/                      # diagnostic/inspector apps
```

Promote `examples/html5-clear` into `examples/platform/html5.rs` once a
second host-runner example arrives, so the four hosts read as siblings.

---

## 3. Per-example metadata (the dual Cargo block)

Every Bevy example is **declared twice in the workspace `Cargo.toml`** — once
as a standard `[[example]]` entry and once as a custom
`[package.metadata.example.<name>]` block. The pair is the entire contract;
the example name in both blocks must match exactly.

Verbatim from
[`Cargo.toml`](https://github.com/bevyengine/bevy/blob/3cc7161/Cargo.toml):

```toml
# Cargo's standard block — gives cargo enough to build the example.
[[example]]
name = "bloom_2d"
path = "examples/2d/bloom_2d.rs"
doc-scrape-examples = true

# Custom metadata block — drives the README generator and the WASM gallery.
[package.metadata.example.bloom_2d]
name = "2D Bloom"
description = "Illustrates bloom post-processing in 2d"
category = "2D Rendering"
wasm = true
```

The schema is enforced by
[`tools/build-templated-pages/src/examples.rs`](https://github.com/bevyengine/bevy/blob/3cc7161/tools/build-templated-pages/src/examples.rs)
(`parse_examples`). All four custom fields are mandatory and unwrapped:

```rust
metadatas.get(&technical_name).map(|metadata| Example {
    technical_name, path: val["path"].as_str().unwrap().to_string(),
    name: metadata["name"].as_str().unwrap().to_string(),
    description: metadata["description"].as_str().unwrap().to_string(),
    category: metadata["category"].as_str().unwrap().to_string(),
    wasm: metadata["wasm"].as_bool().unwrap(),
})
```

The parser panics with `"Missing metadata for example {technical_name}"` or
`"Example {technical_name} is missing doc-scrape-examples"` if either rule is
violated.

### Field-by-field

| Field | Block | Required | Meaning |
|---|---|---|---|
| `name` | `[[example]]` | yes | Cargo binary name (snake_case) |
| `path` | `[[example]]` | yes | Relative to repo root |
| `doc-scrape-examples` | `[[example]]` | **yes** (CI-enforced) | Allows rustdoc to harvest the example into API docs |
| `required-features` | `[[example]]` | optional | Gates compilation behind opt-in cargo features (e.g. `["bevy_solari", "https", "free_camera"]`) |
| `name` | `[package.metadata.example.<n>]` | yes | Display name (spaces, punctuation allowed) |
| `description` | `[package.metadata.example.<n>]` | yes | One-sentence README/website description |
| `category` | `[package.metadata.example.<n>]` | yes | Must match a `[[package.metadata.example_category]].name` |
| `wasm` | `[package.metadata.example.<n>]` | yes | Boolean — does it run on the web? |
| `hidden` | `[package.metadata.example.<n>]` | optional | When `true`, the entry is the *only* allowed key; omits from README |

### Categories are also Cargo metadata

Category descriptions are themselves declared in the manifest as
`[[package.metadata.example_category]]` tables with multi-paragraph
descriptions. Excerpt:

```toml
[[package.metadata.example_category]]
name = "Shaders"
description = """
These examples demonstrate how to implement different shaders in user code.

A shader in its most common usage is a small program that is run by the
GPU per-vertex in a mesh (a vertex shader) or per-affected-screen-fragment
(a fragment shader.) ...
"""
```

The generator (`parse_categories`,
[`tools/build-templated-pages/src/examples.rs:84`](https://github.com/bevyengine/bevy/blob/3cc7161/tools/build-templated-pages/src/examples.rs))
sorts examples by `(category, name)` and renders one section per category.

### The `wasm = false` rationale comment

When `wasm = false`, Bevy convention is to drop an inline `#` comment
justifying it. Inventory of rationales found in
[`Cargo.toml`](https://github.com/bevyengine/bevy/blob/3cc7161/Cargo.toml):

> "Raytracing is not supported on the web" · "TAA not supported by WebGL"
> · "Requires compute shaders, which are not supported by WebGL"
> · "Browser drag and drop is not supported"
> · "Loading asset folders is not supported in Wasm"
> · "PolygonMode::Line wireframes are not supported by WebGL"
> · "Doesn't render anything, doesn't create a canvas"

Hidden example (entire block):

```toml
[[example]]
name = "hello_world"
path = "examples/hello_world.rs"
doc-scrape-examples = true

[package.metadata.example.hello_world]
hidden = true
```

### The generated README

`examples/README.md` opens with a generator banner:

```
<!-- Use 'cargo run -p build-templated-pages -- build-example-page' to generate the final example README.md -->
<!-- markdownlint-disable-file MD024 -->
```

It is rendered from
[`docs-template/EXAMPLE_README.md.tpl`](https://github.com/bevyengine/bevy/blob/3cc7161/docs-template/EXAMPLE_README.md.tpl)
via Tera. The body for each category is:

```
### {{ category }}

{% if details.description is string %}{{ details.description }}
{% endif %}Example | Description
--- | ---
{% for example in details.examples %}[{{ example.name }}](../{{ example.path }}) | {{ example.description }}
{% endfor %}
```

so each category becomes an `### Heading` + optional description paragraph +
2-column markdown table.

**Adapt for this engine.** Adopt the same schema verbatim, plus three extra
boolean flags matched to the four hosts:

```toml
[[example]]
name = "tilemap_basic"
path = "examples/2d/tilemap_basic.rs"
doc-scrape-examples = true

[package.metadata.example.tilemap_basic]
name = "Basic Tilemap"
description = "Loads and renders a tilemap from a Tiled-style JSON file"
category = "2D Rendering"
wasm = true
native = true
mobile = true
libretro = true
```

If any host flag is `false`, require an inline comment with the reason — the
metadata block is the single source of truth for the cross-host matrix table
that our README generator will emit. Build a `build-templated-pages`-style
helper crate (`tools/docs-generator/`) early; this is cheap to write and
turns the metadata into a CI gate. See [§6](#6-ci--qa-gates-for-examples).

---

## 4. Example file conventions: skeleton, style, two tiers

Every Bevy example is a **single `.rs` file** that opens with a `//!`
one-line summary, uses `use bevy::prelude::*`, and builds an `App` in `fn
main()`. The summary is enforced by a workspace `missing_docs = "warn"`
lint applied to examples.

### Canonical minimal skeleton

Entire `examples/hello_world.rs` (11 lines):

```rust
//! A minimal example that outputs "hello world"

use bevy::prelude::*;

fn main() {
    App::new().add_systems(Update, hello_world_system).run();
}

fn hello_world_system() {
    println!("hello world");
}
```

A more typical 2D example, [`examples/2d/move_sprite.rs`](https://github.com/bevyengine/bevy/blob/3cc7161/examples/2d/move_sprite.rs):

```rust
//! Renders a 2D scene containing a single, moving sprite.

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, setup)
        .add_systems(Update, sprite_movement)
        .run();
}

#[derive(Component)]
enum Direction { Left, Right }

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn(Camera2d);
    commands.spawn((
        Sprite::from_image(asset_server.load("branding/icon.png")),
        Transform::from_xyz(0., 0., 0.),
        Direction::Right,
    ));
}
```

### Style rules observed across 6+ examples

1. **First line is `//!` summary, present tense, ≤80 chars.** Verb-led:
   "Renders…", "Demonstrates…", "Illustrates…", "Loads…". This line should
   match the `description` field in `Cargo.toml` metadata almost word for
   word.
2. **`use bevy::prelude::*;`** is the canonical import. Internal `use bevy_*`
   is **CI-banned** — see [§6](#6-ci--qa-gates-for-examples).
3. **App skeleton is chained, one method per line:**
   `App::new().add_plugins(DefaultPlugins).add_systems(Startup, setup).add_systems(Update, …).run();`
   Always `Startup` before `Update`.
4. **System naming: `verb_noun` or `verb_noun_system`.** `setup` is the
   universal name for the Startup spawner.
5. **Components, constants, and enums declared inline near the top of the
   file**, *after* `main()`. Not module-extracted.
6. **Constants** (asset paths, magic numbers) go at the file top before
   `main()`. Example:
   ```rust
   /// This example uses a shader source file from the assets subdirectory
   const SHADER_ASSET_PATH: &str = "shaders/custom_material.wgsl";
   ```
7. **Inline `// ...` comments explain *why*, not *what*.** Heavy examples
   often number the steps inside `setup`:
   `// 1. Using a tonemapper that desaturates highlights…`,
   `// 2. Enable bloom for the camera`.
8. **No license headers in example files.** License coverage is repo-wide
   via `LICENSE-APACHE` + `LICENSE-MIT` at root.
9. **No `#[test]` inside example files.** No `screenshot_*` calls. CI
   testing is bolted on externally via the `bevy_ci_testing` feature plus
   `tools/example-showcase` (see [§6](#6-ci--qa-gates-for-examples)).

### Two tiers: minimal vs. annotated guide

Bevy explicitly recognises two example tiers, distinguished by **filename**
and **module doc length**.

**Minimal** examples are 11–60 lines, one `//!` line, one feature
demonstrated. `hello_world.rs`, `move_sprite.rs`, `shader_material.rs` are
the canonical shape. Read by users *as snippets*.

**Annotated guides** use the suffix `_guide.rs` and open with a multi-
paragraph `//!` block that reads as a mini-lesson. Inside the file, sections
are split by ALL-CAPS banner comments. Example from
[`examples/ecs/ecs_guide.rs`](https://github.com/bevyengine/bevy/blob/3cc7161/examples/ecs/ecs_guide.rs):

```rust
//! This is a guided introduction to Bevy's "Entity Component System" (ECS)
//! All Bevy app logic is built using the ECS pattern, so definitely pay attention!
//!
//! Why ECS?
//! * Data oriented: Functionality is driven by data
//! * Clean Architecture: Loose coupling of functionality / prevents deeply nested inheritance
//! * High Performance: Massively parallel and cache friendly
//!
//! ECS Definitions:
//!
//! Component: just a normal Rust data type. generally scoped to a single piece of functionality
//!     Examples: position, velocity, health, color, name
//!
//! Entity: a collection of components with a unique id
//!     Examples: Entity1 { Name("Alice"), Position(0, 0) }, ...
//! ...
//! Now that you know a little bit about ECS, lets look at some Bevy code!

// COMPONENTS: Pieces of functionality we add to entities. ...
// RESOURCES: "Global" state accessible by systems. ...
// SYSTEMS: Logic that runs on entities, components, and resources. ...
```

Guides are read top-to-bottom and answer "how does this subsystem work".
The README treats them like any other entry; the convention is purely in the
filename + style.

### A third, *narrative* tier lives in `examples/showcase/`

`showcase/` holds mini-games (`breakout.rs`, `alien_cake_addict.rs`,
`game_menu.rs`). These are longer (200–600+ lines) and act as polished
references for "what a real Bevy program looks like." They use the same
skeleton but ship multiple systems, states, and assets.

### Stress tests carry a different shape

`stress_tests/many_cubes.rs` opens with a multi-line `//!` warning to run
with `--release`, then uses `argh::FromArgs` to expose CLI flags so the
benchmark is parameterizable. The metadata category is `"Stress Tests"`.

**Adapt for this engine.** Adopt all nine style rules verbatim. Codify in a
short `examples/STYLE.md`:

- `//!` line on every file, matching `description` metadata.
- `use engine::prelude::*` (ban `use engine_core::*` / `use engine_wasm::*`
  with the same grep-CI as Bevy).
- `App::new().add_plugins(...).add_systems(Startup, setup).add_systems(Update, ...).run();`
  as the canonical skeleton, where `setup` is always the Startup name.
- Filename `_guide.rs` triggers the annotated-tier convention.
- Workspace `[lints]` should set `missing_docs = "warn"`,
  `doc_markdown = "warn"`, `undocumented_unsafe_blocks = "warn"`, and
  *not* re-list `print_stdout` / `print_stderr` for examples (Bevy permits
  `println!` in examples for didactic purposes).

---

## 5. Cross-platform portability mechanics

Bevy targets desktop, web, Android, iOS, and `no_std`. The lessons here
generalize directly to our four-host matrix (native, mobile, wasm, libretro).

### 5.1 The mobile sub-crate pattern

`examples/mobile/` is a **separate crate** with its own `Cargo.toml`, named
`bevy_mobile_example`. Its `path = "../../"` dependency back to the workspace
lets it share Bevy without re-publishing. Manifest verbatim:

```toml
[package]
name = "bevy_mobile_example"
# Version is required by `cargo-apk`, though this value will never change.
version = "0.0.0"
edition = "2024"

[lib]
name = "bevy_mobile_example"
crate-type = ["lib", "cdylib"]

[dependencies]
bevy = { path = "../../", features = ["android-game-activity"] }
```

Two crate types matter:

- **`cdylib`** — produces the Android JNI `.so` that Gradle ingests.
- **`lib`** — linked into iOS via a tiny `src/main.rs` that does
  `use bevy_mobile_example::main;`.

The shared body lives in `src/lib.rs`, gated by a procedural macro:

```rust
//! A 3d Scene with a button and playing sound.
use bevy::{
    color::palettes::basic::*,
    input::{gestures::RotationGesture, touch::TouchPhase},
    log::{Level, LogPlugin},
    prelude::*,
    window::{AppLifecycle, ScreenEdge, WindowMode},
    winit::WinitSettings,
};

// the `bevy_main` proc_macro generates the required boilerplate for Android
#[bevy_main]
pub fn main() { ... }
```

`#[bevy_main]` emits both the JNI `android_main` shim and the iOS `main`
entry. Inline platform divergence inside the file is rare — only two `cfg`
gates appear, both working around device-specific GPU bugs:

```rust
#[cfg(not(target_os = "android"))]
shadow_maps_enabled: true,         // shadows segfault some Android devices (#8214)
...
#[cfg(target_os = "android")]
Msaa::Off,                          // MSAA panics some Android devices (#8229)
```

The directory ships three harnesses:

- `bevy_mobile_example.xcodeproj/` + `Makefile` + `build_rust_deps.sh` — iOS
  build (the shell script per-arch `cargo build --target` plus `lipo -create`
  to fat-merge).
- `android_basic/` — alternative `Cargo.toml` for the deprecated `cargo-apk`
  path, with `android-native-activity` feature and a rich
  `[package.metadata.android]` block.
- `android_example/`, `android_example_native/` — full Gradle projects that
  ingest the Rust-built `.so` via `cargo-ndk`.

There is **no per-example `mobile = true/false` metadata**. The mobile
example is a *single hand-curated crate*; new mobile-specific behavior is
added there, not as new mobile examples. Contrast with `wasm`, which is a
gating boolean on every example.

### 5.2 The no_std pattern

`examples/no_std/` contains only a `README.md` and a `library/` sub-crate
demonstrating how to write a `no_std`-compatible Bevy library. Manifest
excerpt:

```toml
[package]
name = "no_std_library"

[dependencies.bevy]
path = "../../../"
default-features = false
features = []

[features]
default = ["std"]
std = ["bevy/std"]
libm = ["bevy/libm"]              # software float fallback
critical-section = ["bevy/critical-section"]
web = ["bevy/web"]

[lints.clippy]
std_instead_of_core = "warn"
std_instead_of_alloc = "warn"
alloc_instead_of_core = "warn"
```

The lib opens:

```rust
//! Example `no_std` compatible Bevy library.
#![no_std]
#[cfg(feature = "std")]
extern crate std;
extern crate alloc;

use core::time::Duration;
use bevy::prelude::*;
use bevy::platform::{
    collections::{HashMap, HashSet},
    sync::{atomic::{AtomicBool, AtomicUsize}, Arc, Mutex, RwLock, ...},
    time::Instant,
};
```

Key pattern: **a `bevy::platform::*` module** that re-exports `HashMap`,
`Arc`, `Instant`, atomic types, etc., from `std` on hosted targets and from
`portable-atomic` / `hashbrown` / `spin` on bare-metal. Examples *never*
reach for `std::sync` or `std::time` directly. This is the lesson that maps
most cleanly to our libretro host, which (depending on platform) may not
have full `std`.

### 5.3 The wasm static shell

`examples/wasm/` is **not a Rust crate** — it's `index.html`, `favicon.ico`,
and an `assets/` symlink, totalling ~30 lines:

```html
<script type="module">
  import init from './target/wasm_example.js'
  init()
</script>
```

The entire web "harness" is: (a) build with
`cargo build --target wasm32-unknown-unknown`, (b) run `wasm-bindgen
--target web` to produce `wasm_example.js` + `wasm_example_bg.wasm`, (c)
serve `examples/wasm/`. Real glue is hoisted into the workspace tool
`tools/build-wasm-example/` (see [§7](#7-the-runnable-wasm-examples-pipeline)).

### 5.4 Conditional compilation is rare and conventional

Across the entire `examples/` tree, `target_arch = "wasm32"` appears in
**18 files**, `target_os = "android"` in **1** (the mobile example),
`target_os = "ios"` in **0**. The dominant `cfg` pattern is fallback
argument parsing:

```rust
fn main() {
    // `from_env` panics on the web
    #[cfg(not(target_arch = "wasm32"))]
    let args: Args = argh::from_env();
    #[cfg(target_arch = "wasm32")]
    let args = Args::from_args(&[], &[]).unwrap();
```

Repeated nearly verbatim in `testbed/2d.rs`, `testbed/3d.rs`,
`bevymark.rs`, `many_cubes.rs`, `many_buttons.rs`. The second common
pattern is disabling WebGL-incompatible features:

```rust
// MSAA and HDR not supported simultaneously under WebGL ...
#[cfg(target_arch = "wasm32")]
Msaa::Off,
```

A subtler async-vs-blocking lock swap:

```rust
#[cfg(target_family = "wasm")]
bevy::tasks::block_on(async {
    app.world_mut().resource_mut::<GltfExtensionHandlers>()
        .0.write().await.push(...)
});
#[cfg(not(target_family = "wasm"))]
app.world_mut().resource_mut::<GltfExtensionHandlers>()
    .0.write_blocking()...
```

Note Bevy uses `target_arch = "wasm32"` for most things but
`target_family = "wasm"` when the distinction matters for wasi-style
targets.

**Rule of thumb from this evidence: `cfg` inside an example is a code
smell.** Anything bigger than these three patterns belongs in (a) Cargo
features, (b) `[target.'cfg(...)'.dev-dependencies]` in the workspace
manifest, or (c) a separate sub-crate harness like `mobile/`.

### 5.5 `[target.'cfg(...)'.dev-dependencies]` in the manifest

Bevy keeps `getrandom`/`wasm-bindgen` off native and `ureq` off web with
target-cfg dependency tables in the workspace `Cargo.toml`, e.g.:

```toml
[target.'cfg(target_arch = "wasm32")'.dev-dependencies]
wasm-bindgen = "..."

[target.'cfg(not(target_family = "wasm"))'.dev-dependencies]
ureq = "..."
```

This keeps source files clean of `cfg` gates.

### 5.6 `required-features` for fine-grained gating

About 20 examples use `required-features` to gate compilation behind opt-in
cargo features. Inventory observed: `system_font_discovery`, `bluenoise_texture`,
`free_camera`, `area_light_luts`, `bevy_solari`, `meshlet`, `https`,
`ui_picking`, `sprite_picking`, `mesh_picking`, `png`, `bevy_dev_tools`,
`bevy_log`, `track_location`, `debug`, `file_watcher`, `asset_processor`.

```toml
[[example]]
name = "solari"
path = "examples/3d/solari.rs"
required-features = ["bevy_solari", "https", "free_camera"]
```

`required-features` and `wasm = false` are *stacked*: features signal "needs
an opt-in cargo feature to compile at all"; the metadata `wasm` flag signals
"even with features enabled, the runtime won't work on web".

**Adapt for this engine.** Apply the patterns directly:

- **One `engine::platform::*` re-export module** in `engine-core` that
  abstracts `HashMap`, time, channels, RNG. Examples never touch `std::*`
  for these types.
- **One mobile sub-crate** at `examples/platform/mobile/` with
  `crate-type = ["lib", "cdylib"]` and a `#[engine_main]` proc-macro that
  emits the Android JNI shim, the iOS `main`, and the libretro
  `retro_run` callbacks from a single shared `pub fn main()`.
- **One libretro sub-crate** at `examples/platform/libretro/` shaped the
  same way (cdylib only — the libretro frontend dlopens us).
- **Wasm host is a static-shell example**, not a crate. Mirror the 30-line
  `index.html` and let a workspace tool do the real work.
- **Treat `cfg` inside an example as a smell**; use either `Cargo.toml`
  target-cfg dev-deps or per-host metadata flags. Add per-host booleans
  (`native`, `mobile`, `wasm`, `libretro`) to the metadata block (see
  [§3](#3-per-example-metadata-the-dual-cargo-block)).

---

## 6. CI & QA gates for examples

Bevy enforces example conventions via CI jobs, not prose. Five gates worth
copying:

### 6.1 Metadata + README freshness

[`.github/workflows/ci.yml`](https://github.com/bevyengine/bevy/blob/3cc7161/.github/workflows/ci.yml)
job `check-missing-examples-in-docs`:

```yaml
- name: check for missing metadata
  id: missing-metadata
  run: cargo run -p build-templated-pages -- check-missing examples
- name: check for missing update
  run: cargo run -p build-templated-pages -- update examples
- name: Check for modified files
  id: missing-update
  run: |
    echo "if this step fails, run the following command and commit the changed file on your PR."
    echo " > cargo run -p build-templated-pages -- update examples"
    git diff --quiet HEAD --
```

So a new example must (a) declare the dual metadata block, (b) regenerate
`examples/README.md`, and (c) commit the regenerated file. The CI message
prints the exact command needed to fix the failure — copy this UX.

### 6.2 Whole-workspace example compile gate

`tools/ci/src/commands/example_check.rs`:

```rust
vec![PreparedCommand::new::<Self>(
    cmd!(sh, "cargo check --workspace --examples {jobs...}"),
    "Please fix compiler errors for examples in output above.",
)]
```

### 6.3 Banned internal imports

[`ci.yml:557-580`](https://github.com/bevyengine/bevy/blob/3cc7161/.github/workflows/ci.yml)
greps the example tree for `use bevy_*` and fails with a directive:

```yaml
for file in $(find examples tests -name '*.rs' -not -path 'examples/mobile/*'); do
    if grep -q "use bevy_" "$file"; then
        errors+="ERROR: Detected internal Bevy import in $file\n"
    fi
done
...
echo " Avoid importing internal Bevy crates, they should not be used directly"
echo " Fix the issue by replacing 'bevy_*' with 'bevy'"
echo " Example: 'use bevy::sprite::Mesh2d;' instead of 'bevy_internal::sprite::Mesh2d;'"
```

This protects the umbrella facade. Adapt to ban `engine_core::*` /
`engine_wasm::*` / etc. in our `examples/`.

### 6.4 Headless run with frame-cap + screenshot

The load-bearing trick that makes any example testable cross-platform is
the **`bevy_ci_testing` feature**: an opt-in cargo feature that reads a
config file describing events ("at frame N, take a screenshot / exit").
Config files live at `.github/example-run/*.ron`, e.g.:

```ron
( events: [ (100, AppExit), ] )
```

(`no_renderer.ron`). The driver workflow
([`.github/workflows/example-run.yml`](https://github.com/bevyengine/bevy/blob/3cc7161/.github/workflows/example-run.yml))
loops over them:

```yaml
CI_TESTING_CONFIG=$example cargo run --example $example_name \
  --features "bevy_ci_testing,trace,trace_chrome,bevy_ui_debug,area_light_luts"
```

…and collects `screenshot-*.png` artifacts. On `main` the screenshots get
pushed to [Pixel Eagle](https://pixel-eagle.com) for visual regression diffs
via
[`send-screenshots-to-pixeleagle.yml`](https://github.com/bevyengine/bevy/blob/3cc7161/.github/workflows/send-screenshots-to-pixeleagle.yml).

The vocabulary of events surfaced by `bevy_ci_testing`: `AppExit`,
`Screenshot`, `ScreenshotAndExit`, with a `fixed_frame_time` setting so
captures are deterministic regardless of CPU speed.

### 6.5 Wasm gate

[`.github/workflows/validation-jobs.yml:152-158`](https://github.com/bevyengine/bevy/blob/3cc7161/.github/workflows/validation-jobs.yml):

```yaml
- name: Run examples
  shell: bash
  run: |
    python3 -m http.server --directory examples/wasm &
    xvfb-run cargo run -p build-wasm-example -- --browsers chromium --browsers firefox --frames 25 --test 2d_shapes lighting text_debug breakout
```

`build-wasm-example`'s `--frames 25 --test` flags both enable the
`bevy_ci_testing` feature *and* generate a temporary
`ci_testing_config.ron` with `(events: [(25, AppExit)])`, then launch
Chromium + Firefox via Playwright and snapshot a frame each.

The mobile gates (`validation-jobs.yml` jobs `build-and-install-on-iOS` and
`build-android`) are link-only — CI never runs on a real device, it just
verifies the binary links and installs into the iOS simulator.

### 6.6 The example-showcase orchestrator

[`tools/example-showcase/src/main.rs`](https://github.com/bevyengine/bevy/blob/3cc7161/tools/example-showcase/src/main.rs)
is the 892-line driver behind all of the above. CLI surface:

```
Args { profile (default "release"), page, per_page }
Action::Run {
    wgpu_backend, stop_frame (default 250), auto_stop_frame,
    screenshot_frame, fixed_frame_time (default 0.05),
    in_ci, ignore_stress_tests, report_details, show_logs,
    example_list, only_default_features
}
Action::BuildWebsiteList { content_folder, api: Webgl2|Webgpu }
Action::BuildWasmExamples { content_folder, website_hacks, optimize_size, api }
```

It writes an ephemeral `example_showcase_config.ron` consumed by
`bevy_ci_testing`, hashes example names with `DefaultHasher` so failure
clustering isn't categorical (line 294-298), and in `--in-ci` mode
`git apply`s a battery of patches checked into `tools/example-showcase/`
(`remove-desktop-app-mode.patch`, `fixed-window-position.patch`,
`reduce-light-cluster-config.patch`, `extra-window-resized-events.patch`,
`disable-audio.patch`). These patches are CI-only mutators because runners
(xvfb, no audio) can't behave like a desktop.

The patch-files-in-the-repo trick is unusual but pragmatic: it keeps the
example source unaffected by CI concerns while still letting CI run real
examples headlessly.

### 6.7 The example-showcase tools applied to website

The same binary has a `BuildWebsiteList` action (emits Zola content files
listing every wasm-eligible example) and a `BuildWasmExamples` action
(drives `wasm-bindgen` + `wasm-opt` per example with optional
`--website-hacks`). See [§7](#7-the-runnable-wasm-examples-pipeline) for
the full pipeline.

**Adapt for this engine.** Build these five gates incrementally:

1. **`tools/docs-generator` crate** with `check-missing` and `update`
   subcommands. Run both in CI; commit-diff gate the rendered README.
2. **`cargo check --workspace --examples`** in CI from day one.
3. **Grep gate** banning `use engine_core::*` / `use engine_wasm::*` /
   `use engine_native::*` / `use engine_mobile::*` / `use engine_libretro::*`
   inside `examples/` and `tests/`.
4. **`engine-ci-testing` feature** wrapping an `engine::testing` plugin
   that consumes a `RON` event script (`Exit at frame N`, `Screenshot at
   frame N`, `ScreenshotAndExit at frame N`) with a `fixed_frame_time`
   resource override.
5. **`tools/example-showcase` analogue** that drives `--in-ci` runs across
   all four hosts (the libretro variant runs the example inside a no-UI
   libretro frontend like `retroarch -L`).

Defer Pixel-Eagle-style perceptual diffs until after MVP; raw artifact
upload is sufficient for the first year.

---

## 7. The runnable WASM examples pipeline

This is the **most distinctive** thing Bevy's website does — and the
hardest to replicate. It's worth a full walk-through.

### 7.1 Architecture at a glance

```
+--------------------------------+
| Bevy repo (bevyengine/bevy)    |
|   examples/*.rs                |
|   Cargo.toml [package.metadata.example.*]  <-- single source of truth
|   tools/example-showcase/      <-- orchestrator
|   tools/build-wasm-example/    <-- per-example wasm-bindgen driver
+--------------------------------+
            |  (1) tag "latest"
            v
+----------------------------------------------+
| Website repo build (workflow_dispatch only)  |
|   generate-wasm-examples/                    |
|       generate_wasm_examples.sh              |
|         -> example-showcase build-website-list   (emits Zola content)
|         -> example-showcase build-wasm-examples  (per example, matrix)
|   Outputs:                                   |
|     content/examples/**/*.md                 |  (Zola section pages)
|     content/examples-webgpu/**/*.md          |
|     static/assets/examples/                  |  (asset bundle copy)
+----------------------------------------------+
            |  (2) Cloudflare Pages publish
            v
+----------------------------------------------+
| Two Cloudflare Pages projects                |
|   bevy-webgl2-examples.pages.dev   <-- WASM blobs       |
|   bevy-webgpu-examples.pages.dev   <-- WASM blobs       |
|                                                          |
| Main site (Zola → bevy.org via gh-pages)                |
|   /examples/<category>/<example>/   <-- template loads   |
|       wasm_base_url/<cat>/<example>/wasm_example.js     |
+----------------------------------------------+
```

The key separation: **the website's content (HTML, Markdown) is rebuilt on
every commit; the WASM blobs are rebuilt only when Bevy ships a new tag.**
The two artifacts live on different origins so the heavy WASM rebuild
doesn't gate ordinary doc updates.

### 7.2 The 46-line entry script

[`generate-wasm-examples/generate_wasm_examples.sh`](https://github.com/bevyengine/bevy-website/blob/98b5d77/generate-wasm-examples/generate_wasm_examples.sh)
is surprisingly thin — it only emits **metadata content**, not the WASM
itself:

```bash
cd $(dirname $0)

# Shallow-clone or update bevy
if [ -d bevy ]; then
  (cd bevy && git pull --depth=1)
else
  git clone --depth=1 --branch=latest https://github.com/bevyengine/bevy bevy
fi

# Generate the WebGL2 example list
cd bevy
cargo run -p example-showcase -- build-website-list --content-folder content --api webgl2
mv content ../../content/examples

# Generate the WebGPU example list
cargo run -p example-showcase -- build-website-list --content-folder content --api webgpu
mv content ../../content/examples-webgpu

# Copy assets and strip stray markdown
find assets -type f -name '*.md' -exec rm {} +
cp -r assets/ ../../static/assets/examples/
```

The actual WASM compile is driven by `cargo run -p example-showcase --
build-wasm-examples ...` in a separate workflow (§7.6).

### 7.3 Cargo.toml → Zola content frontmatter

`example-showcase`'s `BuildWebsiteList` action (in
[`tools/example-showcase/src/main.rs`](https://github.com/bevyengine/bevy/blob/3cc7161/tools/example-showcase/src/main.rs)
around line 577–646) parses the manifest with `toml_edit::DocumentMut`,
filters by `wasm == true` and `hidden != true`, and emits two files per
example:

1. **`content/examples/<beautified-category>/_index.md`** — the category
   section page (renders the gallery card grid via template
   `examples.html`).
2. **`content/examples/<beautified-category>/<example-slug>/index.md`** —
   the single-example page (template `example.html`).

The single-page front-matter carries extras like:

```toml
[extra]
technical_name = "bloom_2d"
code_path = "code/bloom_2d.rs"
shader_code_paths = ["code/shaders/custom_material.wgsl"]
github_code_path = "examples/2d/bloom_2d.rs"
required_features = []
link = "/examples/2d-rendering/2d-bloom"
```

The actual `.rs` source is dumped next to `index.md` so the template can
`load_data(path=page.extra.code_path)` to render an inline "Code" tab.

### 7.4 The single-page template

The interesting work lives in
[`templates/layouts/example.html`](https://github.com/bevyengine/bevy-website/blob/98b5d77/templates/layouts/example.html).
Three salient pieces:

**Canvas + progress overlay** (lines 15–27):

```html
<div class="example__canvas bevy-instance">
  ...
  <div class="bevy-instance__progress-status" data-progress-status>
    <div class="bevy-instance__progress-file" data-progress-file></div>
    <div class="bevy-instance__progress-track">
      <div class="bevy-instance__progress-bar" data-progress-bar></div>
    </div>
  </div>
  <canvas class="bevy-instance__canvas" id="bevy" width="1280" height="720"></canvas>
</div>
```

The canvas `id="bevy"` is a *contract* with the engine: Bevy's
`Window::canvas` is patched at build time (see §7.7) to
`Some("#bevy".to_owned())` so the engine finds the canvas by CSS selector.

**Boot script** (lines 74–149):

```html
<script type="module">
  import { progressiveFetch } from '/tools.js';
  import '/restart-audio-context.js'
  import init from '{% block wasm_base_url %}{% endblock wasm_base_url %}/{{ category.title }}/{{ page.extra.technical_name }}/wasm_example.js'
  ...
  init().catch((error) => {
    if (!error.message.startsWith("Using exceptions for control flow, don't mind me. ...")) {
      throw error;
    }
  });
</script>
```

The `init()` function comes from `wasm-bindgen --target web`'s output. The
binary lives at the same prefix as `wasm_example.js`
(`.../wasm_example_bg.wasm`), hosted on **Cloudflare Pages** at a
different origin (`bevy-webgl2-examples.pages.dev`).

**Inline source view** — a tabbed UI loads each `.rs` / `.wgsl` file with
`load_data` and wraps in a markdown fence:

```jinja
{% set code_md = "```rust" ~ newline ~ code ~ "```" %}
{{ code_md | markdown(inline=true) | safe }}
```

A `MutationObserver` watches `width`/`height` attribute changes on `#bevy`
and locks `style.aspectRatio` once — this defeats a feedback loop from
Bevy's `fit_canvas_to_parent = true`.

### 7.5 WebGPU vs WebGL: two separate builds

There is no runtime API selector. Bevy produces **two completely separate
WASM builds**. From
[`tools/build-wasm-example/src/main.rs`](https://github.com/bevyengine/bevy/blob/3cc7161/tools/build-wasm-example/src/main.rs)
lines 62–67:

```rust
match cli.api {
    WebApi::Webgl2 => (),
    WebApi::Webgpu => {
        features.push("webgpu");
    }
}
```

The website hosts both at parallel URLs (`/examples/...` vs
`/examples-webgpu/...`) with a WebGPU warning callout on the latter. Each
page uses the *same* canvas boot script; only the `{% block wasm_base_url %}`
override differs.

### 7.6 The heavy CI workflow

[`.github/workflows/build-wasm-examples.yml`](https://github.com/bevyengine/bevy-website/blob/98b5d77/.github/workflows/build-wasm-examples.yml)
is **manually triggered** (`workflow_dispatch`) with inputs `ref` (Bevy
tag, default `latest`) and `publish` (bool — deploys to Cloudflare). Not
on push.

- Job `prepare-pages` counts examples and emits a JSON page array (50
  examples per page):
  ```bash
  example_count=`cat Cargo.toml | grep 'wasm = true' | wc -l`
  ```
- Job `wasm-examples` runs on `macos-latest`, matrix
  `page × api = N × {webgl2, webgpu}`. Installs `wasm-bindgen-cli` plus
  binaryen v126 for `wasm-opt`.
- Per-example build (from `build-wasm-example/src/main.rs:89-107`):
  ```bash
  cargo build --profile wasm-release --target wasm32-unknown-unknown --example $name
  # RUSTFLAGS='--cfg getrandom_backend="wasm_js"'
  wasm-bindgen --out-dir examples/wasm/target --out-name wasm_example \
     --target web target/wasm32-unknown-unknown/wasm-release/examples/$name.wasm
  wasm-opt -Oz --output examples/wasm/target/wasm_example_bg.wasm.optimized \
              examples/wasm/target/wasm_example_bg.wasm
  ```
- Cargo profile (`Cargo.toml:5178-5182`):
  ```toml
  [profile.wasm-release]
  inherits = "release"
  opt-level = "z"
  lto = "fat"
  codegen-units = 1
  ```
- A final `cloudflare-upload` job (gated on `inputs.publish`) downloads
  all artifacts, rsyncs them per-API, and publishes via
  `cloudflare/pages-action@v1` to `bevy-${api}-examples`.

The lighter `deploy.yml` runs on every push to `main` and a nightly cron:
just `generate_wasm_examples.sh` (metadata only — fast, no Rust build)
followed by `shalzz/zola-deploy-action@v0.19.2`.

### 7.7 The "website-hacks" patches

`example-showcase` `git apply`s in-tree patches before the website build:

- **`window-settings-wasm.patch`** — flips `fit_canvas_to_parent` to
  `true` and pins `canvas: Some("#bevy".to_owned())`.
- **`asset-source-website.patch`** — rewrites `AssetPlugin.file_path`
  from `"assets"` to `"/assets/examples"` so assets load from the Zola
  origin (bevy.org), not the Cloudflare WASM origin:
  ```rust
  -            file_path: Self::DEFAULT_UNPROCESSED_FILE_PATH.to_string(),
  +            file_path: "/assets/examples".to_string(),
  ```
- **`disable-audio.patch`** — CI-only mute for headless runners.

### 7.8 Three production-grade browser hacks worth memorising

These are the small details that make examples actually *work* once they
ship:

1. **Cloudflare Content-Type fix.** `build-wasm-examples` writes a
   `_headers` file alongside each WASM:
   ```
   /*/wasm_example_bg.wasm
     Content-Type: application/wasm
   ```
2. **Loading-bar shim via `sed`-patched wasm-bindgen JS.** After
   `wasm-bindgen` generates `wasm_example.js`, the showcase tool patches
   every `fetch()` call to go through a global:
   ```bash
   sed -i.bak -e 's/getObject(arg0).fetch(/window.bevyLoadingBarFetch(/' \
              -e 's/input = fetch(/input = window.bevyLoadingBarFetch(/' \
              examples/wasm/target/wasm_example.js
   ```
   The template defines `window.bevyLoadingBarFetch` as a wrapper around a
   `progressiveFetch` helper that updates the on-screen progress bar.
3. **Audio autoplay policy.** `static/restart-audio-context.js` wraps
   `AudioContext` with a `Proxy` and resumes every constructed context on
   the first user gesture (click / keydown / touchend).

**Adapt for this engine.** A pragmatic minimum:

- **Single source of truth = per-example metadata** in workspace
  `Cargo.toml`. Build *all* downstream artifacts from it.
- **Static shell** at `examples/wasm/index.html` matching Bevy's
  ~30-line template.
- **One workspace tool** `tools/build-wasm-example/` that does
  `cargo build --target wasm32-unknown-unknown` + `wasm-bindgen --target
  web` + optional `wasm-opt -Oz`, gated by `--api webgl2` / `--api webgl`
  / future `--api webgpu`. Mirror the `_headers` write and the audio
  unlock shim.
- **Two CI workflows** — a fast static rebuild on push, and a manual
  WASM rebuild on release tag. Don't gate the static site on the WASM
  build.
- **Defer Cloudflare-style split-origin** until you have ≥100 examples;
  hosting WASM on the same origin as the docs is fine until then.
- **Adopt the `canvas id="bevy"` contract pattern**: pick a single
  selector our engine looks for, document it in the host-runner guide,
  and put it in the static shell template.
- **Skip WebGPU initially** — Bevy's WebGL2/WebGPU split exists because
  features differ; until our engine spans both, one build is enough.

---

## 8. Documentation site structure (`learn/`)

The website's `content/learn/` tree:

```
content/learn/
├── _index.md             # landing template; tiles come from links.toml
├── links.toml            # data file driving the Learn landing
├── quick-start/          # tutorial — example-first, beginner
│   ├── introduction.md
│   ├── getting-started/  # the one shipped guide path
│   ├── breakout/         # status="hidden" stub
│   ├── 3d-puzzle-game/   # status="hidden" stub
│   ├── falling-sand/     # status="hidden" stub
│   ├── plugin-development.md
│   ├── troubleshooting.md
│   └── next-steps.md
├── book/                 # reference — definition-first, public_draft
│   ├── intro/
│   ├── the-game-loop/
│   ├── storing-data/
│   ├── control-flow/
│   ├── modular-architecture/
│   ├── assets/
│   ├── the-renderer/     # only an _index.md (stub)
│   ├── development-practices/
│   ├── releasing-projects/
│   ├── is-bevy-right-for-your-project/
│   └── further-reading/
├── migration-guides/     # one file per release pair
│   ├── _index.md
│   ├── introduction.md
│   ├── 0.4-to-0.5.md
│   ├── ...
│   └── 0.17-to-0.18.md
├── advanced-examples/    # case studies (status="hidden" stubs)
│   ├── sudoku/
│   └── text-adventure/
└── contribute/
    ├── introduction.md
    ├── helping-out/
    │   ├── writing-docs.md
    │   ├── creating-examples.md
    │   └── explaining-examples.md
    ├── policies/
    ├── project-information/
    └── reference/
```

### 8.1 The landing is data-driven

`learn/_index.md` is minimal:

```toml
+++
title = "Learn Bevy"
template = "learn.html"
[extra]
header_message = "Learn"
+++
```

The actual tile content (Quick Start, Migration Guides, Bevy Rust API
Docs, Contributing Guide, Official Examples) is in `learn/links.toml`,
read by the `learn.html` template.

### 8.2 Section frontmatter conventions

```toml
# quick-start/_index.md
+++
title = "Quick Start"
template = "docs.html"
page_template = "docs.html"
redirect_to = "/learn/quick-start/introduction"
aliases = ["/learn/book/quick-start"]
+++
```

```toml
# quick-start/getting-started/setup.md
+++
title = "Setup"
insert_anchor_links = "right"
aliases = ["learn/book/getting-started/setup"]
[extra]
weight = 1
+++
```

Worth noting:

- `weight` controls sidebar order.
- `aliases` keeps old URLs alive across reorgs — Bevy paid the cost of
  reshuffling `book/getting-started/` → `quick-start/getting-started/` and
  every old URL still resolves.
- `redirect_to` on parent `_index.md`s forwards `/learn/quick-start/` →
  `/learn/quick-start/introduction`.
- `[extra] status = 'hidden'` and `[extra] public_draft = <issue-number>`
  mark in-progress sections — published as visible drafts with a banner.

### 8.3 Quick Start: code lives in real `.rs` files

Quick Start prose is interleaved with **shortcode calls** that pull
anchored slices out of compiled Rust source. The opening of
[`quick-start/getting-started/apps.md`](https://github.com/bevyengine/bevy-website/blob/98b5d77/content/learn/quick-start/getting-started/apps.md):

```
+++
title = "Apps"
insert_anchor_links = "right"
aliases = ["learn/book/getting-started/apps"]
[extra]
weight = 2
+++

Every Bevy program can be referred to as an [`App`]. The simplest Bevy app looks like this:

{{ file_code_block(file="quick-start/getting_started_v1.rs", anchor="basic_app") }}

The `use bevy::prelude::*` statement brings in the essential things from Bevy. For brevity, this guide may omit it in later steps.
```

The shortcode reads `learning-code-examples/examples/quick-start/getting_started_v1.rs`
— a working Cargo program — and extracts only the slice between
`// ANCHOR: basic_app` and `// ANCHOR_END: basic_app`. Lines ending in
`// HIDE` are stripped: they exist for `cargo check` but disappear from
the doc.

The **same example evolves across the tutorial via versioned filenames** —
`getting_started_v1.rs` … `getting_started_v10.rs` — each with multiple
anchors so consecutive pages show the same program at increasing
complexity.

### 8.4 Book: prose-first, snippets are illustrative

The Book uses inline fenced ```rust blocks that are *not* required to
compile. From the contributing guide:

> "The code in [the Book] should be correct and up-to-date, but does not
> need to be able to be compiled and run."

A typical Book chapter (`intro/apps-worlds.md`) is mostly prose with
short snippets like:

```rust
App::new().add_systems(Update, my_system).run();
```

…and reference-style links out to docs.rs for every API mention. The
Book is currently in `public_draft` state (issue #874) — visible but
flagged.

### 8.5 Migration guides

One file per release transition (`0.4-to-0.5.md` … `0.17-to-0.18.md`).
Header convention:

```toml
+++
title = "0.16 to 0.17"
insert_anchor_links = "right"
[extra]
weight = 12
long_title = "Migration Guide: 0.16 to 0.17"
+++
```

Body: H3 heading per breaking change, then a `heading_metadata` shortcode
linking the PRs, then before/after fenced blocks:

```
### `Handle::Weak` has been replaced by `Handle::Uuid`.

{{ heading_metadata(prs=[19896]) }}

`Handle::Weak` had some weird behavior. ...

```rust
// Before
const IMAGE: Handle<Image> = weak_handle!("...");

// After
const IMAGE: Handle<Image> = uuid_handle!("...");
```
```

### 8.6 Advanced examples (the unfinished bucket)

`advanced-examples/sudoku/` and `advanced-examples/text-adventure/` are
empty scaffolds:

```toml
+++
title = "Advanced Examples"
template = "docs.html"
page_template = "docs.html"
[extra]
public_draft = 877
status = "hidden"
+++
```

Per the contributing guide, advanced examples are the *intended* third
bucket — long-form polished case-study tutorials. The pattern is
documented and the slot reserved, but no exemplar exists yet.

**Adapt for this engine.** Lift the three live patterns and reserve the
fourth:

- **Quick Start path**: `docs/quick-start/getting-started/` with anchored
  embeds from `docs/code-examples/examples/quick-start/getting_started_v*.rs`
  CI-checked with `cargo check --examples`.
- **Book path**: `docs/book/` with conceptual prose and short illustrative
  snippets; no compile requirement.
- **Migration guides**: `docs/migration-guides/` one file per release, PR
  badges, before/after blocks. Start the file `0.0-to-0.1.md` from the
  first stable cut.
- **Advanced examples**: reserve `docs/advanced-examples/` but leave
  empty until there's a polished case study.

Use TOML frontmatter (`+++`). Adopt `weight`, `aliases`, `redirect_to`,
and `[extra] status = "draft"` conventions verbatim. Static site: Zola
is the pragmatic choice — Bevy uses it, file references in this doc work
1:1.

---

## 9. Cross-linking conventions and shortcodes

Bevy uses **four** cross-link patterns with a clear hierarchy. Adopt them
in this priority order:

### 9.1 Anchored embed from a compiled source file (Quick Start only)

The load-bearing primitive. Source files live in a sibling Cargo
workspace (`learning-code-examples/examples/`). The shortcode:

```
{{ file_code_block(file="quick-start/getting_started_v1.rs", anchor="basic_app") }}
```

…is defined at
[`templates/shortcodes/file_code_block.md`](https://github.com/bevyengine/bevy-website/blob/98b5d77/templates/shortcodes/file_code_block.md):

```jinja
{%-if not language-%}
  {%-set language = "rs"-%}
{%-endif-%}
{%-set code = load_data(path="learning-code-examples/examples/" ~ file)-%}
{%-if anchor-%}
  {%-set code_lines = code | split(pat="\n")-%}
  {%-set code = ""-%}
  {%-set in_anchor = false-%}
  {%-set hidden_line = false-%}
  {%-for line in code_lines-%}
    {%-if line is ending_with("// ANCHOR_END: " ~ anchor)-%}
      {%-set_global in_anchor = false-%}
    {%-endif-%}
    {%-if line is ending_with("// HIDE")-%}
      {%-set_global hidden_line = true-%}
    {%-else-%}
      {%-set_global hidden_line = false-%}
    {%-endif-%}
    {%-if in_anchor and not hidden_line and not "// ANCHOR:" in line and not "// ANCHOR_END:" in line-%}
    {%-set_global code = code ~ line ~ "
"-%}
    {%-endif-%}
    {%-if line is ending_with("// ANCHOR: " ~ anchor)-%}
      {%-set_global in_anchor = true-%}
    {%-endif-%}
  {%-endfor-%}
{%-endif-%}
```{{language}}
{{code-}}
```
```

This is the same `// ANCHOR: foo` / `// ANCHOR_END: foo` convention
mdBook uses. The `// HIDE` line suffix is Bevy's extension — it lets a
line exist for `cargo check` but disappear from the doc.

### 9.2 Reference-style links to `docs.rs`

For every Rust API mention. Always pinned to `/latest/`:

```
[`App`]: https://docs.rs/bevy/latest/bevy/app/struct.App.html
[`App::run`]: https://docs.rs/bevy/latest/bevy/app/struct.App.html#method.run
```

The `/latest/` pin is **mandated** by the contributing guide so links
don't go stale on version bump.

### 9.3 Relative internal cross-references

Between Book chapters, by content URL:

```
[systems]: /learn/book/control-flow/systems
[resources]: /learn/book/storing-data/resources
[events]: /learn/book/control-flow/events
[schedules]: /learn/book/the-game-loop/schedules
[plugins]: /learn/book/modular-architecture/plugins
```

### 9.4 Plain GitHub links to `examples/` on the `latest` branch

For "go see a working program":

```
With that, you should have everything you need to start
[exploring our examples](https://github.com/bevyengine/bevy/tree/latest/examples#examples)
```

### 9.5 No inline runnable-WASM embeds in prose

The runnable examples page is its own gallery (`/examples/`). Prose pages
**never embed iframes**. The Book and Quick Start link out to either
docs.rs or the example gallery; they don't try to inline a canvas. This
keeps prose pages cheap, the page-load model simple, and the asset
budget predictable.

### 9.6 Other useful shortcodes

| Shortcode | Purpose |
|---|---|
| `file_code_block.md` | Anchored embed (above) |
| `load_markdown.md` | Embed external markdown inline |
| `callout.html` | Sidebar callouts (`type=info/warning/note`) |
| `heading_metadata.html` | PR/author chips under a heading |
| `migration_guides.md` | Render aggregated guide from `_guides.toml` |
| `changelog.md` | PR-grouped changelog |
| `release_notes.md` | Composes release notes |
| `incorrect_code_block.html` | "Don't do this" annotated block |
| `todo.html` | TODO marker (visible in published drafts) |
| `compare_slider.html` | Before/after image slider |
| `media_caption.html` | Captioned media |

`callout.html` (full body):

```html
<aside class="callout callout--{{ type | default(value="info") }}">
  {{ body | markdown | safe }}
</aside>
```

Used inline as `{% callout(type="warning") %} ... {% end %}`. Types
observed: `info`, `warning`, `note`.

**Adapt for this engine.** Implement these four shortcodes from day one,
in this priority order:

1. **`file_code_block`** with the same anchor/HIDE convention. Single
   load-bearing primitive — implement it first, before writing any prose.
2. **`callout`** for the three types Bevy uses.
3. **`heading_metadata`** with `prs=[…]` and an optional `authors=[…]`,
   for migration guides.
4. **`incorrect_code_block`** for "don't do this" examples — surprisingly
   helpful when explaining anti-patterns in a retro engine.

Skip `compare_slider`, `media_caption`, and `migration_guides` aggregator
until there's actual demand.

---

## 10. Rustdoc and `docs.rs` integration

### 10.1 Manifest metadata

[`Cargo.toml`](https://github.com/bevyengine/bevy/blob/3cc7161/Cargo.toml)
top-of-file: `documentation = "https://docs.rs/bevy"`.

`[package.metadata.docs.rs]` block (lines 5189–5206):

```toml
[package.metadata.docs.rs]
# This cfg is needed so that #[doc(fake_variadic)] is correctly propagated for
# impls for re-exported traits. ...
rustc-args = ["--cfg", "docsrs_dep"]
cargo-args = ["-Zunstable-options", "-Zrustdoc-scrape-examples"]
rustdoc-args = [
  "-Zunstable-options",
  "--generate-link-to-definition",
  "--generate-macro-expansion",
  "--html-after-content",
  "docs-rs/trait-tags.html",
]
all-features = true
```

Three production-grade choices:

- **`-Zrustdoc-scrape-examples`** harvests usage snippets from
  `examples/*.rs` into the API docs. This is why every `[[example]]` has
  `doc-scrape-examples = true` (CI-enforced).
- **`--generate-link-to-definition` + `--generate-macro-expansion`** give
  clickable defs and inline macro expansion in rustdoc.
- **`--html-after-content docs-rs/trait-tags.html`** injects custom badges
  showing whether a type implements `Component`, `Resource`, etc.

### 10.2 Crate-root `lib.rs` pattern

```rust
#![cfg_attr(docsrs, feature(doc_cfg))]
#![expect(
    clippy::doc_markdown,
    reason = "Clippy lints for un-backticked identifiers within the cargo features list, which we don't want."
)]
//! [![Bevy Logo](https://bevy.org/assets/bevy_logo_docs.svg)](https://bevy.org)
//!
//! Bevy is an open-source, modular game engine ...
//!
//! Check out the [Bevy website](https://bevy.org) for more information, read the
//! [Quick Start Guide](https://bevy.org/learn/quick-start/introduction) ...
//!
//! ## Example
//!
//! Here is a simple "Hello, World!" Bevy app:
//! ```
//! use bevy::prelude::*;
//!
//! fn main() {
//!    App::new()
//!        .add_systems(Update, hello_world_system)
//!        .run();
//! }
//! ...
//! ```
```

Conventions:

- `#![cfg_attr(docsrs, feature(doc_cfg))]` to gate the `doc_cfg` feature
  only on docs.rs builds.
- Crate-root `//!` opens with a banner image, one-paragraph description,
  a *runnable* doc-test "Example" block, then links *out* to the
  website's Quick Start. Rustdoc is the API reference; the long-form
  tutorial lives on the website.
- Doc-comment fences are exercised by `cargo test --doc`. The
  contributing guide warns: "The code in doc comments is compiled and
  tested."

### 10.3 `dev-docs.bevy.org`

A `cargo doc`-of-`main` deployment exists for unreleased APIs (referenced
from `writing-docs.md`). Useful for contributors needing API references
ahead of a release tag.

**Adapt for this engine.** Set up rustdoc properly *before* the public
1.0 cut:

- Top-of-`Cargo.toml`: `documentation = "https://docs.rs/<our-crate>"`.
- `[package.metadata.docs.rs]` with `all-features = true` and
  `-Zrustdoc-scrape-examples`.
- Crate-root `//!` on `crates/engine/src/lib.rs` with: banner image,
  one-paragraph pitch, a runnable Hello World doc-test, link out to the
  Quick Start.
- `#![cfg_attr(docsrs, feature(doc_cfg))]` at the crate root.
- A nightly `cargo doc --document-private-items` build deployed somewhere
  (GitHub Pages preview) for unreleased APIs.

---

## 11. Versioning examples and docs across releases

Bevy doesn't preserve old examples — they're updated in-place; users read
old examples from git tags (`git checkout v0.4.0`), as documented in
`examples/README.md:23-30`. What Bevy *does* preserve are migration
guides and release notes, drafted **per-PR** in a dedicated folder.

### 11.1 The `_release-content/` drafting folders

```
_release-content/
├── README.md
├── migration-guides/
│   ├── migration_guides_template.md
│   ├── README.md
│   └── <feature>.md            # one per breaking PR
├── migration_guides.md         # style guide for migration entries
└── release-notes/
    └── <feature>.md            # one per noteworthy PR
```

PRs labelled `M-Migration-Guide` must copy
`migration_guides_template.md`:

```
---
title: Feature that broke
pull_requests: [14791, 15458, 15269]
---
```

…into a new file in `migration-guides/`. CI's `check-release-content`
job (`ci.yml:581-594`) runs
`cargo run --package export-content -- --check` to validate the markdown
is well-formed.

### 11.2 Migration-guide style enforced in prose

From `_release-content/migration_guides.md:59-103`:

> "Keep it short and sweet: What, then why, then how to migrate. Some
> helpful standardized phrases: `OldType` is now `NewType`. Replace all
> references and imports. … Make sure it's searchable by directly naming
> the types and methods involved. Use backticks for types … Avoid
> headings. If you must, use only level-two (`##`) headings."

### 11.3 Asset attribution per-file

`assets/` is excluded from the published crate via:

```toml
exclude = ["assets/", "tools/", ".github/", "crates/", "examples/wasm/assets/"]
```

…and per-asset attribution ships as `*.txt` next to the asset
(`assets/fonts/OFL.txt`, `assets/cursors/.../License.txt`, etc.). No
top-level `assets/README.md`. No formal asset size budget in CI; the
informal rule from `_release-content/README.md` is "avoid bloating the
git repo." Preferred formats: `.png` for textures, `.wgsl`/`.frag`/`.vert`
for shaders, `.gltf`/`.glb` for models, `.ogg` for audio.

### 11.4 Aggregated changelog

`templates/shortcodes/migration_guides.md` reads a `_guides.toml`
manifest grouped by `areas` and assembles a single aggregated guide page.
Used for release-notes posts; the per-release `.md` files in
`learn/migration-guides/` are then hand-curated from the drafts.

**Adapt for this engine.** Adopt the per-PR drafting folder pattern early
— it's the cheapest way to keep release notes coherent as PRs land.

- `spec/release-content/migration-guides/` + a template file.
- `spec/release-content/release-notes/` + a template file.
- A `tools/release-content/` CLI with `--check` for CI.
- PR-label-driven: every breaking PR adds a migration file; CI fails if
  it doesn't.

Don't try to preserve old examples — keep them current and rely on git
tags. Do version migration guides per release pair.

---

## 12. Recipe: adapt for the retro engine

A concrete checklist mapped to our workspace layout:

```
crates/
  engine-core/       # platform-agnostic, no_std-capable, source of `engine::platform::*`
  engine/            # umbrella facade — ONLY public import surface for examples
  engine-wasm/       # wasm host runner
  engine-native/     # native host runner
  engine-mobile/     # mobile host runner
  engine-libretro/   # libretro core
examples/
  hello_world.rs
  2d/...
  platform/
    html5.rs               # promoted from html5-clear once a sibling lands
    native.rs
    mobile/                # sub-crate (lib + cdylib)
    libretro/              # sub-crate (cdylib)
  wasm/                    # static shell: index.html + favicon + assets symlink
  testbed/                 # multi-scene regression harness
  stress_tests/
  tools/                   # gamepad_viewer, scene_viewer
tools/
  docs-generator/          # build-templated-pages analogue
  build-wasm-example/      # per-example wasm-bindgen driver
  example-showcase/        # orchestrator: run, build-wasm, build-website-list
  release-content/         # PR-drafted migration-guide + release-notes validator
docs/                      # Zola root (or future engine-website/)
  quick-start/
  book/
  migration-guides/
  advanced-examples/       # reserved, empty
  contribute/
  code-examples/           # Cargo workspace whose examples Quick Start anchors against
spec/
  references/
    bevy-examples.md       # this file
spec/release-content/
  migration-guides/
  release-notes/
```

### 12.1 Day-one minimum (do these before example #5)

1. **Metadata schema** — workspace `Cargo.toml` requires `[[example]]` +
   `[package.metadata.example.<n>]` blocks with `name`, `description`,
   `category`, `wasm`, plus per-host booleans `native`, `mobile`,
   `libretro`. CI panics on missing.
2. **README generator** — `tools/docs-generator` with `check-missing` and
   `update` subcommands. CI gates `git diff --quiet HEAD --` after
   `update`.
3. **Style rules in `examples/STYLE.md`** — `//!` line, `use
   engine::prelude::*`, App skeleton, `setup` for Startup, `verb_noun`
   systems, no module split per file.
4. **CI grep gate** banning `use engine_core::*` / `use engine_wasm::*` /
   `use engine_native::*` / `use engine_mobile::*` / `use
   engine_libretro::*` inside `examples/` and `tests/`.
5. **`cargo check --workspace --examples`** in CI.
6. **`engine::platform::*` module** in `engine-core` — re-exports
   `HashMap`, `Instant`, atomics, channels. Source from `std` on hosted
   targets, from `portable-atomic`/`hashbrown`/`spin` on bare-metal.

### 12.2 Within the first six months

7. **Wasm static shell** at `examples/wasm/index.html` matching Bevy's
   30-line template. Pick a canvas selector contract (e.g. `#engine`).
8. **`tools/build-wasm-example`** — per-example wasm-bindgen driver,
   `--api webgl` for now, single profile, no `wasm-opt` yet. Writes
   `_headers` with `Content-Type: application/wasm`.
9. **`engine-ci-testing` feature** in `engine-core` — reads a RON event
   script (`Exit at frame N`, `Screenshot at frame N`,
   `ScreenshotAndExit at frame N`) with a `fixed_frame_time` override.
10. **CI workflow**: headless run of every example with a 100-frame cap,
    upload screenshots as artifacts. Pixel-diff comes later.
11. **Quick Start skeleton** — `docs/quick-start/getting-started/` with
    one walkthrough (`setup.md`, `apps.md`, `ecs.md`, `plugins.md`,
    `resources.md`), Zola front-matter, `file_code_block`-equivalent
    shortcode reading `docs/code-examples/examples/quick-start/*.rs`.
12. **Per-PR migration-guide drafts** in `spec/release-content/` from
    the first breaking change onward.

### 12.3 Before the public 1.0

13. **WASM website with runnable gallery** — drive
    `tools/build-wasm-example` per example, emit Zola content pages with
    the canvas + boot script. One origin is fine; no Cloudflare split.
14. **WebGPU twin build** *if* the engine grows feature-divergent WebGL
    and WebGPU paths. Don't bother otherwise.
15. **Mobile sub-crate** (`examples/platform/mobile/`) with iOS Xcode
    project + Android Gradle project. CI link-check on both via
    `validation-jobs`-style workflow.
16. **Libretro sub-crate** (`examples/platform/libretro/`) with a
    `cdylib` `lib.rs` exporting the libretro callbacks; CI does a build +
    `retroarch -L core -v --max-frames=100 dummy.rom` smoke test.
17. **`docs.rs` setup**: `[package.metadata.docs.rs]` block with
    `all-features = true`, `-Zrustdoc-scrape-examples`,
    `--generate-link-to-definition`. Crate-root banner + Hello World
    doc-test.
18. **Pixel-diff CI** with screenshots uploaded to a public viewer
    (Pixel Eagle, or a self-hosted GitHub Pages branch).

### 12.4 Patterns *not* to copy yet

- **Cloudflare-split WASM hosting.** Single origin is fine until traffic
  warrants the split.
- **`tools/example-showcase`-style patch files** that `git apply` before
  CI runs. Only adopt if CI runs reveal the same "needs different
  settings in CI than in dev" pressure.
- **`migration_guides.md` aggregator shortcode.** Hand-curate the per-
  release file until release cadence justifies automation.
- **A `dev-docs.engine.org` rolling preview.** Nice to have, low ROI
  pre-1.0.

---

## 13. Reference index of file paths

All paths relative to the cited repository roots.

### Bevy engine (`bevyengine/bevy@3cc7161`)

| Path | What it is |
|---|---|
| `Cargo.toml` | Source of truth for example metadata; `[package.metadata.docs.rs]` block |
| `examples/README.md` | Auto-generated from metadata |
| `examples/hello_world.rs` | Canonical minimal example |
| `examples/2d/move_sprite.rs` | Canonical typical example |
| `examples/ecs/ecs_guide.rs` | Canonical annotated guide (`_guide.rs` convention) |
| `examples/stress_tests/many_cubes.rs` | Canonical benchmark with `argh` CLI |
| `examples/stress_tests/README.md` | Per-category README |
| `examples/testbed/helpers.rs` | Visual-regression multi-scene harness |
| `examples/helpers/widgets.rs` | Shared library example (not a runnable example) |
| `examples/mobile/Cargo.toml` | Mobile sub-crate manifest |
| `examples/mobile/src/lib.rs` | `#[bevy_main]` entry shared by iOS & Android |
| `examples/mobile/build_rust_deps.sh` | iOS build script (per-arch + `lipo`) |
| `examples/mobile/android_example/app/build.gradle` | Gradle project ingesting Rust `.so` |
| `examples/no_std/library/Cargo.toml` | `no_std`-compatible library manifest |
| `examples/no_std/library/src/lib.rs` | `bevy::platform::*` import pattern |
| `examples/wasm/index.html` | 27-line web hosting shell |
| `docs-template/EXAMPLE_README.md.tpl` | Tera template for `examples/README.md` |
| `docs-rs/trait-tags.html` | Rustdoc HTML-after-content injection |
| `tools/build-templated-pages/src/examples.rs` | README generator + metadata validator |
| `tools/build-wasm-example/src/main.rs` | Per-example `wasm-bindgen` driver |
| `tools/example-showcase/src/main.rs` | 892-line orchestrator |
| `tools/example-showcase/*.patch` | CI-only example mutators |
| `.github/workflows/ci.yml` | Metadata check, internal-import grep, example-check jobs |
| `.github/workflows/example-run.yml` | Headless run with frame-cap |
| `.github/workflows/validation-jobs.yml` | Mobile + WASM smoke tests |
| `.github/workflows/send-screenshots-to-pixeleagle.yml` | Visual regression upload |
| `.github/example-run/*.ron` | Frame-cap event scripts |
| `_release-content/migration_guides.md` | Migration-guide style rules |
| `_release-content/migration-guides/migration_guides_template.md` | Per-PR template |

### Bevy website (`bevyengine/bevy-website@98b5d77`)

| Path | What it is |
|---|---|
| `config.toml` | Zola config (base_url, taxonomies, WGSL syntax) |
| `content/learn/_index.md` | Learn landing (template only) |
| `content/learn/links.toml` | Tile data for Learn landing |
| `content/learn/quick-start/getting-started/apps.md` | Example of `file_code_block` use |
| `content/learn/quick-start/getting-started/setup.md` | Tooling-heavy first chapter |
| `content/learn/book/intro/apps-worlds.md` | Example of inline illustrative snippets |
| `content/learn/migration-guides/0.16-to-0.17.md` | Migration guide format |
| `content/learn/contribute/helping-out/writing-docs.md` | Canonical doc-org rulebook |
| `content/learn/contribute/helping-out/creating-examples.md` | Example-writing rules |
| `content/learn/contribute/helping-out/explaining-examples.md` | "Prose in `.rs`, not `.md`" rule |
| `templates/layouts/example.html` | Single-example page: canvas + boot JS + code tabs |
| `templates/layouts/examples.html` | Example gallery card grid |
| `templates/example.html`, `example-webgpu.html` | Thin wrappers selecting CDN base + callout |
| `templates/shortcodes/file_code_block.md` | Anchor-extracting embed |
| `templates/shortcodes/callout.html` | Sidebar callouts |
| `templates/shortcodes/heading_metadata.html` | PR/author chips |
| `templates/shortcodes/migration_guides.md` | Aggregator from `_guides.toml` |
| `static/restart-audio-context.js` | Audio autoplay-unlock shim |
| `static/tools.js` | `progressiveFetch` and helpers |
| `generate-wasm-examples/generate_wasm_examples.sh` | 46-line content-only entry script |
| `.github/workflows/deploy.yml` | Static-site rebuild (every push + nightly) |
| `.github/workflows/build-wasm-examples.yml` | Manual WASM rebuild on release tag |
