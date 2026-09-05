//! Public export graph and member identities for the engine facade.
//!
//! Resolves the core reexports and facade prelude against compiler indexes.
//! Numeric rustdoc IDs stay local to one import and never enter generated data.
use super::{array, field, signature, string, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Member {
    pub hidden: bool,
    pub impl_context: Option<String>,
    pub symbol: String,
    pub kind: String,
    pub signature: String,
    pub docs: String,
    pub source: Option<String>,
    pub links: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Construct {
    pub hidden: bool,
    pub symbol: String,
    pub kind: String,
    pub signature: String,
    pub docs: String,
    pub source: Option<String>,
    pub dependency: bool,
    pub members: Vec<Member>,
    pub trait_impls: Vec<String>,
    pub trait_symbols: BTreeMap<String, String>,
    pub compiler_trait_exclusions: BTreeMap<String, String>,
    pub aliases: Vec<String>,
    pub availability: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    pub schema_version: u32,
    pub rustdoc_format: u32,
    pub constructs: BTreeMap<String, Construct>,
}

#[derive(Clone)]
pub struct CompilerDoc {
    pub data: Value,
    symbols: BTreeMap<String, String>,
}
impl CompilerDoc {
    pub fn new(data: Value) -> Result<Self> {
        if data["format_version"] != 61 {
            return Err(format!("unsupported rustdoc schema {}; expected 61; run scripts/extract_reference.sh with its pinned nightly",data["format_version"]));
        }
        if !data["index"].is_object() || !data["paths"].is_object() {
            return Err("missing compiler index/paths".into());
        }
        Ok(Self {
            data,
            symbols: BTreeMap::new(),
        })
    }
    pub fn get(&self, id: &Value) -> Result<&Value> {
        self.data["index"]
            .get(id.to_string())
            .ok_or_else(|| format!("missing compiler item {id}"))
    }
    fn kind<'a>(&self, item: &'a Value) -> Result<(&'a str, &'a Value)> {
        signature::tagged(field(item, "inner")?)
    }
    fn path_symbol(&self, id: &Value) -> Option<String> {
        if let Some(symbol) = self.symbols.get(&id.to_string()) {
            return Some(symbol.clone());
        }
        let parts = self.data["paths"][id.to_string()]["path"].as_array()?;
        Some(public_standard_path(
            &parts
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("::"),
        ))
    }
}

pub fn import(core: &CompilerDoc, facade: &CompilerDoc, configuration: &str) -> Result<Inventory> {
    let core = normalize_paths(core)?;
    let facade = normalize_paths(facade)?;
    let core = &core;
    let facade = &facade;
    let mut out = BTreeMap::new();
    walk(
        core,
        &core.data["root"],
        "engine",
        configuration,
        &mut out,
        &mut BTreeSet::new(),
    )?;
    let root = facade.get(&facade.data["root"])?;
    let mut has_core = false;
    for id in array(&root["inner"]["module"]["items"])? {
        let item = facade.get(id)?;
        let (kind, v) = facade.kind(item)?;
        if kind == "use" && v["source"] == "engine_core" && v["is_glob"] == true {
            has_core = true;
            continue;
        }
        if kind == "module" && item["name"] == "prelude" {
            for export in array(&v["items"])? {
                let e = facade.get(export)?;
                let (k, u) = facade.kind(e)?;
                if k != "use" {
                    return Err("unsupported non-use prelude export".into());
                }
                let name = string(&u["name"])?;
                let symbol = format!("engine::{name}");
                // run! is a facade-local macro, inserted below.
                if let Some(c) = out.get_mut(&symbol) {
                    c.aliases.push(format!("engine::prelude::{name}"));
                } else if name != "run" {
                    return Err(format!("prelude alias has no resolved export: {symbol}"));
                }
            }
            continue;
        }
        let name = item["name"]
            .as_str()
            .or(v["name"].as_str())
            .ok_or("unnamed facade export")?;
        let symbol = format!("engine::{name}");
        let mut c = construct(facade, item, &symbol, configuration)?;
        if name == "run" {
            c.aliases.push("engine::prelude::run".into());
        }
        insert(&mut out, c)?;
    }
    if !has_core {
        return Err(
            "engine facade no longer glob-reexports engine-core; update graph resolver".into(),
        );
    }
    let hidden_prefixes = out
        .values()
        .filter(|c| c.hidden)
        .map(|c| format!("{}::", c.symbol))
        .collect::<Vec<_>>();
    for c in out.values_mut() {
        c.hidden |= hidden_prefixes
            .iter()
            .any(|prefix| c.symbol.starts_with(prefix));
        if c.hidden {
            for member in &mut c.members {
                member.hidden = true;
            }
        }
        c.aliases.sort();
        c.aliases.dedup();
    }
    Ok(Inventory {
        schema_version: 1,
        rustdoc_format: 61,
        constructs: out,
    })
}

fn insert(out: &mut BTreeMap<String, Construct>, c: Construct) -> Result<()> {
    if out.insert(c.symbol.clone(), c.clone()).is_some() {
        return Err(format!("duplicate public construct {}", c.symbol));
    }
    Ok(())
}
fn walk(
    doc: &CompilerDoc,
    id: &Value,
    prefix: &str,
    configuration: &str,
    out: &mut BTreeMap<String, Construct>,
    visited: &mut BTreeSet<String>,
) -> Result<()> {
    if !visited.insert(format!("{id}:{prefix}")) {
        return Err(format!("cyclic public reexport at {prefix}"));
    }
    let module = doc.get(id)?;
    for id in array(&module["inner"]["module"]["items"])? {
        let item = doc.get(id)?;
        if item["visibility"] != "public" {
            continue;
        }
        let (kind, v) = doc.kind(item)?;
        let (name, target) = if kind == "use" {
            if v["is_glob"] == true {
                walk(doc, &v["id"], prefix, configuration, out, visited)?;
                continue;
            }
            (
                string(&v["name"])?,
                doc.data["index"].get(v["id"].to_string()),
            )
        } else {
            (string(&item["name"])?, Some(item))
        };
        let symbol = format!("{prefix}::{name}");
        if let Some(target) = target {
            let mut c = construct(doc, target, &symbol, configuration)?;
            c.hidden |= hidden(item);
            // A renamed export has a public-facing declaration name.
            if target["name"].as_str() != Some(name) {
                c.signature = c
                    .signature
                    .replacen(target["name"].as_str().unwrap_or(""), name, 1);
            }
            let is_module = c.kind == "module";
            insert(out, c)?;
            if is_module {
                walk(doc, &target["id"], &symbol, configuration, out, visited)?;
            }
        } else {
            let path = doc
                .path_symbol(&v["id"])
                .ok_or_else(|| format!("unresolved export {symbol}"))?;
            insert(
                out,
                Construct {
                    hidden: hidden(item),
                    symbol,
                    kind: "dependency".into(),
                    signature: format!("pub use {path} as {name}"),
                    docs: String::new(),
                    source: None,
                    dependency: true,
                    members: Vec::new(),
                    trait_impls: Vec::new(),
                    trait_symbols: BTreeMap::new(),
                    compiler_trait_exclusions: BTreeMap::new(),
                    aliases: Vec::new(),
                    availability: vec![configuration.into()],
                },
            )?;
        }
    }
    visited.remove(&format!("{id}:{prefix}"));
    Ok(())
}
fn source(item: &Value) -> Option<String> {
    let span = &item["span"];
    let file = span["filename"].as_str()?;
    if !file.starts_with("crates/") {
        return None;
    }
    Some(format!("{file}#L{}", span["begin"][0].as_u64()?))
}
fn construct(
    doc: &CompilerDoc,
    item: &Value,
    symbol: &str,
    configuration: &str,
) -> Result<Construct> {
    let (kind, v) = doc.kind(item)?;
    let mut members = Vec::new();
    let mut trait_impls = Vec::new();
    let mut trait_symbols = BTreeMap::new();
    let mut compiler_trait_exclusions = BTreeMap::new();
    match kind {
        "struct" => {
            let kind = &v["kind"];
            if let Some(fields) = kind.get("plain").and_then(|p| p.get("fields")) {
                add_fields(doc, fields, symbol, false, &mut members)?;
            } else if let Some(fields) = kind.get("tuple") {
                add_fields(doc, fields, symbol, false, &mut members)?;
            } else if kind != "unit" {
                return Err(format!("unsupported struct kind {kind}"));
            }
        }
        "union" => add_fields(doc, &v["fields"], symbol, false, &mut members)?,
        "enum" => {
            for id in array(&v["variants"])? {
                let variant = doc.get(id)?;
                let member_start = members.len();
                let name = string(&variant["name"])?;
                let variant_symbol = format!("{symbol}::{name}");
                let vk = &variant["inner"]["variant"]["kind"];
                let payload = if vk == "plain" {
                    String::new()
                } else if let Some(fields) = vk.get("tuple") {
                    add_fields(doc, fields, &variant_symbol, true, &mut members)?;
                    let mut parts = Vec::new();
                    for id in array(fields)? {
                        parts.push(signature::ty(&doc.get(id)?["inner"]["struct_field"])?);
                    }
                    format!("({})", parts.join(", "))
                } else if let Some(fields) = vk.get("struct").and_then(|s| s.get("fields")) {
                    let mut parts = Vec::new();
                    for id in array(fields)? {
                        let f = doc.get(id)?;
                        parts.push(signature::item(f)?);
                    }
                    add_fields(doc, fields, &variant_symbol, true, &mut members)?;
                    format!(" {{ {} }}", parts.join(", "))
                } else {
                    return Err(format!("unsupported enum variant {vk}"));
                };
                let discriminant = variant["inner"]["variant"]["discriminant"]["expr"]
                    .as_str()
                    .map(|e| format!(" = {e}"))
                    .unwrap_or_default();
                members.push(member(
                    doc,
                    variant,
                    variant_symbol,
                    "variant",
                    format!("{name}{payload}{discriminant}"),
                )?);
                if hidden(variant) {
                    for member in &mut members[member_start..] {
                        member.hidden = true;
                    }
                }
            }
        }
        "trait" => {
            for id in array(&v["items"])? {
                let i = doc.get(id)?;
                let (k, _) = doc.kind(i)?;
                members.push(member(
                    doc,
                    i,
                    format!("{symbol}::{}", string(&i["name"])?),
                    k,
                    signature::item(i)?,
                )?);
            }
        }
        _ => {}
    }
    if let Some(impls) = v.get("impls") {
        for id in array(impls)? {
            let imp = doc.get(id)?;
            let body = &imp["inner"]["impl"];
            if !body["trait"].is_null() {
                // Keep the full concrete trait path, including type arguments.
                let declaration = format!(
                    "{}impl{} {}{} for {}{}",
                    if body["is_unsafe"] == true {
                        "unsafe "
                    } else {
                        ""
                    },
                    signature::generics(&body["generics"])?,
                    if body["is_negative"] == true { "!" } else { "" },
                    signature::path(&body["trait"])?,
                    signature::impl_target(body)?,
                    signature::where_clause(&body["generics"])?
                );
                let trait_path = public_standard_path(
                    &doc.path_symbol(&body["trait"]["id"])
                        .unwrap_or_else(|| body["trait"]["path"].as_str().unwrap_or("").to_owned()),
                );
                if compiler_only_trait(&trait_path) {
                    compiler_trait_exclusions.insert(declaration,"Compiler-internal or nightly-only upstream trait; excluded from the stable game API reference.".into());
                    continue;
                }
                trait_symbols.insert(
                    declaration.clone(),
                    doc.path_symbol(&body["trait"]["id"])
                        .unwrap_or_else(|| body["trait"]["path"].as_str().unwrap_or("").to_owned()),
                );
                trait_impls.push(declaration.clone());
                // Engine-authored trait operations remain findable separately.
                if source(imp).is_some()
                    && body["is_synthetic"] != true
                    && body["blanket_impl"].is_null()
                    && !imp["attrs"]
                        .as_array()
                        .is_some_and(|attrs| attrs.iter().any(|a| a == "automatically_derived"))
                {
                    let trait_path = signature::path(&body["trait"])?;
                    for id in array(&body["items"])? {
                        let i = doc.get(id)?;
                        let (k, _) = doc.kind(i)?;
                        members.push(member(
                            doc,
                            i,
                            format!("{symbol}::impl::{trait_path}::{}", string(&i["name"])?),
                            &format!("trait_{k}"),
                            signature::item(i)?,
                        )?);
                        members.last_mut().unwrap().impl_context = Some(declaration.clone());
                    }
                }
                continue;
            }
            for id in array(&body["items"])? {
                let i = doc.get(id)?;
                if i["visibility"] != "public" {
                    continue;
                }
                let (k, _) = doc.kind(i)?;
                members.push(member(
                    doc,
                    i,
                    format!("{symbol}::{}", string(&i["name"])?),
                    k,
                    signature::item(i)?,
                )?);
                members.last_mut().unwrap().impl_context = Some(format!(
                    "impl{} {}{}",
                    signature::generics(&body["generics"])?,
                    signature::ty(&body["for"])?,
                    signature::where_clause(&body["generics"])?
                ));
            }
        }
    }
    members.sort_by(|a, b| a.symbol.cmp(&b.symbol));
    for pair in members.windows(2) {
        if pair[0].symbol == pair[1].symbol {
            return Err(format!("duplicate canonical member {}", pair[0].symbol));
        }
    }
    trait_impls.sort();
    trait_impls.dedup();
    Ok(Construct {
        hidden: hidden(item),
        symbol: symbol.into(),
        kind: kind.into(),
        signature: signature::item(item).map_err(|e| format!("{symbol}: {e}"))?,
        docs: item["docs"].as_str().unwrap_or("").into(),
        source: source(item),
        dependency: item["crate_id"] != 0,
        members,
        trait_impls,
        trait_symbols,
        compiler_trait_exclusions,
        aliases: Vec::new(),
        availability: vec![configuration.into()],
    })
}
fn add_fields(
    doc: &CompilerDoc,
    fields: &Value,
    symbol: &str,
    variant: bool,
    members: &mut Vec<Member>,
) -> Result<()> {
    for id in array(fields)? {
        if id.is_null() {
            continue;
        }
        let i = doc.get(id)?;
        if !variant && i["visibility"] != "public" {
            continue;
        }
        members.push(member(
            doc,
            i,
            format!("{symbol}::field::{}", string(&i["name"])?),
            "field",
            signature::item(i)?,
        )?);
    }
    Ok(())
}
fn member(
    doc: &CompilerDoc,
    item: &Value,
    symbol: String,
    kind: &str,
    signature: String,
) -> Result<Member> {
    let mut links = BTreeMap::new();
    if let Some(map) = item["links"].as_object() {
        for (label, id) in map {
            if let Some(path) = doc.path_symbol(id) {
                links.insert(label.clone(), path.replacen("engine_core::", "engine::", 1));
            }
        }
    }
    Ok(Member {
        hidden: hidden(item),
        impl_context: None,
        symbol,
        kind: kind.into(),
        signature,
        docs: item["docs"].as_str().unwrap_or("").into(),
        source: source(item),
        links,
    })
}

pub fn merge(into: &mut Inventory, other: Inventory) -> Result<()> {
    for (symbol, mut c) in other.constructs {
        if let Some(existing) = into.constructs.get_mut(&symbol) {
            if existing.signature != c.signature
                || existing.members != c.members
                || existing.trait_impls != c.trait_impls
            {
                return Err(format!("target-dependent declaration {symbol}: explicit per-target rendering required before publishing"));
            }
            existing.availability.append(&mut c.availability);
            existing.availability.sort();
            existing.availability.dedup();
        } else {
            into.constructs.insert(symbol, c);
        }
    }
    Ok(())
}

/// Rewrite source-local paths (`super::Image`, private module spellings) to
/// compiler-resolved public paths. IDs, not textual suffix guesses, determine
/// identity; dependency paths retain their upstream crate names.
fn normalize_paths(doc: &CompilerDoc) -> Result<CompilerDoc> {
    fn exports(
        doc: &CompilerDoc,
        id: &Value,
        prefix: &str,
        names: &mut BTreeMap<String, String>,
        seen: &mut BTreeSet<String>,
    ) -> Result<()> {
        if !seen.insert(id.to_string()) {
            return Ok(());
        }
        let item = doc.get(id)?;
        for id in array(&item["inner"]["module"]["items"])? {
            let item = doc.get(id)?;
            if item["visibility"] != "public" {
                continue;
            }
            let (kind, data) = doc.kind(item)?;
            if kind == "use" {
                if data["is_glob"] == true {
                    if doc.data["index"].get(data["id"].to_string()).is_some() {
                        exports(doc, &data["id"], prefix, names, seen)?;
                    }
                } else {
                    names
                        .entry(data["id"].to_string())
                        .or_insert(format!("{prefix}::{}", string(&data["name"])?));
                }
            } else {
                let symbol = format!("{prefix}::{}", string(&item["name"])?);
                names.entry(id.to_string()).or_insert(symbol.clone());
                if kind == "module" && item["name"] != "prelude" {
                    exports(doc, id, &symbol, names, seen)?;
                }
            }
        }
        Ok(())
    }
    let mut names = BTreeMap::new();
    exports(
        doc,
        &doc.data["root"],
        "engine",
        &mut names,
        &mut BTreeSet::new(),
    )?;
    // Member links use rustdoc IDs too; map them before rendering prose.
    for (id, owner) in names.clone() {
        let Some(item) = doc.data["index"].get(&id) else {
            continue;
        };
        let (kind, body) = doc.kind(item)?;
        let mut add = |ids: &Value, prefix: &str| -> Result<()> {
            for id in array(ids)? {
                if id.is_null() {
                    continue;
                }
                let member = doc.get(id)?;
                names
                    .entry(id.to_string())
                    .or_insert(format!("{prefix}::{}", string(&member["name"])?));
            }
            Ok(())
        };
        if kind == "trait" {
            add(&body["items"], &owner)?;
        }
        if let Some(fields) = body["kind"]["plain"].get("fields") {
            add(fields, &format!("{owner}::field"))?;
        }
        if let Some(fields) = body["kind"].get("tuple") {
            add(fields, &format!("{owner}::field"))?;
        }
        if let Some(variants) = body.get("variants") {
            add(variants, &owner)?;
        }
        if let Some(impls) = body.get("impls") {
            for imp in array(impls)? {
                let imp = &doc.get(imp)?["inner"]["impl"];
                if imp["trait"].is_null() {
                    add(&imp["items"], &owner)?;
                }
            }
        }
    }
    for (id, path) in doc.data["paths"].as_object().unwrap() {
        if let Some(parts) = path["path"].as_array() {
            names.entry(id.clone()).or_insert_with(|| {
                public_standard_path(
                    &parts
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("::"),
                )
            });
        }
    }
    fn rewrite(value: &mut Value, names: &BTreeMap<String, String>) {
        match value {
            Value::Object(map) => {
                if map.contains_key("path") && map.contains_key("id") {
                    if let Some(name) = names.get(&map["id"].to_string()) {
                        map.insert("path".into(), name.clone().into());
                    }
                }
                for v in map.values_mut() {
                    rewrite(v, names);
                }
            }
            Value::Array(items) => {
                for v in items {
                    rewrite(v, names);
                }
            }
            _ => {}
        }
    }
    let mut result = doc.clone();
    result.symbols = names.clone();
    rewrite(&mut result.data["index"], &names);
    Ok(result)
}

fn hidden(item: &Value) -> bool {
    item["attrs"].as_array().is_some_and(|attrs| {
        attrs.iter().any(|attr| {
            let text = attr.to_string().replace(' ', "");
            text.contains("doc(hidden)") || text == "\"doc_hidden\""
        })
    })
}

/// Standard items often point at private defining modules in rustdoc JSON.
/// These are reexport mappings for documented standard API paths, not Rust parsing.
fn public_standard_path(path: &str) -> String {
    for (private, public) in [
        ("core::iter::traits::iterator::", "core::iter::"),
        ("core::iter::traits::collect::", "core::iter::"),
        ("core::iter::traits::double_ended::", "core::iter::"),
        ("core::iter::traits::exact_size::", "core::iter::"),
        ("core::panic::unwind_safe::", "core::panic::"),
        ("alloc::io::read::", "std::io::"),
        ("core::io::seek::", "std::io::"),
    ] {
        if let Some(name) = path.strip_prefix(private) {
            return format!("{public}{name}");
        }
    }
    for module in [
        "arith", "bit", "deref", "drop", "index", "range", "function",
    ] {
        if let Some(name) = path.strip_prefix(&format!("core::ops::{module}::")) {
            return format!("core::ops::{name}");
        }
    }
    path.into()
}
fn compiler_only_trait(path: &str) -> bool {
    matches!(
        path,
        "core::asserting::Printable"
            | "core::mem::SizedTypeProperties"
            | "core::clone::TrivialClone"
            | "core::clone::CloneToUninit"
            | "core::marker::Freeze"
            | "core::marker::UnsafeUnpin"
            | "core::marker::StructuralPartialEq"
            | "core::ops::Receiver"
            | "core::io::size_hint::SizeHint"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defining_standard_modules_use_public_reexport_paths() {
        for (source, public) in [
            (
                "core::iter::traits::collect::IntoIterator",
                "core::iter::IntoIterator",
            ),
            ("core::ops::range::Range", "core::ops::Range"),
            (
                "core::panic::unwind_safe::UnwindSafe",
                "core::panic::UnwindSafe",
            ),
            ("alloc::io::read::Read", "std::io::Read"),
            ("core::io::seek::Seek", "std::io::Seek"),
        ] {
            assert_eq!(public_standard_path(source), public);
        }
    }
    #[test]
    fn compiler_only_traits_do_not_become_stable_game_operations() {
        assert!(compiler_only_trait("core::asserting::Printable"));
        assert!(compiler_only_trait("core::ops::Receiver"));
        assert!(!compiler_only_trait("core::ops::Deref"));
        assert!(!compiler_only_trait("engine::Loader"));
    }
}
