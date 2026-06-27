//! Renders committed documentation sources from validated example metadata.

use std::fs;
use std::path::{Path, PathBuf};

use crate::coverage;
use crate::fs_ops::GeneratedFile;
use crate::metadata::{Example, WorkspaceModel};

pub fn render_outputs(model: &WorkspaceModel) -> Result<Vec<GeneratedFile>, String> {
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
        path: PathBuf::from("docs/content/advanced/coverage-matrix.md"),
        contents: normalize_eof(render_coverage_matrix()),
    });
    for example in &model.examples {
        outputs.push(GeneratedFile {
            path: PathBuf::from("docs/content/examples").join(format!("{}.md", example.slug)),
            contents: normalize_eof(render_example_page(example)?),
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
        out.push_str("Example | Description | Web | Native | Mobile | Libretro\n");
        out.push_str("--- | --- | --- | --- | --- | ---\n");
        for example in model
            .examples
            .iter()
            .filter(|example| example.category == category.name)
        {
            out.push_str(&format!(
                "[`{}`](./{}) | {} | {} | {} | {} | {}\n",
                example.package,
                example.slug,
                example.description,
                yes_no(example.hosts.wasm),
                yes_no(example.hosts.native),
                support_with_reason(example.hosts.mobile, example.hosts.mobile_reason.as_deref()),
                support_with_reason(
                    example.hosts.libretro,
                    example.hosts.libretro_reason.as_deref()
                ),
            ));
        }
        out.push('\n');
    }
    out.push_str(native_usage());
    out.push_str(wasm_usage());
    out
}

fn render_examples_index(model: &WorkspaceModel) -> String {
    let mut out = String::new();
    out.push_str("+++\ntitle = \"Examples\"\nsort_by = \"title\"\n+++\n\n");
    out.push_str("Runnable examples use the same platform-neutral game crates from the workspace. The gallery pages show host support, local commands, browser notes, and syntax-highlighted source copied from the real example files.\n\n");
    for category in &model.categories {
        out.push_str(&format!(
            "## {}\n\n{}\n\n",
            category.name, category.description
        ));
        for example in model
            .examples
            .iter()
            .filter(|example| example.category == category.name)
        {
            out.push_str(&format!(
                "- [`{}`](/examples/{}/) - {} Web: {}; native: {}; mobile: {}; libretro: {}.\n",
                example.display_name,
                example.slug,
                example.description,
                yes_no(example.hosts.wasm),
                yes_no(example.hosts.native),
                yes_no(example.hosts.mobile),
                yes_no(example.hosts.libretro)
            ));
        }
        out.push('\n');
    }
    out
}

fn render_example_page(example: &Example) -> Result<String, String> {
    let mut out = String::new();
    out.push_str(&format!(
        "+++\ntitle = \"{}\"\ndescription = \"{}\"\ntemplate = \"example.html\"\n[extra]\npackage = \"{}\"\nwasm = {}\nnative = {}\nmobile = {}\nlibretro = {}\n+++\n\n",
        example.display_name,
        example.description,
        example.package,
        example.hosts.wasm,
        example.hosts.native,
        example.hosts.mobile,
        example.hosts.libretro,
    ));
    out.push_str(&format!("{}\n\n", example.description));
    out.push_str("## Host Support\n\n");
    out.push_str("| Host | Status |\n|---|---|\n");
    out.push_str(&format!(
        "| Web / wasm | {} |\n",
        support_text(example.hosts.wasm, None)
    ));
    out.push_str(&format!(
        "| Native desktop | {} |\n",
        support_text(example.hosts.native, None)
    ));
    out.push_str(&format!(
        "| Mobile | {} |\n",
        support_text(example.hosts.mobile, example.hosts.mobile_reason.as_deref())
    ));
    out.push_str(&format!(
        "| Libretro | {} |\n\n",
        support_text(
            example.hosts.libretro,
            example.hosts.libretro_reason.as_deref()
        )
    ));

    if example.hosts.wasm {
        out.push_str("## Run In Browser\n\n");
        out.push_str(&format!(
            "<div class=\"example-runner\" data-example=\"{}\">\n  <canvas id=\"engine-canvas\" tabindex=\"0\" aria-label=\"{} canvas\"></canvas>\n  <p class=\"runner-note\">Gallery artifacts are generated for deployment. Locally, build them with `./scripts/build_wasm_gallery.sh {}` or use the shared shell commands below.</p>\n</div>\n\n",
            example.slug, example.display_name, example.package
        ));
        out.push_str("Browser audio and keyboard input require a user gesture. Click or focus the canvas before testing controls. Runtime diagnostics are reported in the developer console.\n\n");
    }

    out.push_str("## Local Commands\n\n");
    out.push_str("```bash\n");
    if example.hosts.native {
        out.push_str(&format!(
            "cargo run -p {} --features native\n",
            example.package
        ));
    }
    if example.hosts.wasm {
        out.push_str(&format!(
            "cargo build --target wasm32-unknown-unknown -p {} --lib\nwasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/{}.wasm\npython3 -m http.server 3000 --bind 0.0.0.0 --directory .\n",
            example.package, example.crate_name
        ));
    }
    out.push_str("```\n\n");
    out.push_str("For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.\n\n");
    out.push_str("## Troubleshooting\n\n");
    out.push_str(
        "- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.\n",
    );
    out.push_str("- Asset 404s: serve the workspace root, not only the shell directory.\n");
    out.push_str("- Silent browser audio: interact with the page/canvas and trigger the sound again; pre-unlock sounds are suppressed rather than queued.\n");
    out.push_str("- Mobile and libretro entries are compile seams until those runtimes have visible verification.\n\n");
    out.push_str("## Source Tabs\n\n");
    out.push_str("The shared `Game` implementation is listed first. Thin host wrappers and helper modules are separated so game logic is not confused with packaging code.\n\n");
    append_source(
        &mut out,
        "Shared game logic",
        &example.example_dir.join("src/lib.rs"),
    )?;
    let main_path = example.example_dir.join("src/main.rs");
    if main_path.is_file() {
        append_source(&mut out, "Thin native wrapper", &main_path)?;
    }
    for helper in helper_sources(&example.example_dir)? {
        append_source(
            &mut out,
            &format!(
                "Helper module `{}`",
                helper.file_name().unwrap().to_string_lossy()
            ),
            &helper,
        )?;
    }
    Ok(out)
}

fn render_coverage_matrix() -> String {
    let mut out = String::new();
    out.push_str("+++\ntitle = \"Coverage Matrix\"\n+++\n\n");
    out.push_str("This matrix maps the authoritative guide sections to public documentation, examples, snippets, and verification status. It is generated by `cargo run -p docs-generator -- generate`.\n\n");
    out.push_str("| Guide/API group | Feature | Public page | Example/snippet | Verification |\n");
    out.push_str("|---|---|---|---|---|\n");
    for row in coverage::rows() {
        out.push_str(&format!(
            "| {} | {} | [{}]({}) | {} / {} | {} |\n",
            row.guide, row.feature, row.page, row.page, row.example, row.snippet, row.status
        ));
    }
    out
}

fn append_source(out: &mut String, label: &str, path: &Path) -> Result<(), String> {
    let source = fs::read_to_string(path)
        .map_err(|error| format!("failed to read source {}: {error}", path.display()))?;
    out.push_str(&format!(
        "### Source Tab: {}\n\n`{}`\n\n```rust\n{}\n```\n\n",
        label,
        path.display(),
        source
    ));
    Ok(())
}

fn helper_sources(example_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let src = example_dir.join("src");
    let entries =
        fs::read_dir(&src).map_err(|error| format!("failed to read {}: {error}", src.display()))?;
    let mut helpers = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("failed to read src entry: {error}"))?;
        let path = entry.path();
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

fn yes_no(value: bool) -> &'static str {
    if value {
        "Yes"
    } else {
        "No"
    }
}

