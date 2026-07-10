//! Filesystem adapters for generated documentation sources.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GeneratedFile {
    pub path: PathBuf,
    pub contents: String,
}

pub fn write_outputs(root: &Path, outputs: &[GeneratedFile]) -> Result<(), String> {
    remove_orphan_example_pages(root, outputs)?;
    for output in outputs {
        let path = root.join(&output.path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("failed to create {}: {error}", parent.display()))?;
        }
        fs::write(&path, &output.contents)
            .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
    }
    Ok(())
}

pub fn check_outputs(root: &Path, outputs: &[GeneratedFile]) -> Result<(), String> {
    reject_orphan_example_pages(root, outputs)?;
    let mut stale = Vec::new();
    for output in outputs {
        let path = root.join(&output.path);
        match fs::read_to_string(&path) {
            Ok(existing) if normalize(&existing) == normalize(&output.contents) => {}
            Ok(_) => stale.push(output.path.display().to_string()),
            Err(error) => {
                return Err(format!(
                    "failed to read generated file {}: {error}\nrun `cargo run -p docs-generator -- generate`",
                    output.path.display()
                ));
            }
        }
    }

    if stale.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "generated docs are stale:\n{}\n\nrun `cargo run -p docs-generator -- generate`",
            stale
                .into_iter()
                .map(|path| format!("  - {path}"))
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
}

fn remove_orphan_example_pages(root: &Path, outputs: &[GeneratedFile]) -> Result<(), String> {
    for path in orphan_example_pages(root, outputs)? {
        fs::remove_file(root.join(&path))
            .map_err(|error| format!("failed to remove stale {}: {error}", path.display()))?;
    }
    Ok(())
}

fn reject_orphan_example_pages(root: &Path, outputs: &[GeneratedFile]) -> Result<(), String> {
    let orphans = orphan_example_pages(root, outputs)?;
    if orphans.is_empty() {
        return Ok(());
    }
    Err(format!(
        "orphan generated example pages:\n{}\n\nrun `cargo run -p docs-generator -- generate`",
        orphans
            .iter()
            .map(|path| format!("  - {}", path.display()))
            .collect::<Vec<_>>()
            .join("\n")
    ))
}

fn orphan_example_pages(root: &Path, outputs: &[GeneratedFile]) -> Result<Vec<PathBuf>, String> {
    let directory = PathBuf::from("docs/content/examples");
    let expected = outputs
        .iter()
        .filter(|output| output.path.parent() == Some(directory.as_path()))
        .map(|output| output.path.clone())
        .collect::<BTreeSet<_>>();
    let absolute = root.join(&directory);
    let entries = fs::read_dir(&absolute)
        .map_err(|error| format!("failed to read {}: {error}", absolute.display()))?;
    let mut orphans = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("failed to read example page: {error}"))?;
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("md") {
            continue;
        }
        let relative = directory.join(entry.file_name());
        if expected.contains(&relative) {
            continue;
        }
        let contents = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        if contents.contains("generated_by = \"docs-generator\"") {
            orphans.push(relative);
        }
    }
    orphans.sort();
    Ok(orphans)
}

fn normalize(contents: &str) -> String {
    let mut normalized = contents.replace("\r\n", "\n");
    if !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    normalized
}
