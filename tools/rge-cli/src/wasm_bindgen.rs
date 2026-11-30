//! The `wasm-bindgen` executable a web export runs, and its version check
//! (ADR 0103).
//!
//! wasm-bindgen's executable and the `wasm-bindgen` crate the game links must
//! be the same version, or the glue it writes does not fit the module. The
//! game's own lockfile chooses the crate's version, so [`required_version`]
//! reads it from `cargo metadata --filter-platform wasm32-unknown-unknown`
//! for the selected package, before anything compiles. [`find`] then runs
//! `--wasm-bindgen PATH`, else `wasm-bindgen` from the `PATH`, and accepts it
//! only at exactly that version. Nothing is downloaded or installed: on a
//! mismatch the error prints the `cargo install` line to run.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use cargo_metadata::{CargoOpt, DependencyKind, Metadata, MetadataCommand, PackageId};

use crate::project::Project;

/// The crate whose version the executable must match.
const CRATE: &str = "wasm-bindgen";
/// The executable's name on the `PATH`.
const EXECUTABLE: &str = "wasm-bindgen";
/// The browser target.
pub(crate) const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// The version of `wasm-bindgen` the selected game links for the web, with
/// the same `features` the build enables: a game can make the engine an
/// optional dependency that a feature turns on.
pub(crate) fn required_version(project: &Project, features: &[String]) -> Result<String> {
    let mut command = MetadataCommand::new();
    command
        .manifest_path(&project.manifest_path)
        .other_options(vec![
            "--filter-platform".to_string(),
            WASM_TARGET.to_string(),
        ]);
    if !features.is_empty() {
        command.features(CargoOpt::SomeFeatures(features.to_vec()));
    }
    let metadata = command
        .exec()
        .context("running `cargo metadata` to find the game's wasm-bindgen version")?;
    let versions = linked_versions(&metadata, &project.id, CRATE);
    match versions.len() {
        1 => Ok(versions.into_iter().next().expect("one version")),
        0 => bail!(
            "{} does not depend on {CRATE} for {WASM_TARGET}; a web build needs rge-engine as a dependency (enabled by --features, if it is optional)",
            project.name
        ),
        _ => bail!(
            "{} links several {CRATE} versions ({}); keep one in its Cargo.lock",
            project.name,
            versions.into_iter().collect::<Vec<_>>().join(", ")
        ),
    }
}

/// The versions of `crate_name` that `root` reaches through normal
/// dependencies in `metadata`'s resolve.
fn linked_versions(metadata: &Metadata, root: &PackageId, crate_name: &str) -> BTreeSet<String> {
    let Some(resolve) = &metadata.resolve else {
        return BTreeSet::new();
    };
    let nodes: HashMap<&PackageId, _> = resolve.nodes.iter().map(|node| (&node.id, node)).collect();
    let mut seen: HashSet<&PackageId> = HashSet::new();
    let mut pending = vec![root];
    let mut versions = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        let package = &metadata[id];
        if package.name.as_str() == crate_name {
            versions.insert(package.version.to_string());
        }
        let Some(node) = nodes.get(id) else {
            continue;
        };
        for dependency in &node.deps {
            let normal = dependency
                .dep_kinds
                .iter()
                .any(|kind| kind.kind == DependencyKind::Normal);
            if normal {
                pending.push(&dependency.pkg);
            }
        }
    }
    versions
}

/// The executable to run: `explicit` (`--wasm-bindgen`), else `wasm-bindgen`
/// on the `PATH`, checked to be version `required`.
pub(crate) fn find(explicit: Option<&Path>, required: &str) -> Result<PathBuf> {
    let executable = explicit
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(EXECUTABLE));
    let found = Command::new(&executable)
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| parse_version(&String::from_utf8_lossy(&output.stdout)));
    check(&executable, found.as_deref(), required)?;
    Ok(executable)
}

/// The version in `wasm-bindgen --version` output (`wasm-bindgen 0.2.122`,
/// sometimes followed by a commit).
pub(crate) fn parse_version(output: &str) -> Option<String> {
    let mut words = output.split_whitespace();
    (words.next()? == EXECUTABLE).then_some(())?;
    words.next().map(str::to_string)
}

/// Accepts `found` only when it equals `required`; the error names both and
/// the command that installs the right one.
pub(crate) fn check(executable: &Path, found: Option<&str>, required: &str) -> Result<()> {
    // A bare version is an exact one for `cargo install`, and needs no
    // quoting in any shell (zsh expands an unquoted `=x`, cmd keeps quotes).
    let install = format!("cargo install wasm-bindgen-cli --version {required} --locked");
    match found {
        Some(version) if version == required => Ok(()),
        Some(version) => bail!(
            "{} is version {version}, but the game links wasm-bindgen {required}; they must match exactly.\n\
             Install the matching one with:\n    {install}\n\
             or pass --wasm-bindgen PATH to one of that version.",
            executable.display()
        ),
        None => bail!(
            "no working {} was found; the game links wasm-bindgen {required}.\n\
             Install it with:\n    {install}\n\
             or pass --wasm-bindgen PATH to one of that version.",
            executable.display()
        ),
    }
}

/// Runs wasm-bindgen for the browser: `--target web`, the glue named
/// `<out_name>.js` in `out_dir` with its wasm and its `snippets/`.
pub(crate) fn generate(
    executable: &Path,
    wasm: &Path,
    out_dir: &Path,
    out_name: &str,
) -> Result<()> {
    eprintln!(
        "+ {} --target web --out-dir {} --out-name {out_name} {}",
        executable.display(),
        out_dir.display(),
        wasm.display()
    );
    let status = Command::new(executable)
        .args(["--target", "web", "--out-name", out_name, "--out-dir"])
        .arg(out_dir)
        .arg(wasm)
        .status()
        .with_context(|| format!("starting {}", executable.display()))?;
    if !status.success() {
        bail!("wasm-bindgen failed ({status})");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_from_the_executables_output() {
        assert_eq!(
            parse_version("wasm-bindgen 0.2.122\n").as_deref(),
            Some("0.2.122")
        );
        assert_eq!(
            parse_version("wasm-bindgen 0.2.100 (abc1234)").as_deref(),
            Some("0.2.100")
        );
        assert_eq!(parse_version("something-else 1.0"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn only_the_exact_version_is_accepted() {
        let executable = Path::new("wasm-bindgen");
        assert!(check(executable, Some("0.2.122"), "0.2.122").is_ok());
        let error = check(executable, Some("0.2.121"), "0.2.122")
            .unwrap_err()
            .to_string();
        assert!(error.contains("version 0.2.121"), "{error}");
        assert!(error.contains("links wasm-bindgen 0.2.122"), "{error}");
        assert!(
            error.contains("cargo install wasm-bindgen-cli --version 0.2.122 --locked"),
            "{error}"
        );
        let error = check(executable, None, "0.2.122").unwrap_err().to_string();
        assert!(error.contains("no working wasm-bindgen"), "{error}");
        assert!(error.contains("--version 0.2.122 "), "{error}");
    }

    #[test]
    fn a_missing_executable_reports_the_install_line() {
        let missing = Path::new("/nonexistent/rge-cli-test/wasm-bindgen");
        let error = find(Some(missing), "0.2.122").unwrap_err().to_string();
        assert!(error.contains("--version 0.2.122 "), "{error}");
    }
}
