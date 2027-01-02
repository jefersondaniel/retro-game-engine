//! Compiler-derived API reference orchestration for native documentation tooling.
//!
//! Schema import/signatures, catalog semantics and Markdown rendering are separate
//! modules. This entry point reads ignored compiler output and returns owned
//! generated files; it never invokes Cargo or mutates source during check.
mod content;
pub mod extraction;
mod inventory;
mod json;
mod signature;
#[cfg(test)]
mod tests;

use crate::fs_ops::GeneratedFile;
use inventory::{CompilerDoc, Inventory};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, String>;
pub fn field<'a>(v: &'a Value, key: &str) -> Result<&'a Value> {
    v.get(key)
        .ok_or_else(|| format!("missing schema field `{key}`"))
}
pub fn string(v: &Value) -> Result<&str> {
    v.as_str()
        .ok_or_else(|| format!("expected schema string, got {v}"))
}
pub fn array(v: &Value) -> Result<&Vec<Value>> {
    v.as_array()
        .ok_or_else(|| format!("expected schema array, got {v}"))
}

fn load(root: &Path) -> Result<Inventory> {
    extraction::validate_cache(root)?;
    let config: Value = json::read(&root.join("docs/reference/extraction.json"))?;
    let mut inventory = None;
    for entry in array(&config["configurations"])? {
        let name = string(&entry["name"])?;
        let directory = root.join(string(&entry["output"])?);
        let core = CompilerDoc::new(json::read(&directory.join("engine_core.json"))?)?;
        let facade = CompilerDoc::new(json::read(&directory.join("engine.json"))?)?;
        let current = inventory::import(&core, &facade, name)?;
        match &mut inventory {
            Some(existing) => inventory::merge(existing, current)?,
            None => inventory = Some(current),
        }
    }
    inventory.ok_or_else(|| "no extraction configurations".into())
}
pub fn inventory_output(root: &Path) -> Result<GeneratedFile> {
    let inventory = load(root)?;
    Ok(GeneratedFile {
        path: "docs/reference/inventory.json".into(),
        contents: format!(
            "{}\n",
            serde_json::to_string_pretty(&inventory).map_err(|e| e.to_string())?
        ),
    })
}
pub fn outputs(root: &Path) -> Result<Vec<GeneratedFile>> {
    let inventory = load(root)?;
    let mut files = content::render(root, &inventory)?;
    files.push(GeneratedFile {
        path: "docs/reference/inventory.json".into(),
        contents: format!(
            "{}\n",
            serde_json::to_string_pretty(&inventory).map_err(|e| e.to_string())?
        ),
    });
    Ok(files)
}

/// Resolve explicit mappings once, preserving authored prose around each block.
pub fn snippet_outputs(root: &Path) -> Result<Vec<GeneratedFile>> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Mapping {
        page: String,
        source: String,
        anchor: String,
        block: String,
    }
    let entries: Vec<Mapping> =
        serde_json::from_value(json::read(&root.join("docs/snippets/manifest.json"))?)
            .map_err(|e| e.to_string())?;
    let mut pages: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    for entry in entries {
        safe_relative(&entry.page)?;
        safe_relative(&entry.source)?;
        if !entry.page.starts_with("docs/content/")
            && !entry.page.starts_with("docs/reference/")
            && entry.page != "crates/engine/README.md"
        {
            return Err(format!(
                "snippet page outside authored docs: {}",
                entry.page
            ));
        }
        if !seen.insert((entry.page.clone(), entry.block.clone())) {
            return Err(format!(
                "duplicate snippet mapping {}:{}",
                entry.page, entry.block
            ));
        }
        let path = PathBuf::from(&entry.page);
        let text = match pages.remove(&path) {
            Some(text) => text,
            None => fs::read_to_string(root.join(&path))
                .map_err(|e| format!("{}: {e}", path.display()))?,
        };
        let source = crate::snippets::extracted_anchor(&root.join(entry.source), &entry.anchor)?;
        if source.trim().is_empty() {
            return Err(format!(
                "{}: empty snippet anchor {}",
                entry.page, entry.anchor
            ));
        }
        pages.insert(
            path,
            crate::snippets::replace_markdown_block(&text, &entry.block, "rust", &source)?,
        );
    }
    // Walk the authored pages too. A page missing entirely from the manifest
    // would otherwise never reach replace_markdown_block.
    for dir in ["docs/content", "docs/reference"] {
        if !root.join(dir).exists() {
            continue;
        }
        for path in crate::validate::text_files(&root.join(dir))? {
            if path.extension().is_some_and(|ext| ext == "md")
                && !path.starts_with(root.join("docs/content/reference"))
                && path != root.join("docs/reference/README.md")
            {
                check_mappings(root, &path, &seen)?;
            }
        }
    }
    let readme = root.join("crates/engine/README.md");
    if readme.exists() {
        check_mappings(root, &readme, &seen)?;
    }
    Ok(pages
        .into_iter()
        .map(|(path, contents)| GeneratedFile { path, contents })
        .collect())
}

