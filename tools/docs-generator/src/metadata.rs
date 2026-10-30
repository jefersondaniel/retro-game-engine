//! Parses the repository's example metadata from existing Cargo manifests.
//!
//! The parser is deliberately narrow: it supports the simple string/boolean
//! metadata shape this repository owns and reports the manifest path when a
//! required key is missing or malformed.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WorkspaceModel {
    pub categories: Vec<Category>,
    pub examples: Vec<Example>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Category {
    pub key: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Example {
    pub package: String,
    pub crate_name: String,
    pub slug: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub manifest_path: PathBuf,
    pub example_dir: PathBuf,
    pub public_docs: bool,
    pub hosts: HostSupport,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HostSupport {
    pub wasm: bool,
    pub native: bool,
    pub libretro: bool,
    pub libretro_reason: Option<String>,
    pub android: bool,
    pub android_reason: Option<String>,
    pub ios: bool,
    pub ios_reason: Option<String>,
}

impl WorkspaceModel {
    pub fn public_examples(&self) -> impl Iterator<Item = &Example> {
        self.examples.iter().filter(|example| example.public_docs)
    }
}

pub fn load_workspace(root: &Path) -> Result<WorkspaceModel, String> {
    let root_manifest = root.join("Cargo.toml");
    let root_text = read_to_string(&root_manifest)?;
    let mut categories = parse_categories(&root_manifest, &root_text)?;

    let examples_dir = root.join("examples");
    let mut examples = Vec::new();
    for entry in fs::read_dir(&examples_dir)
        .map_err(|error| format!("failed to read {}: {error}", examples_dir.display()))?
    {
        let entry = entry.map_err(|error| format!("failed to read examples entry: {error}"))?;
        let path = entry.path();
        let manifest = path.join("Cargo.toml");
        if manifest.is_file() {
            let text = read_to_string(&manifest)?;
            examples.push(parse_example(root, &manifest, &text)?);
        }
    }

    categories.sort_by(|left, right| left.name.cmp(&right.name));
    examples.sort_by(|left, right| {
        left.category
            .cmp(&right.category)
            .then_with(|| left.display_name.cmp(&right.display_name))
            .then_with(|| left.package.cmp(&right.package))
    });

    Ok(WorkspaceModel {
        categories,
        examples,
    })
}

fn parse_categories(path: &Path, text: &str) -> Result<Vec<Category>, String> {
    let mut categories = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim();
        if let Some(key) = line
            .strip_prefix("[workspace.metadata.example-category.")
            .and_then(|rest| rest.strip_suffix(']'))
        {
            let (body, next) = collect_table(&lines, index + 1);
            categories.push(Category {
                key: key.to_string(),
                name: required_string(path, &body, "name")?,
                description: required_string(path, &body, "description")?,
            });
            index = next;
        } else {
            index += 1;
        }
    }
    if categories.is_empty() {
        return Err(format!(
            "{}: missing [workspace.metadata.example-category.*] entries",
            path.display()
        ));
    }
    Ok(categories)
}

fn parse_example(root: &Path, path: &Path, text: &str) -> Result<Example, String> {
    let package = parse_package_name(path, text)?;
    let lines: Vec<&str> = text.lines().collect();
    let mut metadata = None;
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == "[package.metadata.example]" {
            let (body, _) = collect_table(&lines, index + 1);
            metadata = Some(body);
            break;
        }
    }
    let body = metadata.ok_or_else(|| {
        format!(
            "{}: missing [package.metadata.example] block",
            path.display()
        )
    })?;

    let manifest_path = relative_to(root, path)?;
    let example_dir = manifest_path
        .parent()
        .ok_or_else(|| format!("{}: missing parent directory", path.display()))?
        .to_path_buf();

    Ok(Example {
        crate_name: package.replace('-', "_"),
        slug: package.clone(),
        display_name: required_string(path, &body, "name")?,
        description: required_string(path, &body, "description")?,
        category: required_string(path, &body, "category")?,
        public_docs: match optional_bool(path, &body, "public_docs")? {
            Some(parsed) if !parsed.value && parsed.comment.is_none() => {
                return Err(format!(
                    "{}: public_docs = false must include a rationale comment",
                    path.display()
                ));
            }
            Some(parsed) => parsed.value,
            None => true,
        },
        hosts: HostSupport {
            wasm: required_bool(path, &body, "wasm")?.value,
            native: required_bool(path, &body, "native")?.value,
            libretro: {
                let parsed = required_bool(path, &body, "libretro")?;
                parsed.value
            },
            libretro_reason: required_bool(path, &body, "libretro")?.comment,
            android: required_bool(path, &body, "android")?.value,
            android_reason: required_bool(path, &body, "android")?.comment,
            ios: required_bool(path, &body, "ios")?.value,
            ios_reason: required_bool(path, &body, "ios")?.comment,
        },
        package,
        manifest_path,
        example_dir,
    })
}

