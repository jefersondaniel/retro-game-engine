//! Copying a game's asset directories into a bundle (ADR 0103).
//!
//! [`stage`] copies each [`AssetDir`] to the same content-root-relative path
//! under a bundle root, so a path the game loads (`assets/player.png`) names
//! the same file in the bundle as in the content root. The web export uses it
//! today; the Android and iOS packagers bundle the same way. Which
//! directories to copy is decided in `project.rs`; the listing written over
//! the result is `asset_index.rs`.
//!
//! Hidden files and folders are left out, as the index leaves them out.
//! Symbolic links are copied as what they point at.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::project::AssetDir;

/// Copies `dirs` under `bundle_root`, keeping their relative paths.
pub(crate) fn stage(dirs: &[AssetDir], bundle_root: &Path) -> Result<()> {
    for dir in dirs {
        copy_tree(&dir.source, &bundle_root.join(&dir.relative))?;
    }
    Ok(())
}

/// Copies the visible contents of `source` into `destination`, creating it.
pub(crate) fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)
        .with_context(|| format!("creating {}", destination.display()))?;
    let listing = fs::read_dir(source).with_context(|| format!("listing {}", source.display()))?;
    for item in listing {
        let item = item.with_context(|| format!("listing {}", source.display()))?;
        if item.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let from = item.path();
        let to = destination.join(item.file_name());
        let metadata =
            fs::metadata(&from).with_context(|| format!("reading {}", from.display()))?;
        if metadata.is_dir() {
            copy_tree(&from, &to)?;
        } else if metadata.is_file() {
            fs::copy(&from, &to)
                .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
        }
    }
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
        stage(&dirs, bundle.path()).unwrap();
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
}
