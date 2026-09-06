//! Schema-61 Rust signature rendering from compiler types, never source text.
//!
//! Every recursive type/bound branch is explicit. Unknown schema forms fail so
//! compiler upgrades cannot silently publish incomplete member declarations.

use super::{array, field, string, Result};
use serde_json::Value;

/// Preserve the generic self type of blanket implementations. Rustdoc attaches
/// them to a concrete item but retains the original generic bounds.
pub fn impl_target(body: &Value) -> Result<String> {
    if body["blanket_impl"].is_null() {
        ty(&body["for"])
    } else {
        ty(&body["blanket_impl"])
    }
}

pub fn tagged(value: &Value) -> Result<(&str, &Value)> {
    let object = value.as_object().ok_or("expected tagged schema object")?;
    if object.len() != 1 {
        return Err(format!("expected one schema tag: {value}"));
    }
    let (key, value) = object.iter().next().unwrap();
    Ok((key, value))
}

pub fn ty(value: &Value) -> Result<String> {
    let (kind, v) = tagged(value)?;
    Ok(match kind {
        "primitive" | "generic" => string(v)?.to_owned(),
        "resolved_path" => path(v)?,
        "borrowed_ref" => format!(
            "&{}{}{}",
            optional_string(&v["lifetime"], " ")?,
            if v["is_mutable"] == true { "mut " } else { "" },
            ty(field(v, "type")?)?
        ),
        "raw_pointer" => format!(
            "*{} {}",
            if v["is_mutable"] == true {
                "mut"
            } else {
                "const"
            },
            ty(field(v, "type")?)?
        ),
        "slice" => format!("[{}]", ty(v)?),
        "array" => format!(
            "[{}; {}]",
            ty(field(v, "type")?)?,
            string(field(v, "len")?)?
        ),
        "tuple" => {
            let items = types(v)?;
            format!(
                "({}{})",
                items.join(", "),
                if items.len() == 1 { "," } else { "" }
            )
        }
        "function_pointer" => format!(
            "{}{}fn{}",
            binder(&v["generic_params"])?,
            header(&v["header"])?,
            function_sig(&v["sig"], false)?
        ),
        "impl_trait" => format!("impl {}", bounds(v)?),
        "dyn_trait" => {
            let mut parts = Vec::new();
            for t in array(field(v, "traits")?)? {
                parts.push(format!(
                    "{}{}",
                    binder(&t["generic_params"])?,
                    path(&t["trait"])?
                ));
            }
            if let Some(lifetime) = v["lifetime"].as_str() {
                parts.push(lifetime.to_owned());
            }
            format!("dyn {}", parts.join(" + "))
        }
        "qualified_path" => {
            let this = ty(&v["self_type"])?;
            let trait_path = if v["trait"].is_null() {
                String::new()
            } else {
                path(&v["trait"])?
            };
            let base = if trait_path.is_empty() {
                this
            } else {
                format!("<{this} as {trait_path}>")
            };
            format!("{base}::{}{}", string(&v["name"])?, args(&v["args"])?)
        }
        "infer" => "_".into(),
        _ => return Err(format!("unsupported Rust type `{kind}`: {v}")),
    })
}

fn types(v: &Value) -> Result<Vec<String>> {
    array(v)?.iter().map(ty).collect()
}
fn optional_string(v: &Value, suffix: &str) -> Result<String> {
    if v.is_null() {
        Ok(String::new())
    } else {
        Ok(format!("{}{suffix}", string(v)?))
    }
}

pub fn path(v: &Value) -> Result<String> {
    Ok(format!(
        "{}{}",
        string(field(v, "path")?)?,
        args(&v["args"])?
    ))
}

pub fn args(v: &Value) -> Result<String> {
    if v.is_null() {
        return Ok(String::new());
    }
    let (kind, v) = tagged(v)?;
    match kind {
        "angle_bracketed" => {
            let mut parts = Vec::new();
            for a in array(&v["args"])? {
                let (k, a) = tagged(a)?;
                parts.push(match k {
                    "type" => ty(a)?,
                    "lifetime" => string(a)?.into(),
                    "const" => string(&a["expr"])?.into(),
                    "infer" => "_".into(),
                    _ => return Err(format!("unsupported generic argument {k}")),
                });
            }
            for c in array(&v["constraints"])? {
                let (kind, binding) = tagged(&c["binding"])?;
                let value = match kind {
                    "equality" => {
                        let (k, v) = tagged(binding)?;
                        format!(
                            " = {}",
                            match k {
                                "type" => ty(v)?,
                                "constant" => string(&v["expr"])?.into(),
                                _ => return Err(format!("unsupported equality {k}")),
                            }
                        )
                    }
                    "constraint" => format!(": {}", bounds(binding)?),
                    _ => return Err(format!("unsupported associated constraint {kind}")),
                };
                parts.push(format!(
                    "{}{}{value}",
                    string(&c["name"])?,
                    args(&c["args"])?
                ));
            }
            Ok(if parts.is_empty() {
                String::new()
            } else {
                format!("<{}>", parts.join(", "))
            })
        }
        "parenthesized" => Ok(format!(
            "({}){}",
            types(&v["inputs"])?.join(", "),
            output(&v["output"])?
        )),
        _ => Err(format!("unsupported generic arguments {kind}")),
    }
}

