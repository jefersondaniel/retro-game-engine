//! Docs-only compiler extraction, exact-input cache and static provenance binding.
//!
//! Cargo subprocesses are sequential and always limited to two jobs. Cache stamps
//! contain exact input bytes, avoiding timestamp-only invalidation or stale prose
//! checks. Generated source links receive a revision only in ignored site output.
use super::{json, safe_relative, Result};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

/// The core crate's package, documented first.
const CORE_PACKAGE: &str = "rge-core";
/// The facade's package, documented with each configuration's features.
const FACADE_PACKAGE: &str = "rge-engine";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schema_version: u32,
    toolchain: String,
    rustdoc_format: u32,
    configurations: Vec<Configuration>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    name: String,
    target: String,
    features: String,
    output: String,
}

fn inputs(root: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = vec![
        PathBuf::from("Cargo.toml"),
        PathBuf::from("Cargo.lock"),
        PathBuf::from("docs/reference/extraction.json"),
    ];
    fn visit(root: &Path, path: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(root.join(path)).map_err(|e| e.to_string())? {
            let path = path.join(entry.map_err(|e| e.to_string())?.file_name());
            if root.join(&path).is_dir() {
                visit(root, &path, out)?;
            } else if path.extension().is_some_and(|e| e == "rs")
                || path.file_name().is_some_and(|f| f == "Cargo.toml")
            {
                out.push(path);
            }
        }
        Ok(())
    }
    visit(root, Path::new("crates"), &mut paths)?;
    visit(
        root,
        Path::new("tools/docs-generator/src/reference"),
        &mut paths,
    )?;
    visit(
        root,
        Path::new("tools/docs-generator/tests/fixtures"),
        &mut paths,
    )?;
    paths.sort();
    Ok(paths)
}
fn config(root: &Path) -> Result<Config> {
    let c: Config =
        serde_json::from_value(json::read(&root.join("docs/reference/extraction.json"))?)
            .map_err(|e| e.to_string())?;
    if c.schema_version != 1 || c.rustdoc_format != 61 || c.toolchain != "nightly-2026-09-01" {
        return Err(
            "unsupported extraction pin/schema; expected nightly-2026-09-01 schema 61".into(),
        );
    }
    Ok(c)
}
fn fingerprint(root: &Path, c: &Config) -> Result<Vec<u8>> {
    let mut bytes = format!("{} schema {}\n", c.toolchain, c.rustdoc_format).into_bytes();
    for p in inputs(root)? {
        let data = fs::read(root.join(&p)).map_err(|e| format!("{}: {e}", p.display()))?;
        bytes.extend(format!("{}:{}\n", p.display(), data.len()).as_bytes());
        bytes.extend(data);
    }
    Ok(bytes)
}
fn stamp(root: &Path) -> PathBuf {
    root.join("target/reference-inputs.stamp")
}

