//! Extracts compiled Rust anchors and synchronizes them into tutorial Markdown.
//!
//! Rust fixtures remain the source of truth. This module accepts nested anchors,
//! rejects malformed markers, and replaces explicitly managed Markdown blocks
//! without owning the surrounding tutorial prose.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const START_PREFIX: &str = "// ANCHOR: ";
const END_PREFIX: &str = "// ANCHOR_END: ";

pub fn extracted_anchor(path: &Path, name: &str) -> Result<String, String> {
    let source = fs::read_to_string(path)
        .map_err(|error| format!("failed to read snippet source {}: {error}", path.display()))?;
    parse_anchors(&source)?
        .remove(name)
        .ok_or_else(|| format!("{}: missing snippet anchor `{name}`", path.display()))
}

pub fn replace_markdown_block(
    markdown: &str,
    name: &str,
    language: &str,
    contents: &str,
) -> Result<String, String> {
    let start = format!("<!-- BEGIN COMPILED: {name} -->");
    let end = format!("<!-- END COMPILED: {name} -->");
    let start_offset = unique_marker(markdown, &start)?;
    let end_offset = unique_marker(markdown, &end)?;
    if end_offset <= start_offset {
        return Err(format!("compiled block `{name}` ends before it starts"));
    }
    let replacement = format!(
        "{start}\n\n```{language}\n{}\n```\n{end}",
        contents.trim_end()
    );
    Ok(format!(
        "{}{}{}",
        &markdown[..start_offset],
        replacement,
        &markdown[end_offset + end.len()..]
    ))
}

fn unique_marker(contents: &str, marker: &str) -> Result<usize, String> {
    let mut matches = contents.match_indices(marker);
    let offset = matches
        .next()
        .map(|(offset, _)| offset)
        .ok_or_else(|| format!("missing marker `{marker}`"))?;
    if matches.next().is_some() {
        return Err(format!("duplicate marker `{marker}`"));
    }
    Ok(offset)
}

fn parse_anchors(source: &str) -> Result<BTreeMap<String, String>, String> {
    let mut completed = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut active: Vec<(String, String)> = Vec::new();

    for (index, line) in source.lines().enumerate() {
        let line_number = index + 1;
        if let Some(name) = line.trim().strip_prefix(START_PREFIX) {
            if name.is_empty() || !seen.insert(name.to_string()) {
                return Err(format!(
                    "line {line_number}: empty or duplicate snippet anchor `{name}`"
                ));
            }
            active.push((name.to_string(), String::new()));
            continue;
        }
        if let Some(name) = line.trim().strip_prefix(END_PREFIX) {
            let Some((active_name, contents)) = active.pop() else {
                return Err(format!(
                    "line {line_number}: snippet anchor `{name}` closes without opening"
                ));
            };
            if active_name != name {
                return Err(format!(
                    "line {line_number}: snippet anchor `{name}` closes `{active_name}`"
                ));
            }
            completed.insert(active_name, contents.trim_end().to_string());
            continue;
        }

        for (_, contents) in &mut active {
            contents.push_str(line);
            contents.push('\n');
        }
    }

    if let Some((name, _)) = active.last() {
        return Err(format!("unclosed snippet anchor `{name}`"));
    }
    Ok(completed)
}

#[cfg(test)]
mod tests {
    use super::{parse_anchors, replace_markdown_block};

    #[test]
    fn extracts_nested_anchors_without_marker_lines() {
        let anchors = parse_anchors(
            "// ANCHOR: outer\nfirst\n// ANCHOR: inner\nsecond\n// ANCHOR_END: inner\nthird\n// ANCHOR_END: outer\n",
        )
        .expect("anchors parse");
        assert_eq!(anchors["inner"], "second");
        assert_eq!(anchors["outer"], "first\nsecond\nthird");
    }

    #[test]
    fn replaces_one_managed_markdown_block() {
        let markdown =
            "before\n<!-- BEGIN COMPILED: game -->\nold\n<!-- END COMPILED: game -->\nafter\n";
        let rendered = replace_markdown_block(markdown, "game", "rust", "fn main() {}")
            .expect("block replaces");
        assert!(rendered.contains("```rust\nfn main() {}\n```"));
        assert!(!rendered.contains("\nold\n"));
    }
}
