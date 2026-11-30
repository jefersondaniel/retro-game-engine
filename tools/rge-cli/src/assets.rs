//! Copying a game's asset directories into a bundle (ADR 0103).
//!
//! [`stage`] copies each [`AssetDir`] to the same content-root-relative path
//! under a bundle root, so a path the game loads (`assets/player.png`) names
//! the same file in the bundle as in the content root. The web export uses it
//! today; the Android and iOS packagers bundle the same way. Which
//! directories to copy is decided in `project.rs`; the listing written over
//! the result is `asset_index.rs`.
//!
//! Hidden files and folders are left out of assets, as the index leaves them
//! out; a web page's own folder keeps them (`.well-known/`, `.nojekyll`), so
//! the caller chooses with [`Hidden`]. Symbolic links are copied as what they
//! point at. A link back to a folder being copied is an error, not an endless
//! copy, and a link into the bundle being written is skipped.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::project::AssetDir;

/// Whether names starting with `.` are copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hidden {
    Skip,
    Keep,
}

/// How [`copy_tree`] copies.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CopyPolicy<'a> {
    pub(crate) hidden: Hidden,
    /// Canonical folders never descended into: the bundle being written.
    pub(crate) avoid: &'a [PathBuf],
}

/// Copies `dirs` under `bundle_root`, keeping their relative paths and
/// leaving hidden files out.
pub(crate) fn stage(dirs: &[AssetDir], bundle_root: &Path, avoid: &[PathBuf]) -> Result<()> {
    let policy = CopyPolicy {
        hidden: Hidden::Skip,
        avoid,
    };
    for dir in dirs {
        copy_tree(&dir.source, &bundle_root.join(&dir.relative), policy)?;
    }
    Ok(())
}

/// Copies the contents of `source` into `destination`, creating it.
pub(crate) fn copy_tree(source: &Path, destination: &Path, policy: CopyPolicy<'_>) -> Result<()> {
    copy_dir(source, destination, policy, &mut Vec::new())
}

/// `ancestors` holds the canonical folders being copied above this one, so
/// a link back to one of them is found.
fn copy_dir(
    source: &Path,
    destination: &Path,
    policy: CopyPolicy<'_>,
    ancestors: &mut Vec<PathBuf>,
) -> Result<()> {
    let canonical =
        dunce::canonicalize(source).with_context(|| format!("reading {}", source.display()))?;
    if ancestors.contains(&canonical) {
        bail!(
            "{} links back to {}, a folder it is inside; remove the link",
            source.display(),
            canonical.display()
        );
    }
    if policy
        .avoid
        .iter()
        .any(|avoid| canonical.starts_with(avoid))
    {
        eprintln!(
            "warning: skipping {}: it leads into the bundle being written",
            source.display()
        );
        return Ok(());
    }
    fs::create_dir_all(destination)
        .with_context(|| format!("creating {}", destination.display()))?;
    ancestors.push(canonical);
    let listing = fs::read_dir(source).with_context(|| format!("listing {}", source.display()))?;
    for item in listing {
        let item = item.with_context(|| format!("listing {}", source.display()))?;
        if policy.hidden == Hidden::Skip && item.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let from = item.path();
        let to = destination.join(item.file_name());
        let metadata =
            fs::metadata(&from).with_context(|| format!("reading {}", from.display()))?;
        if metadata.is_dir() {
            copy_dir(&from, &to, policy, ancestors)?;
        } else if metadata.is_file() {
            fs::copy(&from, &to)
                .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
        }
    }
    ancestors.pop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset_index;
    use crate::project::asset_dirs_under;
    use crate::test_dir::TestDir;

    #[test]
    fn staged_assets_keep_their_paths_and_only_they_are_indexed() {
        let content = TestDir::new("stage-content");
        content.write("examples/assets/hero.png", b"hero-bytes");
        content.write("examples/assets/.cache/skip", b"x");
        content.write("music/theme.ogg", b"ogg");
        content.write("src/lib.rs", b"not an asset");
        let dirs = asset_dirs_under(
            content.path(),
            &["examples/assets".to_string(), "music".to_string()],
        )
        .unwrap();

        let bundle = TestDir::new("stage-bundle");
        bundle.write("index.html", b"<html>");
        bundle.write("pkg/game_bg.wasm", b"wasm");
        stage(&dirs, bundle.path(), &[]).unwrap();
        assert_eq!(
            fs::read(bundle.path().join("examples/assets/hero.png")).unwrap(),
            b"hero-bytes"
        );
        assert!(!bundle.path().join("examples/assets/.cache").exists());
        assert!(!bundle.path().join("src").exists());

        let folders: Vec<&str> = dirs.iter().map(|dir| dir.relative.as_str()).collect();
        let entries = asset_index::collect(bundle.path(), &folders).unwrap();
        let listed: Vec<(&str, u64)> = entries
            .iter()
            .map(|entry| (entry.path.as_str(), entry.size))
            .collect();
        assert_eq!(
            listed,
            [("examples/assets/hero.png", 10), ("music/theme.ogg", 3)]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_cycle_is_an_error_and_a_link_into_the_bundle_is_skipped() {
        let content = TestDir::new("stage-links");
        content.write("assets/a.png", b"a");
        std::os::unix::fs::symlink(
            content.path().join("assets"),
            content.path().join("assets/loop"),
        )
        .unwrap();
        let bundle = TestDir::new("stage-links-bundle");
        let policy = CopyPolicy {
            hidden: Hidden::Skip,
            avoid: &[],
        };
        let error = copy_tree(
            &content.path().join("assets"),
            &bundle.path().join("x"),
            policy,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("links back"), "{error}");

        fs::remove_file(content.path().join("assets/loop")).unwrap();
        std::os::unix::fs::symlink(bundle.path(), content.path().join("assets/out")).unwrap();
        let avoid = [dunce::canonicalize(bundle.path()).unwrap()];
        let policy = CopyPolicy {
            hidden: Hidden::Skip,
            avoid: &avoid,
        };
        copy_tree(
            &content.path().join("assets"),
            &bundle.path().join("x"),
            policy,
        )
        .unwrap();
        assert!(bundle.path().join("x/a.png").is_file());
        assert!(!bundle.path().join("x/out").exists());
    }

    #[test]
    fn hidden_files_are_kept_only_when_asked() {
        let source = TestDir::new("copy-hidden");
        source.write(".well-known/security.txt", b"x");
        source.write(".nojekyll", b"");
        let out = TestDir::new("copy-hidden-out");
        let keep = CopyPolicy {
            hidden: Hidden::Keep,
            avoid: &[],
        };
        copy_tree(source.path(), &out.path().join("keep"), keep).unwrap();
        assert!(out.path().join("keep/.well-known/security.txt").is_file());
        assert!(out.path().join("keep/.nojekyll").is_file());
        let skip = CopyPolicy {
            hidden: Hidden::Skip,
            avoid: &[],
        };
        copy_tree(source.path(), &out.path().join("skip"), skip).unwrap();
        assert!(!out.path().join("skip/.nojekyll").exists());
    }
}
