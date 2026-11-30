//! Where `cargo rge apk` writes: a work folder the tool owns, and the one
//! APK file at `--out` (ADR 0103).
//!
//! The work folder, `<target dir>/rge-android/<package>/`, follows the web
//! export's ownership rules (`export_dir.rs`): rge empties and rewrites it,
//! under its lock, through a stage inside it, and keeps the last good
//! build's manifest, staged assets and APKs there. It uses the same marker
//! file as a web export, since the rules are the same.
//!
//! The APK, by default `<target dir>/rge-android/<package>.apk`, is a single
//! file beside other files the tool does not own, so [`ApkFile::write`]
//! touches nothing else: it copies the signed APK to a temporary file it
//! creates exclusively in the destination's folder (a unique name, never
//! one that exists), then renames that over the destination. Folders are
//! compared without regard to case, as the web export compares them. An
//! existing
//! destination is replaced only when it is a regular file ending in `.apk`;
//! a folder, a link or anything else is refused before the build. On
//! failure only the temporary file is removed.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{bail, Context, Result};

use crate::export_dir::{resolve, within};

/// The folder of Cargo's target directory that holds APKs and work folders.
pub(crate) const ANDROID_IN_TARGET: &str = "rge-android";

/// The APK a run writes, resolved and checked.
#[derive(Debug, Clone)]
pub(crate) struct ApkFile {
    /// Resolved: symbolic links in its folders followed, no `\\?\`.
    pub(crate) path: PathBuf,
}

impl ApkFile {
    /// Resolves `out` and refuses it, writing nothing, when it is not a
    /// `.apk` name, is something other than a regular file, or lies inside
    /// one of `owned` (folders the tool empties) or `sources` (folders the
    /// APK copies from).
    pub(crate) fn new(out: &Path, owned: &[&Path], sources: &[&Path]) -> Result<Self> {
        let is_apk = out
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("apk"));
        let (Some(name), true) = (out.file_name(), is_apk) else {
            bail!("--out {} must name a .apk file", out.display());
        };
        let folder = match out.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        // Nothing is written here: a refused or failed run creates nothing.
        // The folder is resolved, not the file: a link at the file's name
        // must be seen as a link, not followed.
        let path = resolve(folder)?.join(name);
        for owned in owned {
            if within(&path, &resolve(owned)?) {
                bail!(
                    "{} is inside {}, which rge empties on every build; choose another --out",
                    path.display(),
                    owned.display()
                );
            }
        }
        for source in sources {
            if within(&path, &resolve(source)?) {
                bail!(
                    "{} is inside {}, which the APK copies from; choose another --out",
                    path.display(),
                    source.display()
                );
            }
        }
        check_replaceable(&path)?;
        Ok(Self { path })
    }

    /// Puts a copy of `built` at the destination, replacing an earlier APK.
    pub(crate) fn write(&self, built: &Path) -> Result<()> {
        let folder = self.path.parent().expect("a resolved file has a folder");
        fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
        check_replaceable(&self.path)?;
        let (temporary, mut file) = create_temporary(&self.path)?;
        let result = (|| {
            let mut source =
                File::open(built).with_context(|| format!("opening {}", built.display()))?;
            io::copy(&mut source, &mut file)
                .with_context(|| format!("writing {}", temporary.display()))?;
            file.sync_all()
                .with_context(|| format!("writing {}", temporary.display()))?;
            drop(file);
            // The same folder, so the same filesystem: one rename replaces
            // the old APK, on Windows too.
            fs::rename(&temporary, &self.path).with_context(|| {
                format!("moving {} to {}", temporary.display(), self.path.display())
            })
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

/// Missing, or a regular file: anything else at the destination is refused.
fn check_replaceable(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
        Ok(meta) if meta.file_type().is_file() => Ok(()),
        Ok(meta) => {
            let what = if meta.file_type().is_symlink() {
                "a link"
            } else if meta.is_dir() {
                "a folder"
            } else {
                "not a regular file"
            };
            bail!(
                "{} is {what}; rge replaces only a regular .apk file there, so choose another --out",
                path.display()
            )
        }
    }
}

/// A new file beside `path`, created exclusively under a name no other run
/// or file holds.
fn create_temporary(path: &Path) -> Result<(PathBuf, File)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = path.parent().expect("a resolved file has a folder");
    let name = path
        .file_name()
        .expect("checked to have a name")
        .to_string_lossy();
    loop {
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let temporary = folder.join(format!(".{name}.{}-{unique}.rge-tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("creating {}", temporary.display()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|item| item.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_apk_replaces_an_earlier_one_and_touches_nothing_else() {
        let dir = TestDir::new("apk-file");
        let built = dir.write("work/signed.apk", b"first");
        dir.write("out/notes.txt", b"mine");
        dir.write("out/game.apk.old", b"also mine");
        let apk = ApkFile::new(&dir.path().join("out/game.apk"), &[], &[]).unwrap();
        apk.write(&built).unwrap();
        fs::write(&built, b"second").unwrap();
        apk.write(&built).unwrap();
        assert_eq!(fs::read(&apk.path).unwrap(), b"second");
        assert_eq!(
            listing(&dir.path().join("out")),
            ["game.apk", "game.apk.old", "notes.txt"]
        );

        // A failed copy leaves the APK and removes only its own temporary.
        let error = apk
            .write(&dir.path().join("work/missing.apk"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("missing.apk"), "{error}");
        assert_eq!(fs::read(&apk.path).unwrap(), b"second");
        assert_eq!(
            listing(&dir.path().join("out")),
            ["game.apk", "game.apk.old", "notes.txt"]
        );
    }

    #[test]
    fn only_a_regular_apk_file_outside_owned_and_source_folders_is_accepted() {
        let dir = TestDir::new("apk-file-refused");
        for out in ["notes.txt", "game"] {
            let error = ApkFile::new(&dir.path().join(out), &[], &[])
                .unwrap_err()
                .to_string();
            assert!(error.contains("must name a .apk"), "{out}: {error}");
        }
        fs::create_dir_all(dir.path().join("dir.apk")).unwrap();
        let error = ApkFile::new(&dir.path().join("dir.apk"), &[], &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("a folder"), "{error}");
        let work = dir.path().join("work");
        let assets = dir.path().join("assets");
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&assets).unwrap();
        let error = ApkFile::new(&work.join("game.apk"), &[&work], &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("empties"), "{error}");
        let error = ApkFile::new(&assets.join("game.apk"), &[], &[&assets])
            .unwrap_err()
            .to_string();
        assert!(error.contains("copies from"), "{error}");
        assert!(ApkFile::new(&dir.path().join("GAME.APK"), &[&work], &[&assets]).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_destination_is_refused_and_left() {
        let dir = TestDir::new("apk-file-link");
        let target = dir.write("elsewhere.apk", b"keep");
        std::os::unix::fs::symlink(&target, dir.path().join("game.apk")).unwrap();
        let error = ApkFile::new(&dir.path().join("game.apk"), &[], &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("a link"), "{error}");
        assert_eq!(fs::read(&target).unwrap(), b"keep");
    }

    #[cfg(windows)]
    #[test]
    fn the_apk_path_carries_no_verbatim_prefix() {
        let dir = TestDir::new("apk-file-verbatim");
        let apk = ApkFile::new(&dir.path().join("out/game.apk"), &[], &[]).unwrap();
        assert!(
            !apk.path.to_string_lossy().starts_with(r"\\?\"),
            "{}",
            apk.path.display()
        );
    }
}