pub fn bounds(v: &Value) -> Result<String> {
    array(v)?
        .iter()
        .map(|b| {
            let (k, b) = tagged(b)?;
            match k {
                "outlives" => Ok(string(b)?.to_owned()),
                "trait_bound" => {
                    let modifier = match string(&b["modifier"])? {
                        "none" => "",
                        "maybe" => "?",
                        "maybe_const" => "~const ",
                        other => return Err(format!("unsupported bound modifier {other}")),
                    };
                    Ok(format!(
                        "{}{modifier}{}",
                        binder(&b["generic_params"])?,
                        path(&b["trait"])?
                    ))
                }
                "use" => {
                    let mut parts = Vec::new();
                    for p in array(b)? {
                        let (_, p) = tagged(p)?;
                        parts.push(string(p)?.to_owned());
                    }
                    Ok(format!("use<{}>", parts.join(", ")))
                }
                _ => Err(format!("unsupported generic bound {k}")),
            }
        })
        .collect::<Result<Vec<_>>>()
        .map(|b| b.join(" + "))
}

pub fn params(v: &Value) -> Result<String> {
    let mut parts = Vec::new();
    for p in array(v)? {
        let name = string(&p["name"])?;
        let (k, v) = tagged(&p["kind"])?;
        // Argument-position impl Trait is already rendered at its argument.
        // rustdoc also records a synthetic parameter that is not Rust syntax.
        if k == "type" && v["is_synthetic"] == true {
            continue;
        }
        parts.push(match k {
            "lifetime" => {
                let bs = array(&v["outlives"])?
                    .iter()
                    .map(string)
                    .collect::<Result<Vec<_>>>()?;
                format!(
                    "{name}{}",
                    if bs.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", bs.join(" + "))
                    }
                )
            }
            "type" => {
                let bs = bounds(&v["bounds"])?;
                format!(
                    "{name}{}{}",
                    if bs.is_empty() {
                        String::new()
                    } else {
                        format!(": {bs}")
                    },
                    if v["default"].is_null() {
                        String::new()
                    } else {
                        format!(" = {}", ty(&v["default"])?)
                    }
                )
            }
            "const" => format!(
                "const {name}: {}{}",
                ty(&v["type"])?,
                if v["default"].is_null() {
                    String::new()
                } else {
                    format!(" = {}", string(&v["default"])?)
                }
            ),
            _ => return Err(format!("unsupported generic parameter {k}")),
        });
    }
    Ok(if parts.is_empty() {
        String::new()
    } else {
        format!("<{}>", parts.join(", "))
    })
}
fn binder(v: &Value) -> Result<String> {
    let p = params(v)?;
    Ok(if p.is_empty() { p } else { format!("for{p} ") })
}

