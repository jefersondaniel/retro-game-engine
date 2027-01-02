//! Renders committed documentation sources from validated example metadata.

use std::fs;
use std::path::{Path, PathBuf};

use crate::coverage;
use crate::fs_ops::GeneratedFile;
use crate::metadata::{Example, WorkspaceModel};
use crate::teaching;

const MAX_EXAMPLE_SOURCE_BYTES: usize = 128 * 1024;
const MAX_EXAMPLE_PAGE_BYTES: usize = 512 * 1024;

pub fn render_outputs(root: &Path, model: &WorkspaceModel) -> Result<Vec<GeneratedFile>, String> {
    let mut outputs = Vec::new();
    outputs.push(GeneratedFile {
        path: PathBuf::from("examples/README.md"),
        contents: normalize_eof(render_examples_readme(model)),
    });
    outputs.push(GeneratedFile {
        path: PathBuf::from("docs/content/examples/_index.md"),
        contents: normalize_eof(render_examples_index(model)),
    });
    outputs.push(GeneratedFile {
        // Maintainer material: a repository file beside docs/README.md, not
        // a site page, so reader navigation only holds pages that teach.
        path: PathBuf::from("docs/coverage-matrix.md"),
        contents: normalize_eof(render_coverage_matrix()),
    });
    outputs.extend(render_example_pages(root, model)?);
    Ok(outputs)
}

fn render_example_pages(root: &Path, model: &WorkspaceModel) -> Result<Vec<GeneratedFile>, String> {
    let mut outputs = Vec::new();
    for example in model.public_examples() {
        outputs.push(GeneratedFile {
            path: PathBuf::from("docs/content/examples").join(format!("{}.md", example.slug)),
            contents: normalize_eof(render_example_page(root, example)?),
        });
    }
    Ok(outputs)
}

fn normalize_eof(contents: String) -> String {
    format!("{}\n", contents.trim_end())
}

fn render_examples_readme(model: &WorkspaceModel) -> String {
    let mut out = String::new();
    out.push_str("# Examples\n\n");
    out.push_str("Examples are small, platform-neutral crates that teach the public `engine::prelude::*` API. Host-specific files are wrappers only; they should not fork game logic.\n\n");
    out.push_str("This README is generated from per-example `[package.metadata.example]` blocks. To update it, run:\n\n");
    out.push_str("```bash\ncargo run -p docs-generator -- generate\n```\n\n");
    for category in &model.categories {
        out.push_str(&format!(
            "## {}\n\n{}\n\n",
            category.name, category.description
        ));
        out.push_str("Example | Description\n");
        out.push_str("--- | ---\n");
        for example in model
            .public_examples()
            .filter(|example| example.category == category.name)
        {
            out.push_str(&format!(
                "[`{}`](./{}) | {}\n",
                example.package, example.slug, example.description
            ));
        }
        out.push('\n');
    }
    out.push_str(native_usage());
    out.push_str(wasm_usage());
    out.push_str(libretro_usage());
    out.push_str(android_usage());
    out.push_str(ios_usage());
    out
}

fn render_examples_index(model: &WorkspaceModel) -> String {
    let mut out = String::new();
    out.push_str(
        "+++\ntitle = \"Examples\"\ntemplate = \"index.html\"\nsort_by = \"title\"\n+++\n\n",
    );
    out.push_str("Open an example and scroll to **Run In Browser**. Try one change, then look under **Source Files** for the code that explains it. You can do this without installing anything. To start your own project, follow the [Quick Start](@/quick-start/_index.md) and [course](@/tutorials/_index.md).\n\n");
    let mut remaining: Vec<_> = model.public_examples().collect();
    for (heading, choices) in [
        ("Start with one picture", &[
            ("clear-color", "Find the color chosen for an empty screen."),
            ("bouncing-sprite", "Tap an arrow, let go and watch what happens at the edge. Then try Space followed by an arrow."),
            ("sprite-animation", "Follow three frames back to three rectangles in one image."),
        ][..]),
        ("Compare drawing techniques", &[
            ("palette-sprite", "Watch the colors change while the pattern stays in place."),
            ("text-hud", "Compare how lines wrap and where the text lines up."),
            ("blend-clip", "Compare changing how colors mix with cutting away part of a picture."),
            ("mesh-basics", "Look for the card turned in perspective."),
        ]),
        ("Try the controls", &[
            ("logical-viewport", "Press V and move the pointer from the picture into a border."),
            ("platform-scene", "Compare what moves with the camera and what stays fixed on the screen."),
            ("pcm-stream", "Use Left and Right to change the pitch of a tone made from samples."),
        ]),
        ("Follow data through a game", &[
            ("custom-loader-sprite-sheet", "Trace a rectangle in an XML file to the picture it selects."),
            ("background-worker", "Find where the game takes the latest ball positions from a worker."),
            ("two-player-link", "Compare the two views of a WebRTC connection on one page."),
        ]),
    ] {
        out.push_str(&format!("## {heading}\n\n"));
        for &(slug, hint) in choices {
            if let Some(i) = remaining.iter().position(|e| e.slug == slug) {
                let example = remaining.remove(i);
                out.push_str(&format!("- [{}](@/examples/{slug}.md) — {hint}\n", example.display_name));
            }
        }
        out.push('\n');
    }
    // Keep newly published examples reachable before they have a guided exercise.
    if !remaining.is_empty() {
        out.push_str("## More examples\n\n");
        for example in remaining {
            out.push_str(&format!(
                "- [{}](@/examples/{}.md) — {}\n",
                example.display_name, example.slug, example.description
            ));
        }
    }
    out
}

