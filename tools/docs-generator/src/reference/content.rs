//! Authored catalog validation and compiler-owned Markdown sections.
//!
//! Construct purpose/tutorials remain authored templates. This module supplies
//! complete member tables, exact signatures, canonical links and coverage errors.
use super::{
    inventory::{Construct, Inventory, Member},
    json, safe_relative, Result,
};
use crate::fs_ops::GeneratedFile;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    schema_version: u32,
    exports: BTreeMap<String, Export>,
    #[serde(default)]
    members: BTreeMap<String, Audience>,
    #[serde(default)]
    member_docs: BTreeMap<String, String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    audience: String,
    #[serde(default)]
    page: Option<String>,
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    owner_operations: Vec<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    upstream_url: Option<String>,
    #[serde(default)]
    alias_of: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Audience {
    audience: String,
    #[serde(default)]
    reason: Option<String>,
}

fn validate_audience(audience: &str, reason: Option<&str>) -> Result<()> {
    match audience {
        "game" | "dependency" => Ok(()),
        "host" | "hidden" if reason.is_some_and(|r| !r.trim().is_empty()) => Ok(()),
        _ => Err(format!(
            "invalid audience or missing exclusion reason: {audience}"
        )),
    }
}
fn slug(page: &str) -> Result<()> {
    if page.is_empty()
        || !page
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!("invalid reference page slug {page}"));
    }
    Ok(())
}
pub fn anchor(symbol: &str) -> String {
    let mut out = String::from("api-");
    for byte in symbol.bytes() {
        if byte.is_ascii_alphanumeric() {
            out.push(byte as char);
        } else {
            out.push_str(&format!("-{byte:02x}"));
        }
    }
    out
}
fn member_audience<'a>(catalog: &'a Catalog, c: &str, m: &str) -> &'a str {
    catalog
        .members
        .get(m)
        .map(|a| a.audience.as_str())
        .unwrap_or(&catalog.exports[c].audience)
}
fn url(catalog: &Catalog, symbol: &str) -> Result<String> {
    if catalog
        .members
        .get(symbol)
        .is_some_and(|member| member.audience != "game")
    {
        return Ok("@/advanced/host-integration.md".into());
    }
    if let Some(e) = catalog.exports.get(symbol) {
        if let Some(page) = &e.page {
            return Ok(format!("@/reference/{page}.md#{}", anchor(symbol)));
        }
        if let Some(url) = &e.upstream_url {
            return Ok(url.clone());
        }
        return Ok("@/advanced/host-integration.md".into());
    }
    let mut parent = symbol;
    while let Some((prefix, _)) = parent.rsplit_once("::") {
        if let Some(e) = catalog.exports.get(prefix) {
            if let Some(page) = &e.page {
                return Ok(format!("@/reference/{page}.md#{}", anchor(symbol)));
            }
        }
        parent = prefix;
    }
    Err(format!("no canonical reference destination for {symbol}"))
}
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn table(text: &str) -> String {
    esc(text).replace('|', "&#124;").replace('\n', " ")
}
fn explanation(catalog: &Catalog, m: &Member) -> String {
    match (
        m.docs.trim(),
        catalog
            .member_docs
            .get(&m.symbol)
            .map(|s| s.trim())
            .unwrap_or(""),
    ) {
        ("", extra) => extra.into(),
        (base, "") => base.into(),
        (base, extra) => format!("{base}\n\n{extra}"),
    }
}
fn source_link(source: Option<&str>) -> String {
    source.map(|s|format!("[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/{s})\n\n")).unwrap_or_default()
}
fn linked_docs(catalog: &Catalog, m: &Member, text: &str) -> Result<String> {
    let mut result = text.to_owned();
    for (label, symbol) in &m.links {
        let candidate = if catalog.exports.contains_key(symbol)
            || catalog.members.contains_key(symbol)
            || catalog
                .exports
                .keys()
                .any(|owner| symbol.starts_with(&format!("{owner}::")))
        {
            Some(symbol.clone())
        } else {
            None
        };
        if let Some(symbol) = candidate {
            let target = url(catalog, &symbol)?;
            // `[text](Self::name)`: rustdoc resolved the destination itself,
            // which a browser cannot follow as written.
            result = result.replace(&format!("]({label})"), &format!("]({target})"));
            for pattern in [format!("[`{label}`]"), format!("[{label}]")] {
                // Inline links already carrying a destination must not be doubled.
                result = result.replace(
                    &format!("{pattern}("),
                    &format!("__EXISTING_LINK__{pattern}("),
                );
                result = result.replace(&pattern, &format!("{pattern}({target})"));
                result = result.replace(
                    &format!("__EXISTING_LINK__{pattern}({target})("),
                    &format!("{pattern}("),
                );
            }
        }
    }
    Ok(result)
}