fn parse_package_name(path: &Path, text: &str) -> Result<String, String> {
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == "[package]" {
            let (body, _) = collect_table(&lines, index + 1);
            return required_string(path, &body, "name");
        }
    }
    Err(format!("{}: missing [package] block", path.display()))
}

fn collect_table<'a>(lines: &'a [&'a str], mut index: usize) -> (Vec<&'a str>, usize) {
    let mut body = Vec::new();
    while index < lines.len() {
        let trimmed = lines[index].trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            break;
        }
        body.push(lines[index]);
        index += 1;
    }
    (body, index)
}

fn required_string(path: &Path, body: &[&str], key: &str) -> Result<String, String> {
    for line in body {
        let (line_key, value) = split_key_value(line);
        if line_key == Some(key) {
            return parse_string_value(path, key, value.unwrap_or_default());
        }
    }
    Err(format!("{}: missing required key `{key}`", path.display()))
}

#[derive(Clone, Debug)]
struct ParsedBool {
    value: bool,
    comment: Option<String>,
}

fn required_bool(path: &Path, body: &[&str], key: &str) -> Result<ParsedBool, String> {
    for line in body {
        let (line_key, value) = split_key_value(line);
        if line_key == Some(key) {
            let raw = value.unwrap_or_default().trim();
            let (value_part, comment) = split_comment(raw);
            let value = match value_part.trim() {
                "true" => true,
                "false" => false,
                other => {
                    return Err(format!(
                        "{}: key `{key}` must be true or false, got `{other}`",
                        path.display()
                    ))
                }
            };
            return Ok(ParsedBool {
                value,
                comment: comment
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
            });
        }
    }
    Err(format!("{}: missing required key `{key}`", path.display()))
}

fn optional_bool(path: &Path, body: &[&str], key: &str) -> Result<Option<ParsedBool>, String> {
    for line in body {
        let (line_key, value) = split_key_value(line);
        if line_key == Some(key) {
            let raw = value.unwrap_or_default().trim();
            let (value_part, comment) = split_comment(raw);
            return match value_part.trim() {
                "true" | "false" => Ok(Some(ParsedBool {
                    value: value_part.trim() == "true",
                    comment: comment
                        .map(str::trim)
                        .filter(|comment| !comment.is_empty())
                        .map(str::to_string),
                })),
                other => Err(format!(
                    "{}: key `{key}` must be true or false, got `{other}`",
                    path.display()
                )),
            };
        }
    }
    Ok(None)
}

fn split_key_value(line: &str) -> (Option<&str>, Option<&str>) {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return (None, None);
    }
    let Some((key, value)) = trimmed.split_once('=') else {
        return (None, None);
    };
    (Some(key.trim()), Some(value.trim()))
}