fn render_example_page(root: &Path, example: &Example) -> Result<String, String> {
    let teaching = teaching::for_example(&example.package)?;
    let mut out = String::new();
    out.push_str(&format!(
        "+++\ntitle = \"{}\"\ndescription = \"{}\"\ntemplate = \"example.html\"\n[extra]\ngenerated_by = \"docs-generator\"\npackage = \"{}\"\nwasm = {}\n+++\n\n",
        example.display_name,
        example.description,
        example.package,
        example.hosts.wasm,
    ));
    out.push_str(&format!("{}\n\n", example.description));
    out.push_str("## What To Expect\n\n");
    out.push_str(teaching.expected);
    out.push_str("\n\n");
    if !teaching.controls.is_empty() {
        out.push_str("## Controls\n\n");
        for control in teaching.controls {
            out.push_str(&format!("- {control}\n"));
        }
        out.push('\n');
    }
    out.push_str("## What This Teaches\n\n");
    for concept in teaching.concepts {
        out.push_str(&format!("- {concept}\n"));
    }
    out.push('\n');
    out.push_str("## Portable Source\n\n");
    let uses = match example.category.as_str() {
        "Networking" => "`engine::prelude::*` and `engine_net`",
        _ => "`engine::prelude::*`",
    };
    out.push_str(&format!("The shared `Game` implementation uses {uses}. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.\n\n"));

    if example.hosts.wasm {
        out.push_str("## Run In Browser\n\n");
        out.push_str(&format!(
            "<div class=\"example-runner\" data-example=\"{}\">\n  <canvas id=\"engine-canvas\" tabindex=\"0\" aria-label=\"{} canvas\"></canvas>\n</div>\n\n",
            example.slug, example.display_name
        ));
        if !teaching.controls.is_empty() || teaching.uses_audio {
            out.push_str("Focus the canvas for keyboard controls. Click, tap or press a key to enable audio before testing a sound effect. Runtime diagnostics are reported in the developer console.\n\n");
        } else {
            out.push_str("Runtime diagnostics are reported in the developer console.\n\n");
        }
    }

    out.push_str("## Run It From The Repository\n\n");
    out.push_str("This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.\n\n");
    out.push_str("```bash\n");
    out.push_str("git clone https://github.com/jefersondaniel/retro-game-engine.git\n");
    out.push_str("cd retro-game-engine\n");
    if example.hosts.native {
        out.push_str(&format!(
            "cargo run -p {} --features native\n",
            example.package
        ));
    }
    if example.hosts.libretro {
        out.push_str(&format!(
            "cargo build -p {} --features libretro --lib\n",
            example.package
        ));
    }
    if example.hosts.android {
        out.push_str(&format!("cargo rge apk -p {} --run\n", example.package));
    }
    if example.hosts.ios {
        out.push_str(&format!("cargo rge ios -p {} --run\n", example.package));
    }
    if example.hosts.wasm {
        out.push_str(&format!("cargo rge web -p {} --serve\n", example.package));
    }
    out.push_str("```\n\n");
    if example.hosts.wasm {
        out.push_str("For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.\n\n");
    }
    if example.hosts.libretro {
        out.push_str(&format!(
            "For libretro, load `target/debug/lib{}.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.\n\n",
            example.crate_name
        ));
    }
    if example.hosts.android {
        out.push_str("For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.\n\n");
    }
    if example.hosts.ios {
        out.push_str("For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.\n\n");
    }
    out.push_str("## Troubleshooting\n\n");
    out.push_str(
        "- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.\n",
    );
    out.push_str("- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.\n");
    if teaching.uses_audio {
        out.push_str("- Silent browser audio: click, tap, or press a key on the page first. Looping music requested earlier starts then; one-shot sounds requested before the unlock are dropped, so trigger them again.\n");
    }
    out.push_str("## Source Files\n\n");
    out.push_str("Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.\n\n");
    append_source(
        &mut out,
        "Shared game logic",
        &example.example_dir.join("src/lib.rs"),
        true,
        root,
    )?;
    let main_path = example.example_dir.join("src/main.rs");
    if root.join(&main_path).is_file() {
        append_source(&mut out, "Thin native wrapper", &main_path, false, root)?;
    }
    for helper in helper_sources(root, &example.example_dir)? {
        append_source(
            &mut out,
            &format!(
                "Helper module `{}`",
                helper.file_name().unwrap().to_string_lossy()
            ),
            &helper,
            false,
            root,
        )?;
    }
    if out.len() > MAX_EXAMPLE_PAGE_BYTES {
        return Err(format!(
            "generated example page for `{}` is {} bytes, exceeding the {} byte page budget; curate or split source presentation",
            example.package,
            out.len(),
            MAX_EXAMPLE_PAGE_BYTES
        ));
    }
    Ok(out)
}

