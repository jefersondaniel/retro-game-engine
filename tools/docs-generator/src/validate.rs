//! Validation rules that keep public docs aligned with platform-neutral examples.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::coverage;
use crate::metadata::WorkspaceModel;

pub fn validate_metadata(root: &Path, model: &WorkspaceModel) -> Result<(), String> {
    if model.examples.is_empty() {
        return Err("no examples with package.metadata.example were found".to_string());
    }

    let categories: BTreeSet<&str> = model
        .categories
        .iter()
        .map(|category| category.name.as_str())
        .collect();

    for example in &model.examples {
        if !categories.contains(example.category.as_str()) {
            return Err(format!(
                "{}: category `{}` is not declared in root Cargo.toml",
                example.manifest_path.display(),
                example.category
            ));
        }
        if !example.hosts.mobile && example.hosts.mobile_reason.is_none() {
            return Err(format!(
                "{}: mobile = false must include a rationale comment",
                example.manifest_path.display()
            ));
        }
        if !example.hosts.libretro && example.hosts.libretro_reason.is_none() {
            return Err(format!(
                "{}: libretro = false must include a rationale comment",
                example.manifest_path.display()
            ));
        }

        let lib_path = root.join(&example.example_dir).join("src/lib.rs");
        if !lib_path.is_file() {
            return Err(format!(
                "{}: expected shared game logic at src/lib.rs",
                example.example_dir.display()
            ));
        }
        let lib = fs::read_to_string(&lib_path)
            .map_err(|error| format!("failed to read {}: {error}", lib_path.display()))?;
        if !lib.contains("use engine::prelude::*;") {
            return Err(format!(
                "{}: examples must import the public API through `use engine::prelude::*;`",
                lib_path.display()
            ));
        }
        for forbidden in [
            "engine_wasm",
            "engine_native",
            "engine_mobile",
            "engine_libretro",
        ] {
            if lib.contains(forbidden) {
                return Err(format!(
                    "{}: shared example logic must not import host-specific crate `{forbidden}`",
                    lib_path.display()
                ));
            }
        }
    }

    Ok(())
}

pub fn validate_required_docs(root: &Path) -> Result<(), String> {
    for page in coverage::required_pages() {
        let path = root.join(&page);
        if !path.is_file() {
            return Err(format!(
                "{}: missing required documentation page; run `cargo run -p docs-generator -- generate` after adding docs",
                page.display()
            ));
        }
    }

    Ok(())
}
