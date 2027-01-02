//! Native-only documentation tooling for example metadata, gallery pages, and coverage checks.
//!
//! JSON parsing dependencies belong to this documentation tool only. Compiler
//! extraction uses a pinned nightly; ordinary engine builds remain on stable.

mod coverage;
mod fs_ops;
mod metadata;
mod reference;
mod render;
mod site_links;
mod snippets;
mod teaching;
mod validate;

use std::path::PathBuf;

pub fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "check".to_string());
    if args.next().is_some() {
        return Err(help("too many arguments"));
    }

    let root = workspace_root()?;
    let model = metadata::load_workspace(&root)?;
    validate::validate_metadata(&root, &model)?;
    validate::validate_coverage_evidence(&root, &model)?;

    match command.as_str() {
        "reference-fixture" => reference::verify_fixture(&root),
        "reference-extract" => reference::extraction::extract(&root),
        "reference-stage" => reference::extraction::stage(&root),
        "reference-inventory" => {
            let output = reference::inventory_output(&root)?;
            std::fs::write(root.join(&output.path), output.contents)
                .map_err(|error| error.to_string())
        }
        "generate" => {
            let mut outputs = render::render_outputs(&root, &model)?;
            merge_reference_outputs(&root, &mut outputs)?;
            validate::validate_generated_outputs_avoid_mugen_terms(&outputs)?;
            let orphans = fs_ops::orphan_example_pages(&root, &outputs)?;
            validate::validate_surviving_public_docs_avoid_mugen_terms(&root, &outputs, &orphans)?;
            fs_ops::write_outputs(&root, &outputs)?;
            validate::validate_public_docs_avoid_mugen_terms(&root)?;
            Ok(())
        }
        "check" => {
            validate::check_conflicts(&root.join("docs"))?;
            let mut outputs = render::render_outputs(&root, &model)?;
            merge_reference_outputs(&root, &mut outputs)?;
            fs_ops::check_outputs(&root, &outputs)?;
            validate::validate_required_docs(&root)?;
            validate::validate_public_docs_avoid_mugen_terms(&root)
        }
        // After `zola build` and `reference-stage`: the built site's links.
        "site-check" => site_links::check(&root.join("docs/public"), &root.join("docs/static")),
        "list-wasm" => {
            for example in model.public_examples().filter(|example| example.hosts.wasm) {
                println!("{}", example.package);
            }
            Ok(())
        }
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(())
        }
        other => Err(help(&format!("unknown command `{other}`"))),
    }
}

fn workspace_root() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|error| format!("failed to read cwd: {error}"))?;
    if cwd.join("Cargo.toml").is_file() && cwd.join("examples").is_dir() {
        return Ok(cwd);
    }
    for ancestor in cwd.ancestors() {
        if ancestor.join("Cargo.toml").is_file() && ancestor.join("examples").is_dir() {
            return Ok(ancestor.to_path_buf());
        }
    }
    Err("could not find workspace root containing Cargo.toml and examples/".to_string())
}

fn help(message: &str) -> String {
    format!("{message}\n\n{}", usage())
}

fn usage() -> &'static str {
    "usage: cargo run -p docs-generator -- <generate|check|site-check|list-wasm|reference-inventory|reference-extract|reference-stage|reference-fixture>"
}

fn merge_reference_outputs(
    root: &std::path::Path,
    outputs: &mut Vec<fs_ops::GeneratedFile>,
) -> Result<(), String> {
    for output in reference::snippet_outputs(root)?
        .into_iter()
        .chain(reference::outputs(root)?)
    {
        if let Some(existing) = outputs.iter_mut().find(|file| file.path == output.path) {
            *existing = output;
        } else {
            outputs.push(output);
        }
    }
    Ok(())
}