fn check_mappings(
    root: &Path,
    path: &Path,
    seen: &std::collections::BTreeSet<(String, String)>,
) -> Result<()> {
    let page = path
        .strip_prefix(root)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    let text = fs::read_to_string(path).map_err(|e| format!("{page}: {e}"))?;
    for prefix in ["<!-- BEGIN COMPILED: ", "<!-- END COMPILED: "] {
        for tail in text.split(prefix).skip(1) {
            let (block, _) = tail
                .split_once(" -->")
                .ok_or_else(|| format!("{page}: malformed compiled marker"))?;
            if !seen.contains(&(page.clone(), block.into())) {
                return Err(format!("{page}: unmapped compiled block {block}"));
            }
        }
    }
    Ok(())
}

pub fn safe_relative(path: &str) -> Result<()> {
    if Path::new(path)
        .components()
        .any(|p| !matches!(p, std::path::Component::Normal(_)))
    {
        return Err(format!("unsafe documentation path {path}"));
    }
    Ok(())
}

/// Validate a real compiler-produced fixture, separately from ordinary pure tests.
pub fn verify_fixture(root: &Path) -> Result<()> {
    let core = CompilerDoc::new(json::read(
        &root.join("target/reference-fixture/reference_fixture.json"),
    )?)?;
    let facade = CompilerDoc::new(
        serde_json::json!({"format_version":61,"root":0,"paths":{},"index":{
            "0":{"inner":{"module":{"items":[1]}}},
            "1":{"id":1,"visibility":"public","inner":{"use":{"source":"engine_core","name":"engine_core","id":2,"is_glob":true}}}
        }}),
    )?;
    let inventory = inventory::import(&core, &facade, "fixture")?;
    let packet = inventory
        .constructs
        .get("engine::Packet")
        .ok_or("fixture Packet missing")?;
    for suffix in ["::field::value", "::value", "::borrow"] {
        if !packet
            .members
            .iter()
            .any(|m| m.symbol == format!("engine::Packet{suffix}"))
        {
            return Err(format!("fixture member missing: {suffix}"));
        }
    }
    let borrow = packet
        .members
        .iter()
        .find(|m| m.symbol.ends_with("::borrow"))
        .unwrap();
    if !borrow.signature.contains("where T: 'a") {
        return Err("fixture lost where clause".into());
    }
    if !inventory.constructs["engine::Hidden"].hidden {
        return Err("fixture lost hidden attribute".into());
    }
    if inventory.constructs["engine::PrivateFields"]
        .members
        .iter()
        .any(|m| m.symbol.ends_with("::field::1"))
    {
        return Err("fixture exposed private field".into());
    }
    for symbol in [
        "engine::Payload::Tuple::field::0",
        "engine::Payload::Named::field::value",
    ] {
        if !inventory.constructs["engine::Payload"]
            .members
            .iter()
            .any(|m| m.symbol == symbol)
        {
            return Err(format!("fixture missing variant payload {symbol}"));
        }
    }
    if !inventory.constructs.contains_key("engine::RenamedPacket")
        || !inventory.constructs.contains_key("engine::packet")
    {
        return Err("fixture lost alias or macro".into());
    }
    let factory = &inventory.constructs["engine::Factory"];
    for name in ["Output", "LIMIT", "create", "label"] {
        if !factory
            .members
            .iter()
            .any(|m| m.symbol == format!("engine::Factory::{name}"))
        {
            return Err(format!("fixture lost trait member {name}"));
        }
    }
    let argument_impl = &inventory.constructs["engine::accepts_impl"].signature;
    if argument_impl.contains("accepts_impl<") || !argument_impl.contains("value: impl ") {
        return Err(format!(
            "fixture mishandled synthetic impl Trait parameter: {argument_impl}"
        ));
    }
    println!("compiler reference fixture verified");
    Ok(())
}
