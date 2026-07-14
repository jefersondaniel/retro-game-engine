//! Native-only documentation tooling for example metadata, gallery pages, and coverage checks.
//!
//! The crate intentionally avoids third-party dependencies so adding the docs
//! tool does not smuggle a new engine dependency decision into the workspace.

mod coverage;
mod fs_ops;
mod metadata;
mod render;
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
    validate::validate_wasm_bindgen_pin(&root)?;

    match command.as_str() {
        "generate" => {
            let outputs = render::render_outputs(&root, &model)?;
            validate::validate_generated_outputs_avoid_mugen_terms(&outputs)?;
            let orphans = fs_ops::orphan_example_pages(&root, &outputs)?;
            validate::validate_surviving_public_docs_avoid_mugen_terms(&root, &outputs, &orphans)?;
            fs_ops::write_outputs(&root, &outputs)?;
            validate::validate_public_docs_avoid_mugen_terms(&root)?;
            Ok(())
        }
        "check" => {
            let outputs = render::render_outputs(&root, &model)?;
            fs_ops::check_outputs(&root, &outputs)?;
            validate::validate_required_docs(&root)?;
            validate::validate_public_docs_avoid_mugen_terms(&root)
        }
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
    "usage: cargo run -p docs-generator -- <generate|check|list-wasm>"
}
