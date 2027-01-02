//! Validation rules that keep public docs aligned with platform-neutral examples.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::coverage;
use crate::fs_ops::GeneratedFile;
use crate::metadata::WorkspaceModel;
use crate::snippets;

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
        if !example.hosts.libretro && example.hosts.libretro_reason.is_none() {
            return Err(format!(
                "{}: libretro = false must include a rationale comment",
                example.manifest_path.display()
            ));
        }
        if !example.hosts.android && example.hosts.android_reason.is_none() {
            return Err(format!(
                "{}: android = false must include a rationale comment",
                example.manifest_path.display()
            ));
        }
        if !example.hosts.ios && example.hosts.ios_reason.is_none() {
            return Err(format!(
                "{}: ios = false must include a rationale comment",
                example.manifest_path.display()
            ));
        }

        let source_dir = root.join(&example.example_dir).join("src");
        let lib_path = source_dir.join("lib.rs");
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
        for source_path in rust_sources(&source_dir)? {
            if source_path.file_name().and_then(|name| name.to_str()) == Some("main.rs") {
                continue;
            }
            let source = fs::read_to_string(&source_path)
                .map_err(|error| format!("failed to read {}: {error}", source_path.display()))?;
            for forbidden in ["engine_wasm", "engine_native", "engine_libretro"] {
                if source.contains(forbidden) {
                    return Err(format!(
                        "{}: shared example logic must not import host-specific crate `{forbidden}`",
                        source_path.display()
                    ));
                }
            }
        }
    }

    Ok(())
}

fn rust_sources(directory: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut sources = Vec::new();
    for entry in fs::read_dir(directory)
        .map_err(|error| format!("failed to read {}: {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| format!("failed to read source entry: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            sources.extend(rust_sources(&path)?);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            sources.push(path);
        }
    }
    sources.sort();
    Ok(sources)
}

pub fn check_conflicts(directory: &Path) -> Result<(), String> {
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            if !matches!(
                path.file_name().and_then(|s| s.to_str()),
                Some("public" | "target" | ".git")
            ) {
                check_conflicts(&path)?;
            }
        } else if kind.is_file()
            && matches!(
                path.extension().and_then(|s| s.to_str()),
                Some(
                    "md" | "html"
                        | "css"
                        | "js"
                        | "toml"
                        | "rs"
                        | "json"
                        | "svg"
                        | "txt"
                        | "xml"
                        | "level"
                )
            )
        {
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if let Some(line) = conflict_line(&text, path.extension().is_some_and(|e| e == "md")) {
                return Err(format!(
                    "{}:{line}: unresolved merge conflict marker",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

fn conflict_line(text: &str, markdown: bool) -> Option<usize> {
    let mut heading_text = false;
    let mut fence: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let indented = line.starts_with("    ") || line.starts_with("\t");
        if markdown && !indented {
            if let Some(open) = fence {
                if trimmed.starts_with(open)
                    && trimmed
                        .trim_end()
                        .trim_matches(open.as_bytes()[0] as char)
                        .is_empty()
                {
                    fence = None;
                    heading_text = false;
                    continue;
                }
            } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                let rest = trimmed.trim_start_matches(trimmed.as_bytes()[0] as char);
                fence = Some(&trimmed[..trimmed.len() - rest.len()]);
            }
        }
        // Only paragraph text outside code can take a Setext underline.
        let underline = markdown && heading_text;
        if ["<<<<<<<", ">>>>>>>"].iter().any(|marker| {
            line == *marker
                || line
                    .strip_prefix(marker)
                    .is_some_and(|rest| rest.starts_with(" "))
        }) || line.starts_with("||||||| ")
            || (line == "=======" && !underline)
        {
            return Some(i + 1);
        }
        heading_text = fence.is_none() && !indented && !trimmed.is_empty();
    }
    None
}

#[test]
fn distinguishes_conflicts_from_markdown() {
    for marker in ["<<<<<<< ours", "||||||| base", "=======", ">>>>>>> theirs"] {
        assert_eq!(conflict_line(&format!("text\n\n{marker}\n"), true), Some(3));
    }
    assert_eq!(conflict_line("```text\n>>>>>>>>\n```", true), None);
    assert_eq!(
        conflict_line("```rust\nlet x = 1;\n=======\n```", true),
        Some(3)
    );
    assert_eq!(conflict_line("~~~\ntext\n=======\n~~~", true), Some(3));
    assert_eq!(conflict_line("    code\n=======", true), Some(2));
    assert_eq!(conflict_line("Heading\n=======\n", true), None);
    assert_eq!(conflict_line("text\n=======\n", false), Some(2));
    assert_eq!(conflict_line("======= example\n", false), None);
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
        let file_name = page.file_name().and_then(|name| name.to_str());
        if file_name != Some("_index.md")
            && (page.starts_with("docs/content/concepts")
                || page.starts_with("docs/content/advanced"))
        {
            let content = fs::read_to_string(&path)
                .map_err(|error| format!("failed to read {}: {error}", page.display()))?;
            validate_teaching_depth(&page, &content)?;
        }
    }

    Ok(())
}

pub fn validate_public_docs_avoid_mugen_terms(root: &Path) -> Result<(), String> {
    for path in public_source_files(root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let content = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", relative.display()))?;
        if contains_mugen_term(&relative.to_string_lossy()) || contains_mugen_term(&content) {
            return Err(format!(
                "{}: public engine docs must not publish MUGEN-specific terminology; keep format-specific guidance in source fixtures or external helper projects",
                relative.display()
            ));
        }
    }
    Ok(())
}

pub fn validate_surviving_public_docs_avoid_mugen_terms(
    root: &Path,
    outputs: &[GeneratedFile],
    orphans: &[std::path::PathBuf],
) -> Result<(), String> {
    let generated_paths = outputs
        .iter()
        .filter(|output| output.path.starts_with("docs/content"))
        .map(|output| output.path.as_path())
        .collect::<BTreeSet<_>>();
    let orphan_paths = orphans
        .iter()
        .map(|path| path.as_path())
        .collect::<BTreeSet<_>>();
    for path in public_source_files(root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let content = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", relative.display()))?;
        if generated_paths.contains(relative) || orphan_paths.contains(relative) {
            continue;
        }
        if contains_mugen_term(&relative.to_string_lossy()) || contains_mugen_term(&content) {
            return Err(format!(
                "{}: public engine docs must not publish MUGEN-specific terminology; keep format-specific guidance in source fixtures or external helper projects",
                relative.display()
            ));
        }
    }
    Ok(())
}

pub fn validate_generated_outputs_avoid_mugen_terms(
    outputs: &[GeneratedFile],
) -> Result<(), String> {
    for output in outputs
        .iter()
        .filter(|output| output.path.starts_with("docs/content"))
    {
        if contains_mugen_term(&output.path.to_string_lossy())
            || contains_mugen_term(&output.contents)
        {
            return Err(format!(
                "{}: generated public docs contain game-specific domain terminology",
                output.path.display()
            ));
        }
    }
    Ok(())
}

fn contains_mugen_term(text: &str) -> bool {
    let normalized = text.to_ascii_lowercase().replace("m.u.g.e.n", "mugen");
    normalized
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| token == "mugen")
}