pub fn generics(v: &Value) -> Result<String> {
    if v.is_null() {
        Ok(String::new())
    } else {
        params(&v["params"])
    }
}
pub fn where_clause(v: &Value) -> Result<String> {
    if v.is_null() {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    for p in array(&v["where_predicates"])? {
        let (k, p) = tagged(p)?;
        parts.push(match k {
            "bound_predicate" => format!(
                "{}{}: {}",
                binder(&p["generic_params"])?,
                ty(&p["type"])?,
                bounds(&p["bounds"])?
            ),
            "region_predicate" => format!(
                "{}: {}",
                string(&p["lifetime"])?,
                array(&p["bounds"])?
                    .iter()
                    .map(string)
                    .collect::<Result<Vec<_>>>()?
                    .join(" + ")
            ),
            "eq_predicate" => {
                let (k, rhs) = tagged(&p["rhs"])?;
                format!(
                    "{} = {}",
                    ty(&p["lhs"])?,
                    match k {
                        "type" => ty(rhs)?,
                        "constant" => string(&rhs["expr"])?.into(),
                        _ => return Err(format!("unsupported where equality {k}")),
                    }
                )
            }
            _ => return Err(format!("unsupported where predicate {k}")),
        });
    }
    Ok(if parts.is_empty() {
        String::new()
    } else {
        format!(" where {}", parts.join(", "))
    })
}
fn header(v: &Value) -> Result<String> {
    let mut h = String::new();
    for (key, label) in [
        ("is_const", "const "),
        ("is_async", "async "),
        ("is_unsafe", "unsafe "),
    ] {
        if v[key] == true {
            h.push_str(label);
        }
    }
    if v["abi"] != "Rust" {
        let abi = if let Some(s) = v["abi"].as_str() {
            s.to_owned()
        } else {
            let (k, v) = tagged(&v["abi"])?;
            format!("{k}{}", if v["unwind"] == true { "-unwind" } else { "" })
        };
        h.push_str(&format!("extern \"{abi}\" "));
    }
    Ok(h)
}
fn output(v: &Value) -> Result<String> {
    if v.is_null() {
        Ok(String::new())
    } else {
        Ok(format!(" -> {}", ty(v)?))
    }
}
fn function_sig(v: &Value, names: bool) -> Result<String> {
    let mut parts = Vec::new();
    for pair in array(&v["inputs"])? {
        let pair = array(pair)?;
        if pair.len() != 2 {
            return Err("invalid function argument pair".into());
        }
        let name = string(&pair[0])?;
        let t = ty(&pair[1])?;
        let arg = if names {
            if name == "self" {
                match t.as_str() {
                    "Self" => "self".into(),
                    "&Self" => "&self".into(),
                    "&mut Self" => "&mut self".into(),
                    _ => format!("self: {t}"),
                }
            } else {
                format!("{name}: {t}")
            }
        } else {
            t
        };
        parts.push(arg);
    }
    if v["is_c_variadic"] == true {
        parts.push("...".into());
    }
    Ok(format!("({}){}", parts.join(", "), output(&v["output"])?))
}

pub fn item(item: &Value) -> Result<String> {
    let name = item["name"].as_str().unwrap_or("");
    let (kind, v) = tagged(&item["inner"])?;
    Ok(match kind {
        "function" => format!(
            "{}fn {name}{}{}{}",
            header(&v["header"])?,
            generics(&v["generics"])?,
            function_sig(&v["sig"], true)?,
            where_clause(&v["generics"])?
        ),
        "struct_field" => format!("{name}: {}", ty(v)?),
        "struct" | "enum" | "union" => format!(
            "{kind} {name}{}{}",
            generics(&v["generics"])?,
            where_clause(&v["generics"])?
        ),
        "trait" => {
            let bs = bounds(&v["bounds"])?;
            format!(
                "{}{}trait {name}{}{}{}",
                if v["is_unsafe"] == true {
                    "unsafe "
                } else {
                    ""
                },
                if v["is_auto"] == true { "auto " } else { "" },
                generics(&v["generics"])?,
                if bs.is_empty() {
                    String::new()
                } else {
                    format!(": {bs}")
                },
                where_clause(&v["generics"])?
            )
        }
        "type_alias" => format!(
            "type {name}{} = {}{}",
            generics(&v["generics"])?,
            ty(&v["type"])?,
            where_clause(&v["generics"])?
        ),
        "assoc_type" => {
            let bs = bounds(&v["bounds"])?;
            format!(
                "type {name}{}{}{}{}",
                generics(&v["generics"])?,
                if bs.is_empty() {
                    String::new()
                } else {
                    format!(": {bs}")
                },
                if v["type"].is_null() {
                    String::new()
                } else {
                    format!(" = {}", ty(&v["type"])?)
                },
                where_clause(&v["generics"])?
            )
        }
        "assoc_const" => format!(
            "const {name}: {}{}",
            ty(&v["type"])?,
            match v["value"].as_str() {
                Some("_") | None => String::new(),
                Some(x) => format!(" = {x}"),
            }
        ),
        "constant" => format!(
            "const {name}: {} = {}",
            ty(&v["type"])?,
            string(&v["const"]["expr"])?
        ),
        "static" => format!(
            "static {}{name}: {}",
            if v["is_mutable"] == true { "mut " } else { "" },
            ty(&v["type"])?
        ),
        "macro" => string(v)?.to_owned(),
        "module" => format!("mod {name}"),
        "use" => format!(
            "pub use {} as {}",
            string(&v["source"])?,
            string(&v["name"])?
        ),
        _ => return Err(format!("unsupported declaration {kind} for {name}")),
    })
}