fn render_coverage_matrix() -> String {
    let mut out = String::new();
    out.push_str("# Coverage Matrix\n\n");
    out.push_str("This maintainer-facing matrix maps the authoritative guide sections to public documentation pages (their sources under `content/`) and concrete evidence. It is generated by `cargo run -p docs-generator -- generate`; edit `tools/docs-generator/src/coverage.rs`, not this file.\n\n");
    out.push_str("Evidence describes what readers can inspect: a `compiled tutorial` is exercised by Cargo, a `published example` links real example source into the gallery, and `documented API` means the page explains the contract but is not a substitute for rustdoc or implementation tests. Target-specific runtime evidence belongs in release verification, not the learning path.\n\n");
    out.push_str("| Guide/API group | Feature | Public page | Example/snippet | Verification |\n");
    out.push_str("|---|---|---|---|---|\n");
    for row in coverage::rows() {
        out.push_str(&format!(
            "| {} | {} | [{}]({}) | {} / {} | {} |\n",
            row.guide,
            row.feature,
            row.page,
            coverage::page_source_link(row.page),
            row.example,
            row.snippet,
            public_evidence_label(row.status)
        ));
    }
    out
}

fn public_evidence_label(status: &str) -> &'static str {
    match status {
        "compiled snippet + source example checked" => "compiled tutorial + published example",
        "prose/API + source example checked" => "documented API + published example",
        "prose/API checked" => "documented API",
        "compiled snippet + prose/API checked" => "compiled tutorial + documented API",
        _ => "unrecognized evidence",
    }
}

fn append_source(
    out: &mut String,
    label: &str,
    path: &Path,
    open: bool,
    root: &Path,
) -> Result<(), String> {
    let source_path = root.join(path);
    let source = fs::read_to_string(&source_path)
        .map_err(|error| format!("failed to read source {}: {error}", path.display()))?;
    if source.len() > MAX_EXAMPLE_SOURCE_BYTES {
        return Err(format!(
            "{} is {} bytes, exceeding the {} byte inline-source budget; link the full file and add a curated teaching source instead",
            path.display(),
            source.len(),
            MAX_EXAMPLE_SOURCE_BYTES
        ));
    }
    out.push_str(&format!(
        "### Source File: {}{}\n\n`{}`\n\n```rust\n{}\n```\n\n",
        label,
        if open { " (start here)" } else { "" },
        markdown_path(path),
        source
    ));
    Ok(())
}

fn markdown_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn helper_sources(root: &Path, example_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let relative_src = example_dir.join("src");
    let src = root.join(&relative_src);
    let entries =
        fs::read_dir(&src).map_err(|error| format!("failed to read {}: {error}", src.display()))?;
    let mut helpers = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("failed to read src entry: {error}"))?;
        let absolute_path = entry.path();
        let path = absolute_path
            .strip_prefix(root)
            .map_err(|error| format!("failed to relativize {}: {error}", absolute_path.display()))?
            .to_path_buf();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if path.extension().and_then(|ext| ext.to_str()) == Some("rs")
            && name != "lib.rs"
            && name != "main.rs"
        {
            helpers.push(path);
        }
    }
    helpers.sort();
    Ok(helpers)
}

