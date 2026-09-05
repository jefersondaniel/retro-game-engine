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
    for output in outputs {
        let path = root.join(&output.path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("failed to create {}: {error}", parent.display()))?;
        }
        fs::write(&path, &output.contents)
            .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
    }
    remove_orphan_example_pages(root, outputs)?;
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
        "orphan generated documentation pages:\n{}\n\nrun `cargo run -p docs-generator -- generate`",
        orphans
            .iter()
            .map(|path| format!("  - {}", path.display()))
            .collect::<Vec<_>>()
            .join("\n")
    ))
}

pub(crate) fn orphan_example_pages(
    root: &Path,
    outputs: &[GeneratedFile],
) -> Result<Vec<PathBuf>, String> {
    let mut orphans = Vec::new();
    for directory in ["docs/content/examples", "docs/content/reference"] {
        let directory = PathBuf::from(directory);
        let expected = outputs
            .iter()
            .filter(|output| output.path.parent() == Some(directory.as_path()))
            .map(|output| output.path.clone())
            .collect::<BTreeSet<_>>();
        let absolute = root.join(&directory);
        if !absolute.exists() {
            continue;
        }
        for entry in fs::read_dir(&absolute)
            .map_err(|error| format!("failed to read {}: {error}", absolute.display()))?
        {
            let entry = entry.map_err(|error| error.to_string())?;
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
            if is_generator_owned_markdown(&contents) {
                orphans.push(relative);
            }
        }
    }
    orphans.sort();
    Ok(orphans)
}

pub(crate) fn is_generator_owned_markdown(contents: &str) -> bool {
    let mut lines = contents.lines();
    if lines.next().map(str::trim) != Some("+++") {
        return false;
    }

    let mut in_extra = false;
    let mut owns_page = false;
    for line in lines {
        let line = line.trim();
        if line == "+++" {
            return owns_page;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_extra = line == "[extra]";
            continue;
        }
        if in_extra {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() == "generated_by" && value.trim() == "\"docs-generator\"" {
                owns_page = true;
            }
        }
    }
    false
}

fn normalize(contents: &str) -> String {
    let mut normalized = contents.replace("\r\n", "\n");
    if !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn removes_only_tagged_orphan_example_pages() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "retro-game-engine-docs-generator-{}-{unique}",
            std::process::id()
        ));
        let examples = root.join("docs/content/examples");
        fs::create_dir_all(&examples).unwrap();
        let generated = examples.join("generated.md");
        let expected = examples.join("expected.md");
        let handwritten = examples.join("handwritten.md");
        let generated_contents =
            "+++\ntitle = \"Generated\"\n[extra]\ngenerated_by = \"docs-generator\"\n+++\n";
        fs::write(&generated, generated_contents).unwrap();
        fs::write(&expected, generated_contents).unwrap();
        fs::write(
            &handwritten,
            "A handwritten page quoting `generated_by = \"docs-generator\"`.\n",
        )
        .unwrap();

        let outputs = vec![GeneratedFile {
            path: PathBuf::from("docs/content/examples/expected.md"),
            contents: generated_contents.to_string(),
        }];

        let error = reject_orphan_example_pages(&root, &outputs).unwrap_err();
        assert!(error.contains("generated.md"));

        remove_orphan_example_pages(&root, &outputs).unwrap();

        assert!(!generated.exists());
        assert!(expected.exists());
        assert!(handwritten.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ownership_marker_must_be_in_closed_extra_frontmatter() {
        assert!(is_generator_owned_markdown(
            "+++\n[extra]\ngenerated_by = \"docs-generator\"\n+++\n"
        ));
        assert!(!is_generator_owned_markdown(
            "generated_by = \"docs-generator\"\n"
        ));
        assert!(!is_generator_owned_markdown(
            "+++\n[extra]\ngenerated_by = \"docs-generator\"\n"
        ));
        assert!(!is_generator_owned_markdown(
            "+++\ngenerated_by = \"docs-generator\"\n+++\n"
        ));
    }
}