fn parse_string_value(path: &Path, key: &str, raw: &str) -> Result<String, String> {
    let (value, _) = split_comment(raw.trim());
    let value = value.trim();
    if let Some(inner) = value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return Ok(inner.to_string());
    }
    Err(format!(
        "{}: key `{key}` must be a quoted string, got `{value}`",
        path.display()
    ))
}

fn split_comment(raw: &str) -> (&str, Option<&str>) {
    let mut quoted = false;
    let mut escaped = false;
    for (index, ch) in raw.char_indices() {
        if quoted && escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '#' if !quoted => return (&raw[..index], Some(&raw[index + 1..])),
            _ => {}
        }
    }
    (raw, None)
}

fn read_to_string(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("failed to read {}: {error}", path.display()))
}

fn relative_to(root: &Path, path: &Path) -> Result<PathBuf, String> {
    path.strip_prefix(root)
        .map(Path::to_path_buf)
        .map_err(|error| format!("failed to relativize {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_hashes_and_escaped_quotes_do_not_start_comments() {
        let raw = r#""Palette #1 and \"quoted #2\"" # rationale"#;
        let (value, comment) = split_comment(raw);
        assert_eq!(value, r#""Palette #1 and \"quoted #2\"" "#);
        assert_eq!(comment, Some(" rationale"));
        assert_eq!(
            parse_string_value(
                Path::new("Cargo.toml"),
                "description",
                r#""Palette #1" # note"#
            )
            .unwrap(),
            "Palette #1"
        );
        assert_eq!(
            split_comment(r#""a\\" # real comment"#).1,
            Some(" real comment")
        );
    }

    #[test]
    fn parses_false_reason_comment() {
        let body = vec!["libretro = false   # compile-only today"];
        let parsed = required_bool(Path::new("Example.toml"), &body, "libretro").unwrap();
        assert!(!parsed.value);
        assert_eq!(parsed.comment.as_deref(), Some("compile-only today"));
    }

    #[test]
    fn parses_optional_public_docs_flag() {
        let body = vec!["public_docs = false # kept out of generic docs"];
        assert_eq!(
            optional_bool(Path::new("Example.toml"), &body, "public_docs")
                .unwrap()
                .map(|parsed| (parsed.value, parsed.comment)),
            Some((false, Some("kept out of generic docs".to_string())))
        );
        assert!(optional_bool(Path::new("Example.toml"), &body, "missing")
            .unwrap()
            .is_none());
    }

    #[test]
    fn public_docs_defaults_to_true_and_false_requires_a_reason() {
        let root = Path::new("/workspace");
        let path = Path::new("/workspace/examples/test/Cargo.toml");
        let manifest = |public_docs: &str| {
            format!(
                "[package]\nname = \"test\"\n\n[package.metadata.example]\nname = \"Test\"\ndescription = \"Test example.\"\ncategory = \"Basics\"\n{public_docs}wasm = true\nnative = true\nlibretro = true\nandroid = true\nios = true\n"
            )
        };

        assert!(
            parse_example(root, path, &manifest(""))
                .unwrap()
                .public_docs
        );
        let error = parse_example(root, path, &manifest("public_docs = false\n")).unwrap_err();
        assert!(error.contains("public_docs = false must include a rationale comment"));
        assert!(
            !parse_example(
                root,
                path,
                &manifest("public_docs = false # source-only compatibility fixture\n")
            )
            .unwrap()
            .public_docs
        );
    }

    #[test]
    fn selects_only_public_examples() {
        let example = |public_docs| Example {
            package: "test".to_string(),
            crate_name: "test".to_string(),
            slug: "test".to_string(),
            display_name: "Test".to_string(),
            description: "Test example.".to_string(),
            category: "Basics".to_string(),
            manifest_path: PathBuf::from("examples/test/Cargo.toml"),
            example_dir: PathBuf::from("examples/test"),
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
        };
        let model = WorkspaceModel {
            categories: Vec::new(),
            examples: vec![example(true), example(false)],
        };

        assert_eq!(model.public_examples().count(), 1);
    }
}