fn native_usage() -> &'static str {
    r#"Native examples run through an explicit Cargo feature. Each native launcher is a thin wrapper that calls the same public `engine::run!(ExampleGame)` macro as library-style targets:

```bash
cargo run -p clear-color --features native
```

If startup fails before a window appears, inspect the reported host error rather than treating a successful compile as visible runtime proof.

For maintainer smoke coverage, run:

```bash
./scripts/smoke_native_desktop.sh
./scripts/verify_production_desktop.sh
```

"#
}

fn wasm_usage() -> &'static str {
    r#"## Web Smoke Test

Build any wasm-capable example for the browser and serve it:

```bash
cargo rge web -p clear-color --serve
```

Open `http://127.0.0.1:3000/`. `cargo rge` is this repository's alias for its `rge-cli` (`.cargo/config.toml`); it needs the `wasm-bindgen` CLI at the version `Cargo.lock` pins. The export, in `target/rge-web/<package>/`, holds the page, the bindgen output and the example's assets at their repository paths (`examples/assets/...`), as `[package.metadata.rge]` lists them. Browser runtime diagnostics are written to the developer console. [`wasm/`](./wasm/README.md) keeps a shared page for building by hand.
"#
}

fn libretro_usage() -> &'static str {
    r#"
## Libretro Cores

Build a libretro-capable example from its shared game library:

```bash
cargo build -p clear-color --features libretro --lib
```

Load the generated core with an `.rge` marker at the workspace root so example
asset paths resolve. Follow [Libretro packaging](./libretro/README.md) for
RetroArch launch commands, Flatpak access, controls and architecture requirements.
"#
}

fn ios_usage() -> &'static str {
    r#"
## iOS Apps

On a Mac with Xcode, build an iOS-capable example as an app bundle, then
install and launch it in the iOS Simulator:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo rge ios -p clear-color --run
```

The first finger acts as the pointer. Physical devices need signing; see
[iOS app support](../docs/content/advanced/ios.md) for details.
"#
}

fn android_usage() -> &'static str {
    r#"
## Android Apps

Package an Android-capable example as a development-signed APK, then install
and start it on a device connected with USB debugging:

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
cargo rge apk -p clear-color --run
adb logcat -s engine
```

`cargo rge apk` needs the Android SDK, an NDK, and a JDK; it bundles the
example's `[package.metadata.rge]` assets. The first finger acts as the
pointer, and Back arrives as `SystemButton::Back`; examples do not quit on
Back, so leave them with Home. See
[Android app support](../docs/content/advanced/android.md) for details.
"#
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::{Category, HostSupport};

    #[test]
    fn public_indexes_omit_non_public_examples() {
        let model = WorkspaceModel {
            categories: vec![Category {
                key: "basics".to_string(),
                name: "Basics".to_string(),
                description: "Basic examples.".to_string(),
            }],
            examples: vec![
                example("visible-example", true),
                example("private-fixture", false),
            ],
        };

        for rendered in [
            render_examples_readme(&model),
            render_examples_index(&model),
        ] {
            assert!(rendered.contains("visible-example"));
            assert!(!rendered.contains("private-fixture"));
        }

        let hidden_only = WorkspaceModel {
            categories: model.categories.clone(),
            examples: vec![example("private-fixture", false)],
        };
        assert!(render_example_pages(Path::new("/missing"), &hidden_only)
            .unwrap()
            .is_empty());
    }

    fn example(package: &str, public_docs: bool) -> Example {
        Example {
            package: package.to_string(),
            crate_name: package.replace('-', "_"),
            slug: package.to_string(),
            display_name: package.to_string(),
            description: format!("The {package} example."),
            category: "Basics".to_string(),
            manifest_path: PathBuf::from(format!("examples/{package}/Cargo.toml")),
            example_dir: PathBuf::from(format!("examples/{package}")),
            public_docs,
            hosts: HostSupport {
                wasm: true,
                native: true,
                libretro: true,
                libretro_reason: None,
                android: true,
                android_reason: None,
                ios: true,
                ios_reason: None,
            },
        }
    }
}
