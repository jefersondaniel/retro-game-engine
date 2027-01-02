//! Focused schema and authoring regressions without invoking a compiler or GPU.
use super::*;
use serde_json::json;
#[test]
fn rejects_duplicate_keys() {
    assert!(json::parse(r#"{"exports":{"Type":1,"Type":2}}"#)
        .unwrap_err()
        .contains("duplicate"));
}
#[test]
fn refuses_unknown_compiler_schema() {
    assert!(inventory::CompilerDoc::new(json!({"format_version":62})).is_err());
}
#[test]
fn fields_and_methods_have_distinct_anchors() {
    assert_ne!(
        content::anchor("engine::Params::volume"),
        content::anchor("engine::Params::field::volume")
    );
}
#[test]
fn unknown_type_never_renders_as_placeholder() {
    assert!(signature::ty(&json!({"future_type":{}})).is_err());
}
#[test]
fn preserves_generic_associated_constraints() {
    let value = json!({"impl_trait":[{"trait_bound":{"trait":{"path":"IntoIterator","args":{"angle_bracketed":{"args":[],"constraints":[{"name":"Item","args":null,"binding":{"equality":{"type":{"primitive":"u8"}}}}]}}},"generic_params":[],"modifier":"none"}}]});
    assert_eq!(
        signature::ty(&value).unwrap(),
        "impl IntoIterator<Item = u8>"
    );
}

struct TestRoot(std::path::PathBuf);
impl TestRoot {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "reference-tests-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(path.join("docs/reference")).unwrap();
        std::fs::create_dir_all(path.join("docs/snippets")).unwrap();
        std::fs::write(path.join("docs/snippets/manifest.json"), "[]").unwrap();
        Self(path)
    }
    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.0.join(path), text).unwrap();
    }
}
impl Drop for TestRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn one_construct() -> inventory::Inventory {
    let c = inventory::Construct {
        hidden: false,
        symbol: "engine::Thing".into(),
        kind: "struct".into(),
        signature: "struct Thing".into(),
        docs: String::new(),
        source: None,
        dependency: false,
        members: vec![inventory::Member {
            hidden: false,
            impl_context: None,
            symbol: "engine::Thing::value".into(),
            kind: "function".into(),
            signature: "fn value(&self) -> u8".into(),
            docs: "Read the current value without changing the object.".into(),
            source: None,
            links: BTreeMap::new(),
        }],
        trait_impls: Vec::new(),
        trait_symbols: BTreeMap::new(),
        compiler_trait_exclusions: BTreeMap::new(),
        aliases: Vec::new(),
        availability: vec!["native".into()],
    };
    inventory::Inventory {
        schema_version: 1,
        rustdoc_format: 61,
        constructs: BTreeMap::from([(c.symbol.clone(), c)]),
    }
}
fn author(root: &TestRoot, extra: serde_json::Value) {
    let mut catalog = json!({"schema_version":1,"exports":{"engine::Thing":{"audience":"game","page":"thing","family":"Values"}}});
    for (key, value) in extra.as_object().unwrap() {
        catalog[key] = value.clone();
    }
    root.write("docs/reference/catalog.json", &catalog.to_string());
    root.write("docs/reference/thing.md","+++\ntitle = \"Thing\"\n+++\n\nThing stores a value for later inspection.\n\n<!-- API: engine::Thing -->\n");
}
#[test]
fn rejects_stale_member_and_owner_mappings() {
    let root = TestRoot::new();
    author(
        &root,
        json!({"member_docs":{"engine::Thing::removed":"Old operation."}}),
    );
    assert!(content::render(&root.0, &one_construct())
        .unwrap_err()
        .contains("unknown member documentation"));
    author(
        &root,
        json!({"exports":{"engine::Thing":{"audience":"game","page":"thing","family":"Values","owner_operations":["engine::Thing::removed"]}}}),
    );
    assert!(content::render(&root.0, &one_construct())
        .unwrap_err()
        .contains("unknown owner operation"));
}
#[test]
fn rejects_unknown_keys_and_missing_member_explanations() {
    let root = TestRoot::new();
    author(&root, json!({"member_doc":{}}));
    assert!(content::render(&root.0, &one_construct())
        .unwrap_err()
        .contains("unknown field"));
    author(&root, json!({}));
    let mut inv = one_construct();
    inv.constructs.get_mut("engine::Thing").unwrap().members[0]
        .docs
        .clear();
    assert!(content::render(&root.0, &inv)
        .unwrap_err()
        .contains("missing member explanation"));
}
#[test]
fn templates_require_purpose_and_exactly_one_api_marker() {
    let root = TestRoot::new();
    author(&root, json!({}));
    root.write(
        "docs/reference/thing.md",
        "+++\ntitle = \"Thing\"\n+++\n\n<!-- API: engine::Thing -->\n",
    );
    assert!(content::render(&root.0, &one_construct())
        .unwrap_err()
        .contains("introductory purpose"));
    author(&root, json!({}));
    let p = root.0.join("docs/reference/thing.md");
    let mut text = std::fs::read_to_string(&p).unwrap();
    text.push_str("<!-- API: engine::Thing -->");
    std::fs::write(p, text).unwrap();
    assert!(content::render(&root.0, &one_construct())
        .unwrap_err()
        .contains("exactly one"));
}
#[test]
fn generation_is_repeatable_preserves_intro_and_check_detects_stale_output() {
    let root = TestRoot::new();
    author(&root, json!({}));
    let inv = one_construct();
    let first = content::render(&root.0, &inv).unwrap();
    assert_eq!(first, content::render(&root.0, &inv).unwrap());
    let page = first.iter().find(|p| p.path.ends_with("thing.md")).unwrap();
    assert!(
        page.contents.find("Thing stores a value").unwrap()
            < page.contents.find("## API:").unwrap()
    );
    crate::fs_ops::write_outputs(&root.0, &first).unwrap();
    let modified = page
        .contents
        .replace("Read the current value", "Outdated words");
    std::fs::write(root.0.join(&page.path), &modified).unwrap();
    assert!(crate::fs_ops::check_outputs(&root.0, &first)
        .unwrap_err()
        .contains("stale"));
    assert_eq!(
        std::fs::read_to_string(root.0.join(&page.path)).unwrap(),
        modified
    );
}
#[test]
fn orphan_cleanup_preserves_authored_pages_and_removes_deleted_reference() {
    let root = TestRoot::new();
    author(&root, json!({}));
    let outputs = content::render(&root.0, &one_construct()).unwrap();
    crate::fs_ops::write_outputs(&root.0, &outputs).unwrap();
    std::fs::write(
        root.0.join("docs/content/reference/authored.md"),
        "Handwritten page",
    )
    .unwrap();
    assert!(crate::fs_ops::check_outputs(&root.0, &[])
        .unwrap_err()
        .contains("orphan"));
    crate::fs_ops::write_outputs(&root.0, &[]).unwrap();
    assert!(!root.0.join("docs/content/reference/thing.md").exists());
    assert!(root.0.join("docs/content/reference/authored.md").exists());
    assert!(root.0.join("docs/reference/thing.md").exists());
}
#[test]
fn duplicate_and_missing_snippet_mappings_fail() {
    let root = TestRoot::new();
    root.write(
        "docs/reference/thing.md",
        "<!-- BEGIN COMPILED: one -->\n<!-- END COMPILED: one -->",
    );
    root.write(
        "docs/snippets/sample.rs",
        "// ANCHOR: one\nfn example() {}\n// ANCHOR_END: one\n",
    );
    let entry = json!({"page":"docs/reference/thing.md","source":"docs/snippets/sample.rs","anchor":"one","block":"one"});
    root.write(
        "docs/snippets/manifest.json",
        &json!([entry, entry]).to_string(),
    );
    assert!(snippet_outputs(&root.0).unwrap_err().contains("duplicate"));
    root.write("docs/snippets/manifest.json",r#"[{"page":"docs/reference/thing.md","source":"docs/snippets/sample.rs","anchor":"missing","block":"one"}]"#);
    assert!(snippet_outputs(&root.0)
        .unwrap_err()
        .contains("missing snippet anchor"));
}

#[test]
fn rejects_unmapped_page_and_empty_source() {
    let root = TestRoot::new();
    root.write(
        "docs/reference/thing.md",
        "<!-- BEGIN COMPILED: one -->\n<!-- END COMPILED: one -->",
    );
    assert!(snippet_outputs(&root.0).unwrap_err().contains("unmapped"));

    let entry = json!({"page":"docs/reference/thing.md","source":"docs/snippets/sample.rs","anchor":"one","block":"one"});
    root.write("docs/snippets/manifest.json", &json!([entry]).to_string());
    root.write(
        "docs/snippets/sample.rs",
        "// ANCHOR: one\n  \n// ANCHOR_END: one",
    );
    assert!(snippet_outputs(&root.0).unwrap_err().contains("empty"));
}

#[test]
fn synthetic_impl_trait_params_are_not_explicit_generics() {
    let params = json!([
        {"name":"T","kind":{"type":{"bounds":[],"default":null,"is_synthetic":false}}},
        {"name":"impl Into<String>","kind":{"type":{"bounds":[],"default":null,"is_synthetic":true}}}
    ]);
    assert_eq!(signature::params(&params).unwrap(), "<T>");
    assert_eq!(signature::ty(&json!({"impl_trait":[{"trait_bound":{"trait":{"path":"Into","args":{"angle_bracketed":{"args":[{"type":{"resolved_path":{"path":"String","args":null}}}],"constraints":[]}}},"generic_params":[],"modifier":"none"}}]})).unwrap(),"impl Into<String>");
}

#[test]
fn anchors_preserve_case_for_variant_constructor_and_type_function_pairs() {
    for (left, right) in [
        ("engine::AssetPath::Relative", "engine::AssetPath::relative"),
        ("engine::ImageData::Rgba8", "engine::ImageData::rgba8"),
        ("engine::Vec2", "engine::vec2"),
    ] {
        assert_ne!(content::anchor(left), content::anchor(right));
    }
}

#[test]
fn blanket_impl_retains_generic_self_type_for_its_bounds() {
    let mut body = json!({"for":{"resolved_path":{"path":"engine::Sound","args":null}},"blanket_impl":{"generic":"T"}});
    assert_eq!(signature::impl_target(&body).unwrap(), "T");
    body["blanket_impl"] = serde_json::Value::Null;
    assert_eq!(signature::impl_target(&body).unwrap(), "engine::Sound");
}