fn support_with_reason(value: bool, reason: Option<&str>) -> String {
    if value {
        "Yes".to_string()
    } else {
        format!("No ({})", reason.unwrap_or("not implemented"))
    }
}

fn support_text(value: bool, reason: Option<&str>) -> String {
    if value {
        "Supported by current verification".to_string()
    } else {
        format!(
            "Not a visible runtime yet: {}",
            reason.unwrap_or("not implemented")
        )
    }
}

fn native_usage() -> &'static str {
    r#"Native examples run through an explicit Cargo feature. Each native launcher is a thin wrapper that calls the same public `engine::run!(ExampleGame)` macro as library-style targets:

```bash
cargo run -p clear-color --features native
```

Native audio-bearing examples use the desktop OS audio device. If no compatible default output device is available, native startup reports that as a host error rather than falling back to silent playback.

For maintainer smoke coverage, run:

```bash
./scripts/smoke_native_desktop.sh
./scripts/verify_production_desktop.sh
```

"#
}

fn wasm_usage() -> &'static str {
    r#"## Web Smoke Test

Build any wasm-capable example into the shared static shell:

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

The shared shell imports generated `examples/wasm/target/wasm_example.js`, which is ignored build output. Serve the workspace root so root-relative asset paths such as `/examples/assets/...` resolve. Browser runtime diagnostics are written to the developer console.
"#
}