fn public_source_files(root: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut files = Vec::new();
    for relative in ["docs/content", "docs/templates", "docs/static"] {
        files.extend(text_files(&root.join(relative))?);
    }
    let config = root.join("docs/config.toml");
    if config.is_file() {
        files.push(config);
    }
    files.sort();
    Ok(files)
}

pub(crate) fn text_files(directory: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)
        .map_err(|error| format!("failed to read {}: {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| format!("failed to read docs entry: {error}"))?;
        let path = entry.path();
        if path.is_dir() {
            files.extend(text_files(&path)?);
        } else if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("md" | "html" | "css" | "js" | "toml")
        ) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

pub fn validate_coverage_evidence(root: &Path, model: &WorkspaceModel) -> Result<(), String> {
    let packages = model
        .public_examples()
        .map(|example| example.package.as_str())
        .collect::<BTreeSet<_>>();
    for row in coverage::rows() {
        for example in row.example.split(',').map(str::trim) {
            if matches!(
                example,
                "all examples" | "concept docs" | "host target docs"
            ) {
                continue;
            }
            if !packages.contains(example) {
                return Err(format!(
                    "coverage row `{}` references missing example `{example}`",
                    row.feature
                ));
            }
        }
        if let Some(anchor) = row.snippet.strip_prefix("course-00::") {
            snippets::extracted_anchor(&root.join("docs/snippets/course/00/src/lib.rs"), anchor)?;
        } else if let Some((source, anchor)) = row.snippet.split_once("::") {
            snippets::extracted_anchor(&root.join("docs/snippets").join(source), anchor)?;
        }
        if !matches!(
            row.status,
            "compiled snippet + source example checked"
                | "prose/API + source example checked"
                | "prose/API checked"
                | "compiled snippet + prose/API checked"
        ) {
            return Err(format!(
                "coverage row `{}` has unknown evidence status `{}`",
                row.feature, row.status
            ));
        }
    }
    Ok(())
}

fn validate_teaching_depth(path: &Path, content: &str) -> Result<(), String> {
    let section_count = content
        .lines()
        .filter(|line| line.starts_with("## "))
        .count();
    let word_count = content.split_whitespace().count();
    if section_count < 3 || word_count < 250 {
        return Err(format!(
            "{}: documentation is too shallow (found {section_count} teaching sections and {word_count} words; require at least 3 sections and 250 words). Explain the mental model, ordinary API use, important behavior/failures, and a next example before marking coverage checked",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{contains_mugen_term, validate_teaching_depth};
    use std::path::Path;

    #[test]
    fn teaching_depth_rejects_placeholder_pages() {
        let error = validate_teaching_depth(
            Path::new("docs/content/concepts/example.md"),
            "+++\ntitle = \"Example\"\n+++\n\nOne paragraph.",
        )
        .expect_err("placeholder should fail");
        assert!(error.contains("too shallow"));
    }

    #[test]
    fn teaching_depth_accepts_structured_pages() {
        let words = std::iter::repeat("detail")
            .take(250)
            .collect::<Vec<_>>()
            .join(" ");
        let content = format!("## Mental Model\n{words}\n## Use It\n{words}\n## Behavior\n{words}");
        validate_teaching_depth(Path::new("docs/content/concepts/example.md"), &content)
            .expect("structured page should pass");
    }

    #[test]
    fn mugen_term_check_matches_explicit_terms_only() {
        assert!(contains_mugen_term("format-mugen-guide"));
        assert!(contains_mugen_term("M.U.G.E.N compatibility"));
        assert!(!contains_mugen_term("game-agnostic engine guide"));
        assert!(!contains_mugen_term("mugeneration"));
    }
}
