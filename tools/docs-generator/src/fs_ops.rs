//! Filesystem adapters for generated documentation sources.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GeneratedFile {
    pub path: PathBuf,
    pub contents: String,
}

pub fn write_outputs(root: &Path, outputs: &[GeneratedFile]) -> Result<(), String> {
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

fn normalize(contents: &str) -> String {
    let mut normalized = contents.replace("\r\n", "\n");
    if !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    normalized
}
