//! `asset-index.txt`, the listing that sources which cannot list themselves
//! (the web origin, the Android APK) ship at their root (ADR 0039).
//!
//! The format is what the engine's `AssetIndex` parser reads: a `#` header,
//! then one `<size in bytes> <path>` line per file, paths relative to the
//! root with `/` separators, sorted by their bytes. Hidden files and folders
//! (a name starting with `.`) are skipped, as are files named
//! `asset-index.txt…` anywhere, so an index never lists itself or a nested
//! root's index (such as the `app/` one beside the content's). Symbolic links
//! are followed: a served or packaged tree serves what they point at.
//!
//! [`collect`] walks chosen folders of a root, so a web export can index only
//! the assets it staged and not its generated page, glue and wasm.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

/// The index file's name at a source root.
pub(crate) const FILE_NAME: &str = "asset-index.txt";

/// The first line of every index this tool writes.
const HEADER: &str = "# <size in bytes> <path>; written by cargo rge asset-index";

/// One listed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Root-relative, `/`-separated.
    pub(crate) path: String,
    pub(crate) size: u64,
}

/// The files under `root`'s folders `folders` (root-relative, `/`-separated;
/// `""` is the whole root), sorted by path bytes.
pub(crate) fn collect(root: &Path, folders: &[&str]) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for folder in folders {
        let start = if folder.is_empty() {
            root.to_path_buf()
        } else {
            root.join(folder)
        };
        walk(&start, folder, &mut entries, &mut Vec::new())?;
    }
    entries.sort_by(|a, b| a.path.as_bytes().cmp(b.path.as_bytes()));
    entries.dedup();
    Ok(entries)
}

/// `ancestors` holds the canonical folders above `dir`, so a link back to
/// one of them is reported instead of listed forever.
fn walk(
    dir: &Path,
    prefix: &str,
    entries: &mut Vec<Entry>,
    ancestors: &mut Vec<PathBuf>,
) -> Result<()> {
    let canonical = dir
        .canonicalize()
        .with_context(|| format!("reading {}", dir.display()))?;
    if ancestors.contains(&canonical) {
        bail!(
            "{} links back to {}, a folder it is inside; remove the link",
            dir.display(),
            canonical.display()
        );
    }
    ancestors.push(canonical);
    let listing = fs::read_dir(dir).with_context(|| format!("listing {}", dir.display()))?;
    for item in listing {
        let item = item.with_context(|| format!("listing {}", dir.display()))?;
        let Some(name) = item.file_name().to_str().map(str::to_string) else {
            bail!("{}: asset names must be UTF-8", item.path().display());
        };
        if name.starts_with('.') {
            continue;
        }
        let path = item.path();
        let relative = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        // `fs::metadata` follows links; a broken one is an error, not a gap.
        let metadata =
            fs::metadata(&path).with_context(|| format!("reading {}", path.display()))?;
        if metadata.is_dir() {
            walk(&path, &relative, entries, ancestors)?;
        } else if metadata.is_file() && !name.starts_with(FILE_NAME) {
            entries.push(Entry {
                path: relative,
                size: metadata.len(),
            });
        }
    }
    ancestors.pop();
    Ok(())
}

/// The index's text.
pub(crate) fn render(entries: &[Entry]) -> String {
    let mut text = String::with_capacity(HEADER.len() + 1 + entries.len() * 32);
    text.push_str(HEADER);
    text.push('\n');
    for entry in entries {
        text.push_str(&format!("{} {}\n", entry.size, entry.path));
    }
    text
}

/// Writes `entries` as `root/asset-index.txt`, through a temporary file so a
/// server never sends half an index.
pub(crate) fn write(root: &Path, entries: &[Entry]) -> Result<()> {
    let index = root.join(FILE_NAME);
    let temporary = root.join(format!("{FILE_NAME}.tmp"));
    fs::write(&temporary, render(entries))
        .with_context(|| format!("writing {}", temporary.display()))?;
    fs::rename(&temporary, &index).with_context(|| format!("writing {}", index.display()))?;
    Ok(())
}

/// `cargo rge asset-index <dir>`: indexes the whole directory.
pub(crate) fn run(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        bail!("{} is not a directory", dir.display());
    }
    let entries = collect(dir, &[""])?;
    write(dir, &entries)?;
    println!(
        "wrote {} ({} files)",
        dir.join(FILE_NAME).display(),
        entries.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn lists_files_sorted_by_bytes_with_their_sizes() {
        let dir = TestDir::new("index");
        dir.write("b.txt", b"12345");
        dir.write("a/z.png", b"1");
        dir.write("a-b/c.bin", b"");
        dir.write("A.TXT", b"12");
        dir.write("caf\u{e9} 100%.png", b"123");
        dir.write(".hidden", b"x");
        dir.write(".git/config", b"x");
        dir.write("a/.DS_Store", b"x");
        dir.write("asset-index.txt", b"old");
        dir.write("app/asset-index.txt", b"nested");
        dir.write("app/f.ttf", b"1234");
        let entries = collect(dir.path(), &[""]).unwrap();
        assert_eq!(
            render(&entries),
            "# <size in bytes> <path>; written by cargo rge asset-index\n\
             2 A.TXT\n\
             0 a-b/c.bin\n\
             1 a/z.png\n\
             4 app/f.ttf\n\
             5 b.txt\n\
             3 caf\u{e9} 100%.png\n"
        );
    }

    #[test]
    fn indexes_only_the_folders_asked_for() {
        let dir = TestDir::new("index-folders");
        dir.write("index.html", b"<html>");
        dir.write("pkg/game_bg.wasm", b"wasm");
        dir.write("examples/assets/x.png", b"12");
        dir.write("music/a.ogg", b"1");
        let entries = collect(dir.path(), &["music", "examples/assets"]).unwrap();
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["examples/assets/x.png", "music/a.ogg"]);
    }

    #[cfg(unix)]
    #[test]
    fn follows_symbolic_links() {
        let dir = TestDir::new("index-links");
        dir.write("real/x.bin", b"123");
        std::os::unix::fs::symlink(dir.path().join("real"), dir.path().join("linked")).unwrap();
        let entries = collect(dir.path(), &[""]).unwrap();
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["linked/x.bin", "real/x.bin"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_cycle_is_an_error() {
        let dir = TestDir::new("index-cycle");
        dir.write("a/x.bin", b"1");
        std::os::unix::fs::symlink(dir.path().join("a"), dir.path().join("a/again")).unwrap();
        let error = collect(dir.path(), &[""]).unwrap_err().to_string();
        assert!(error.contains("links back"), "{error}");
    }

    #[test]
    fn writes_the_index_at_the_root() {
        let dir = TestDir::new("index-write");
        dir.write("a.bin", b"ab");
        run(dir.path()).unwrap();
        // A second run must not list the first run's index.
        run(dir.path()).unwrap();
        let text = fs::read_to_string(dir.path().join(FILE_NAME)).unwrap();
        assert_eq!(text.lines().skip(1).collect::<Vec<_>>(), ["2 a.bin"]);
        assert!(!dir.path().join("asset-index.txt.tmp").exists());
    }
}