/// A type's own documentation, with `[text](Self::name)` pointed at the
/// type's member `name`, as rustdoc reads it. The inventory keeps resolved
/// links for members only (`linked_docs`); a type's `Self::` is all its docs
/// can mean without them.
fn self_links(catalog: &Catalog, owner: &str, text: &str) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("](Self::") {
        let destination = &rest[start + "](".len()..];
        let Some(end) = destination.find(')') else {
            break;
        };
        let member = &destination["Self::".len()..end];
        out.push_str(&rest[..start]);
        out.push_str(&format!(
            "]({})",
            url(catalog, &format!("{owner}::{member}"))?
        ));
        rest = &destination[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

pub fn render(root: &Path, inventory: &Inventory) -> Result<Vec<GeneratedFile>> {
    let mut catalog: Catalog =
        serde_json::from_value(json::read(&root.join("docs/reference/catalog.json"))?)
            .map_err(|e| e.to_string())?;
    if catalog.schema_version != 1 {
        return Err("unsupported reference catalog schema".into());
    }
    for (symbol, c) in &inventory.constructs {
        if c.hidden && !catalog.exports.contains_key(symbol) {
            catalog.exports.insert(
                symbol.clone(),
                Export {
                    audience: "hidden".into(),
                    page: None,
                    family: None,
                    owner_operations: Vec::new(),
                    reason: Some("Explicit compiler doc(hidden) export.".into()),
                    upstream_url: None,
                    alias_of: None,
                },
            );
        }
        for m in &c.members {
            if m.hidden && !catalog.members.contains_key(&m.symbol) {
                catalog.members.insert(
                    m.symbol.clone(),
                    Audience {
                        audience: "hidden".into(),
                        reason: Some("Explicit compiler doc(hidden) member.".into()),
                    },
                );
            }
        }
    }
    let mut all_members = BTreeSet::new();
    for c in inventory.constructs.values() {
        for m in &c.members {
            all_members.insert(m.symbol.clone());
        }
    }
    let mut problems = Vec::new();
    for (symbol, c) in &inventory.constructs {
        let Some(e) = catalog.exports.get(symbol) else {
            problems.push(format!("unclassified export {symbol}"));
            continue;
        };
        validate_audience(&e.audience, e.reason.as_deref())?;
        if e.audience == "game" {
            slug(
                e.page
                    .as_deref()
                    .ok_or_else(|| format!("missing page for {symbol}"))?,
            )?;
            if e.family.as_deref().unwrap_or("").trim().is_empty() {
                return Err(format!("missing family for {symbol}"));
            }
        }
        if c.dependency && !c.hidden && e.audience != "dependency" {
            return Err(format!(
                "dependency-owned export must link upstream: {symbol}"
            ));
        }
        if e.audience == "dependency"
            && !e
                .upstream_url
                .as_deref()
                .is_some_and(|s| s.starts_with("https://"))
        {
            return Err(format!("missing upstream HTTPS URL for {symbol}"));
        }
        if let Some(alias) = &e.alias_of {
            let canonical = inventory
                .constructs
                .get(alias)
                .ok_or_else(|| format!("missing alias target {alias}"))?;
            if canonical.source != c.source || canonical.kind != c.kind {
                return Err(format!("alias {symbol} does not identify {alias}"));
            }
        }
        for owner in &e.owner_operations {
            if !all_members.contains(owner) {
                problems.push(format!("unknown owner operation {owner} for {symbol}"));
            }
        }
        for m in &c.members {
            if member_audience(&catalog, symbol, &m.symbol) == "game"
                && !m.kind.starts_with("trait_")
                && explanation(&catalog, m).trim().is_empty()
            {
                problems.push(format!("missing member explanation {}", m.symbol));
            }
        }
    }
    for symbol in catalog.exports.keys() {
        if !inventory.constructs.contains_key(symbol) {
            problems.push(format!("stale catalog export {symbol}"));
        }
    }
    for (symbol, a) in &catalog.members {
        validate_audience(&a.audience, a.reason.as_deref())?;
        if !all_members.contains(symbol) {
            problems.push(format!("unknown member classification {symbol}"));
        }
    }
    for (symbol, docs) in &catalog.member_docs {
        if !all_members.contains(symbol) && !inventory.constructs.contains_key(symbol) {
            problems.push(format!("unknown member documentation {symbol}"));
        }
        if docs.trim().is_empty() {
            problems.push(format!("empty member documentation {symbol}"));
        }
    }
    if !problems.is_empty() {
        return Err(format!(
            "reference coverage failed:\n{}",
            problems.join("\n")
        ));
    }
    let snippets = super::snippet_outputs(root)?
        .into_iter()
        .map(|f| (f.path, f.contents))
        .collect::<BTreeMap<_, _>>();
    let mut pages = BTreeMap::new();
    for e in catalog.exports.values().filter(|e| e.audience == "game") {
        let page = e.page.as_ref().unwrap();
        if !pages.contains_key(page) {
            let relative = std::path::PathBuf::from(format!("docs/reference/{page}.md"));
            let text = match snippets.get(&relative) {
                Some(t) => t.clone(),
                None => fs::read_to_string(root.join(&relative))
                    .map_err(|e| format!("{}: {e}", relative.display()))?,
            };
            pages.insert(page.clone(), text);
        }
    }
    for (symbol, c) in &inventory.constructs {
        let e = &catalog.exports[symbol];
        if e.audience != "game" {
            continue;
        }
        let page = pages.get_mut(e.page.as_ref().unwrap()).unwrap();
        let marker = format!("<!-- API: {symbol} -->");
        if page.matches(&marker).count() != 1 {
            return Err(format!(
                "{} requires exactly one {marker}",
                e.page.as_ref().unwrap()
            ));
        }
        let before = page.split(&marker).next().unwrap();
        if !has_intro(before) {
            return Err(format!(
                "{} needs an introductory purpose paragraph before {marker}",
                e.page.as_ref().unwrap()
            ));
        }
        *page = page.replace(&marker, &section(&catalog, c, inventory)?);
    }
    let mut outputs = Vec::new();
    for (page, text) in pages {
        if text.contains("<!-- API:") {
            return Err(format!("unresolved or extra API marker in {page}"));
        }
        let text = tag_generated(&text)?;
        outputs.push(GeneratedFile {
            path: format!("docs/content/reference/{page}.md").into(),
            contents: text,
        });
    }
    outputs.push(GeneratedFile {
        path: "docs/content/reference/_index.md".into(),
        contents: index(&catalog, inventory)?,
    });
    let mut destinations = BTreeSet::new();
    for output in &outputs {
        let limit = if output.path.ends_with("_index.md") {
            256 * 1024
        } else {
            512 * 1024
        };
        if output.contents.len() > limit {
            return Err(format!("{} is {} bytes, exceeding reference source budget {limit}; split editorial content or reduce repeated boilerplate",output.path.display(),output.contents.len()));
        }
        safe_relative(output.path.to_str().ok_or("non-UTF8 destination")?)?;
        if !destinations.insert(output.path.clone()) {
            return Err("duplicate reference destination".into());
        }
    }
    Ok(outputs)
}
fn has_intro(text: &str) -> bool {
    let body = text
        .strip_prefix("+++\n")
        .and_then(|s| s.split_once("\n+++\n").map(|(_, b)| b))
        .unwrap_or("");
    let mut fenced = false;
    body.lines().any(|line| {
        let l = line.trim();
        if l.starts_with("```") {
            fenced = !fenced;
            return false;
        }
        !fenced
            && !l.is_empty()
            && !l.starts_with(['#', '<', '|', '-'])
            && l.chars().any(char::is_alphabetic)
    })
}
fn tag_generated(text: &str) -> Result<String> {
    let (front, body) = text
        .strip_prefix("+++\n")
        .and_then(|s| s.split_once("\n+++\n"))
        .ok_or("reference template needs Zola +++ frontmatter")?;
    let extra = if front.lines().any(|l| l.trim() == "[extra]") {
        front.replace("[extra]", "[extra]\ngenerated_by = \"docs-generator\"")
    } else {
        format!("{front}\n[extra]\ngenerated_by = \"docs-generator\"")
    };
    Ok(format!("+++\n{extra}\n+++\n{body}"))
}
fn trait_documentation(catalog: &Catalog, symbol: &str) -> Option<String> {
    if catalog.exports.contains_key(symbol) {
        return url(catalog, symbol).ok();
    }
    let mut parts = symbol.split("::").collect::<Vec<_>>();
    if !matches!(parts.first().copied(), Some("std" | "core" | "alloc")) {
        return None;
    }
    let name = parts.pop()?;
    // Compiler definition paths can contain private implementation modules.
    // Known std reexports use their public documentation destinations.
    let path = match symbol {
        "core::iter::traits::collect::IntoIterator" => "core/iter".into(),
        "core::iter::traits::iterator::Iterator" => "core/iter".into(),
        "core::ops::deref::Deref" | "core::ops::deref::DerefMut" => "core/ops".into(),
        "core::ops::arith::Mul"
        | "core::ops::arith::Add"
        | "core::ops::arith::Sub"
        | "core::ops::arith::Div" => "core/ops".into(),
        _ => parts.join("/"),
    };
    Some(format!(
        "https://doc.rust-lang.org/stable/{path}/trait.{name}.html"
    ))
}

fn section(catalog: &Catalog, c: &Construct, inventory: &Inventory) -> Result<String> {
    let e = &catalog.exports[&c.symbol];
    let mut out = format!(
        "<a id=\"{}\"></a>\n\n## API: `{}`\n\n```rust\n{}\n```\n\n",
        anchor(&c.symbol),
        c.symbol,
        c.signature
    );
    out.push_str(&source_link(c.source.as_deref()));
    out.push_str(&format!(
        "Available in the checked configurations: {}.\n\n",
        c.availability.join(", ")
    ));
    if !c.docs.trim().is_empty() {
        out.push_str(&format!("{}\n\n", self_links(catalog, &c.symbol, &c.docs)?));
    }
    if let Some(docs) = catalog.member_docs.get(&c.symbol) {
        out.push_str(&format!("{docs}\n\n"));
    }
    if !e.owner_operations.is_empty() {
        out.push_str("### Owner operations\n\n| Operation | Signature | Description |\n| --- | --- | --- |\n");
        for symbol in &e.owner_operations {
            let member = inventory
                .constructs
                .values()
                .flat_map(|c| &c.members)
                .find(|m| &m.symbol == symbol)
                .ok_or_else(|| format!("owner operation missing {symbol}"))?;
            let docs = explanation(catalog, member);
            out.push_str(&format!(
                "| [`{}`]({}) | <code>{}</code> | {} |\n",
                table(symbol),
                url(catalog, symbol)?,
                table(&member.signature),
                table(&linked_docs(
                    catalog,
                    member,
                    docs.split("\n\n").next().unwrap_or("")
                )?)
            ));
        }
        out.push('\n');
    }
    for (title, predicate) in [("Members", false), ("Engine trait implementations", true)] {
        let members = c
            .members
            .iter()
            .filter(|m| {
                m.kind.starts_with("trait_") == predicate
                    && member_audience(catalog, &c.symbol, &m.symbol) == "game"
            })
            .collect::<Vec<_>>();
        if members.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "### {title}\n\n| Member | Signature | Description |\n| --- | --- | --- |\n"
        ));
        for m in &members {
            let mut docs = explanation(catalog, m);
            if docs.is_empty() {
                if let Some(trait_name) = m
                    .impl_context
                    .as_ref()
                    .and_then(|context| c.trait_symbols.get(context))
                {
                    if let Some(link) = trait_documentation(catalog, trait_name) {
                        docs = format!("Implementation of [{trait_name}]({link}).");
                    }
                }
            }
            // The summary links like the full explanation below it does.
            let summary = linked_docs(catalog, m, docs.split("\n\n").next().unwrap_or(""))?;
            out.push_str(&format!(
                "| [{}](#{}) | <code>{}</code> | {} |\n",
                table(&m.symbol),
                anchor(&m.symbol),
                table(&m.signature),
                table(&summary)
            ));
        }
        out.push('\n');
        for m in members {
            out.push_str(&format!(
                "<a id=\"{}\"></a>\n\n#### `{}`\n\n```rust\n{}\n```\n\n",
                anchor(&m.symbol),
                m.symbol,
                m.signature
            ));
            if let Some(context) = &m.impl_context {
                out.push_str(&format!(
                    "Implementation bounds:\n\n```rust\n{context}\n```\n\n"
                ));
            }
            out.push_str(&linked_docs(catalog, m, &explanation(catalog, m))?);
            if let Some(trait_name) = m
                .impl_context
                .as_ref()
                .and_then(|context| c.trait_symbols.get(context))
            {
                if let Some(link) = trait_documentation(catalog, trait_name) {
                    out.push_str(&format!(
                        "\n\n[Trait documentation: `{trait_name}`]({link})"
                    ));
                }
            }
            out.push_str("\n\n");
            out.push_str(&source_link(m.source.as_deref()));
        }
    }
    if !c.trait_impls.is_empty() {
        out.push_str("### Trait implementation inventory\n\n<details>\n<summary>Standard, derived and blanket trait implementations</summary>\n\nConcrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).\n\n");
        for declaration in &c.trait_impls {
            if let Some(symbol) = c.trait_symbols.get(declaration) {
                if let Some(link) = trait_documentation(catalog, symbol) {
                    out.push_str(&format!("[Trait documentation]({link})\n\n"));
                }
            }
            out.push_str(&format!("```rust\n{declaration}\n```\n\n"));
        }
        out.push_str("</details>\n\n");
    }
    Ok(out)
}
fn index(catalog: &Catalog, inventory: &Inventory) -> Result<String> {
    let mut out = include_str!("../../../../docs/reference/index.md")
        .replace("{version}", env!("CARGO_PKG_VERSION"));
    let mut alphabetical = String::new();
    let mut families: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (symbol, c) in &inventory.constructs {
        let e = &catalog.exports[symbol];
        if e.audience != "game" {
            continue;
        }
        alphabetical.push_str(&format!("- [`{symbol}`]({})", url(catalog, symbol)?));
        let members = c
            .members
            .iter()
            .filter(|m| {
                member_audience(catalog, symbol, &m.symbol) == "game"
                    && !m.kind.starts_with("trait_")
            })
            .map(|m| {
                format!(
                    "[{}]({})",
                    table(
                        m.symbol
                            .strip_prefix(&format!("{symbol}::"))
                            .unwrap_or(&m.symbol)
                    ),
                    url(catalog, &m.symbol).unwrap()
                )
            })
            .collect::<Vec<_>>();
        if members.len() > 5 {
            alphabetical.push_str(&format!(
                "\n\n  <details>\n  <summary>{symbol} · {} members</summary>\n\n  {}\n\n  </details>\n",
                members.len(),
                members.join(", ")
            ));
        } else if !members.is_empty() {
            alphabetical.push_str(&format!(": {}", members.join(", ")));
        }
        alphabetical.push('\n');
        families
            .entry(e.family.as_deref().unwrap())
            .or_default()
            .push(symbol);
    }
    out.push_str("\n## By subsystem\n\n");
    for (family, symbols) in families {
        out.push_str(&format!(
            "### {family}\n\n{}\n\n",
            symbols
                .iter()
                .map(|symbol| Ok(format!(
                    "[`{}`]({})",
                    symbol.trim_start_matches("engine::"),
                    url(catalog, symbol)?
                )))
                .collect::<Result<Vec<_>>>()?
                .join(", ")
        ));
    }
    out.push_str("## Alphabetical index\n\nOpen a member list to find a field, method or variant. On the type's page, follow its name in the table for the full signature.\n\n");
    out.push_str(&alphabetical);
    out.push_str("\n## Other exports\n");
    for (audience, title) in [
        ("dependency", "Types from dependencies"),
        ("host", "Host interfaces"),
        ("hidden", "Internal symbols"),
    ] {
        out.push_str(&format!("\n### {title}\n\n"));
        for (symbol, e) in &catalog.exports {
            if e.audience == audience {
                out.push_str(&format!(
                    "- [`{symbol}`]({}) — {}\n",
                    url(catalog, symbol)?,
                    e.reason
                        .as_deref()
                        .unwrap_or("See the upstream documentation.")
                ));
            }
        }
    }
    Ok(out)
}
