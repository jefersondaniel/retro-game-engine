//! Where an export is written, and how it replaces the previous one.
//!
//! An export is built whole in a sibling staging folder, `<out>.rge-staging`,
//! and only moves to `<out>` once every step has succeeded: the old export is
//! removed and the staging folder renamed (the same parent folder, so the
//! same filesystem). A failed build leaves the previous export as it was,
//! and the next run clears the staging folder it left.
//!
//! Neither folder is ever removed unless it is empty or holds
//! [`EXPORT_MARKER`], which staging gets before anything else, so `--out`
//! cannot wipe unrelated files. Neither may overlap a folder the export
//! copies from (asset folders, the `app://` folder, the page's `web/`).
//! `web.rs` decides what goes in an export; this module only places it.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

/// Marks a folder as an export (or its staging) that this tool may replace.
pub(crate) const EXPORT_MARKER: &str = ".rge-web-export";
/// Appended to the export folder's name for the staging folder.
const STAGING_SUFFIX: &str = ".rge-staging";

/// The export folder and its staging sibling, both absolute, under a
/// canonical parent.
#[derive(Debug, Clone)]
pub(crate) struct ExportDir {
    pub(crate) out: PathBuf,
    pub(crate) staging: PathBuf,
}

impl ExportDir {
    /// Resolves `out`, creating its parent, and refuses it before anything is
    /// built when it holds unrelated files or overlaps one of `sources`.
    pub(crate) fn new(out: &Path, sources: &[&Path]) -> Result<Self> {
        let absolute =
            std::path::absolute(out).with_context(|| format!("resolving {}", out.display()))?;
        let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
            bail!(
                "{} cannot be an export folder; name a folder",
                out.display()
            );
        };
        if name == ".." {
            bail!(
                "{} cannot be an export folder; name a folder",
                out.display()
            );
        }
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        let parent = parent
            .canonicalize()
            .with_context(|| format!("reading {}", parent.display()))?;
        let mut staging_name = name.to_os_string();
        staging_name.push(STAGING_SUFFIX);
        let places = Self {
            out: parent.join(name),
            staging: parent.join(staging_name),
        };
        for source in sources {
            let Ok(source) = source.canonicalize() else {
                continue;
            };
            for place in [&places.out, &places.staging] {
                if place.starts_with(&source) || source.starts_with(place) {
                    bail!(
                        "the export folder {} overlaps {}, which it copies from; choose another --out",
                        place.display(),
                        source.display()
                    );
                }
            }
        }
        ensure_replaceable(&places.out)?;
        ensure_replaceable(&places.staging)?;
        Ok(places)
    }

    /// Canonical folders a copy must never descend into.
    pub(crate) fn avoid(&self) -> Vec<PathBuf> {
        vec![self.out.clone(), self.staging.clone()]
    }

    /// Builds the export with `build` in the staging folder, then puts it in
    /// place of the old one. On failure the old export is untouched.
    pub(crate) fn replace_with(&self, build: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        clear(&self.staging)?;
        fs::create_dir_all(&self.staging)
            .with_context(|| format!("creating {}", self.staging.display()))?;
        fs::write(self.staging.join(EXPORT_MARKER), "")
            .with_context(|| format!("writing {}", self.staging.display()))?;
        if let Err(error) = build(&self.staging) {
            // Tidy, but not required: the next run clears it anyway.
            let _ = fs::remove_dir_all(&self.staging);
            return Err(error);
        }
        clear(&self.out)?;
        fs::rename(&self.staging, &self.out).with_context(|| {
            format!(
                "moving {} to {}",
                self.staging.display(),
                self.out.display()
            )
        })
    }
}

/// Refuses a folder that holds files but no [`EXPORT_MARKER`].
fn ensure_replaceable(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    if !dir.is_dir() {
        bail!("{} is a file, not an export folder", dir.display());
    }
    let empty = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .next()
        .is_none();
    if !empty && !dir.join(EXPORT_MARKER).is_file() {
        bail!(
            "{} already holds files that are not a web export; choose an empty or new --out",
            dir.display()
        );
    }
    Ok(())
}

/// Removes `dir` when it exists, after checking it may be removed.
fn clear(dir: &Path) -> Result<()> {
    ensure_replaceable(dir)?;
    if dir.exists() {
        fs::remove_dir_all(dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn export(places: &ExportDir, file: &str) -> Result<()> {
        places.replace_with(|staging| {
            fs::write(staging.join(file), file)?;
            Ok(())
        })
    }

    #[test]
    fn a_failed_build_keeps_the_previous_export_and_a_retry_works() {
        let dir = TestDir::new("export-replace");
        let places = ExportDir::new(&dir.path().join("out"), &[]).unwrap();
        export(&places, "first.js").unwrap();
        assert!(places.out.join("first.js").is_file());
        assert!(places.out.join(EXPORT_MARKER).is_file());
        assert!(!places.staging.exists());

        let error = places
            .replace_with(|staging| {
                fs::write(staging.join("half.js"), "")?;
                bail!("wasm-bindgen failed")
            })
            .unwrap_err();
        assert!(error.to_string().contains("wasm-bindgen"));
        assert!(places.out.join("first.js").is_file());
        assert!(!places.out.join("half.js").exists());

        // A staging folder a killed run left behind is cleared too.
        fs::create_dir_all(&places.staging).unwrap();
        fs::write(places.staging.join(EXPORT_MARKER), "").unwrap();
        fs::write(places.staging.join("half.js"), "").unwrap();
        let places = ExportDir::new(&dir.path().join("out"), &[]).unwrap();
        export(&places, "second.js").unwrap();
        assert!(places.out.join("second.js").is_file());
        assert!(!places.out.join("first.js").exists());
        assert!(!places.out.join("half.js").exists());
    }

    #[test]
    fn unrelated_folders_are_never_replaced() {
        let dir = TestDir::new("export-unrelated");
        let notes = dir.write("notes/todo.txt", b"keep me");
        let error = ExportDir::new(&dir.path().join("notes"), &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a web export"), "{error}");
        dir.write("out.rge-staging/mine.txt", b"keep me too");
        let error = ExportDir::new(&dir.path().join("out"), &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a web export"), "{error}");
        assert!(notes.exists());
        // An empty folder is fine.
        fs::create_dir_all(dir.path().join("empty")).unwrap();
        assert!(ExportDir::new(&dir.path().join("empty"), &[]).is_ok());
    }

    #[test]
    fn an_export_may_not_overlap_its_sources() {
        let dir = TestDir::new("export-overlap");
        let web = dir.path().join("web");
        fs::create_dir_all(&web).unwrap();
        for out in [web.join("dist"), dir.path().to_path_buf()] {
            let error = ExportDir::new(&out, &[&web]).unwrap_err().to_string();
            assert!(error.contains("overlaps"), "{error}");
        }
        assert!(!web.join("dist").exists());
        assert!(ExportDir::new(&dir.path().join("out"), &[&web]).is_ok());
    }
}