pub fn validate_cache(root: &Path) -> Result<()> {
    let c = config(root)?;
    if fs::read(stamp(root)).ok().as_deref() != Some(fingerprint(root, &c)?.as_slice()) {
        return Err("compiler reference inventory is missing or stale; run CARGO_BUILD_JOBS=2 ./scripts/extract_reference.sh".into());
    }
    Ok(())
}
pub fn extract(root: &Path) -> Result<()> {
    let start = Instant::now();
    let c = config(root)?;
    let fingerprint = fingerprint(root, &c)?;
    let exists = c.configurations.iter().all(|cfg| {
        ["engine_core.json", "engine.json"]
            .iter()
            .all(|file| root.join(&cfg.output).join(file).is_file())
    });
    if exists
        && root
            .join("target/reference-fixture/reference_fixture.json")
            .is_file()
        && fs::read(stamp(root)).ok().as_deref() == Some(fingerprint.as_slice())
    {
        println!(
            "reference extraction cache reused ({:.2}s)",
            start.elapsed().as_secs_f64()
        );
        return Ok(());
    }
    // Remove the stamp before a fallible extraction so partial outputs are never valid.
    match fs::remove_file(stamp(root)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    for cfg in &c.configurations {
        safe_relative(&cfg.output)?;
        let output = Path::new(&cfg.output);
        let target_dir = if cfg.target.is_empty() {
            output.parent()
        } else {
            output.parent().and_then(Path::parent)
        }
        .ok_or("invalid compiler output directory")?;
        // Package names: the libraries, and so rustdoc's JSON files, keep
        // the names `engine_core` and `engine` (ADR 0102).
        for package in [CORE_PACKAGE, FACADE_PACKAGE] {
            let mut command = Command::new("cargo");
            command
                .current_dir(root)
                .env("CARGO_BUILD_JOBS", "2")
                .env("CARGO_TARGET_DIR", target_dir)
                .arg(format!("+{}", c.toolchain))
                .args(["rustdoc", "--locked", "-p", package, "--lib"]);
            if !cfg.target.is_empty() {
                command.args(["--target", &cfg.target]);
            }
            if package == FACADE_PACKAGE && !cfg.features.is_empty() {
                command.args(["--features", &cfg.features]);
            }
            command.args([
                "--",
                "-Z",
                "unstable-options",
                "--output-format",
                "json",
                "--document-hidden-items",
            ]);
            println!("extracting {package} ({})", cfg.name);
            if !command
                .status()
                .map_err(|e| format!("cannot run pinned Cargo: {e}"))?
                .success()
            {
                return Err(format!("reference extraction failed: install rustup toolchain {} and target {}; rerun scripts/extract_reference.sh",c.toolchain,cfg.target));
            }
        }
    }
    let fixture = Command::new("rustdoc")
        .current_dir(root)
        .arg(format!("+{}", c.toolchain))
        .args([
            "--edition",
            "2021",
            "--crate-name",
            "reference_fixture",
            "tools/docs-generator/tests/fixtures/reference.rs",
            "-Z",
            "unstable-options",
            "--output-format",
            "json",
            "--document-hidden-items",
            "-o",
            "target/reference-fixture",
        ])
        .status()
        .map_err(|e| e.to_string())?;
    if !fixture.success() {
        return Err("compiler reference fixture extraction failed".into());
    }
    // Confirm the imported schema before committing the cache stamp.
    for cfg in &c.configurations {
        for file in ["engine_core.json", "engine.json"] {
            super::inventory::CompilerDoc::new(json::read(&root.join(&cfg.output).join(file))?)?;
        }
    }
    fs::write(stamp(root), fingerprint).map_err(|e| e.to_string())?;
    println!(
        "reference extraction completed ({:.2}s)",
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

pub fn stage(root: &Path) -> Result<()> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|e| e.to_string())?;
    let revision = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
    let revision = revision.trim();
    if !output.status.success()
        || revision.len() != 40
        || !revision.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err("cannot bind source links to Git revision".into());
    }
    fn visit(path: &Path, revision: &str, count: &mut usize) -> Result<()> {
        for entry in fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                visit(&path, revision, count)?;
            } else if path.extension().is_some_and(|e| e == "html") {
                let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                if path
                    .components()
                    .any(|component| component.as_os_str() == "reference")
                    && text.len() > 2 * 1024 * 1024
                {
                    return Err(format!(
                        "{} exceeds 2 MiB rendered reference page budget",
                        path.display()
                    ));
                }
                if text.contains("__SOURCE_REVISION__") {
                    fs::write(&path, text.replace("__SOURCE_REVISION__", revision))
                        .map_err(|e| e.to_string())?;
                    *count += 1;
                }
            }
        }
        Ok(())
    }
    let mut count = 0;
    visit(&root.join("docs/public"), revision, &mut count)?;
    println!("bound reference source links in {count} pages to {revision}");
    Ok(())
}
