//! Where an export is written, and how it replaces the previous one.
//!
//! Folders beside `<out>`, all in its parent (one filesystem, so renames are
//! moves, not copies):
//!
//! ```text
//! <out>/                      the export; holds EXPORT_MARKER
//! <out>.rge-lock              locked by the run writing <out>, for its whole run
//! <out>.rge-staging-<id>/     one run's export being built; holds STAGING_MARKER
//! <out>.rge-old-<id>/         the previous export, moved aside while the new one moves in
//! ```
//!
//! A run takes the lock before it looks at anything else, so two runs for
//! the same `<out>` take turns instead of deleting each other's folders
//! (trunk locks its destination the same way). Each run builds in its own
//! staging folder; only when every step has succeeded does it move the old
//! export aside intact, move the new one in, and delete the old one. If
//! moving the new one in fails, the old one is moved back.
//!
//! What a run cleans up, always under the lock:
//! - staging folders (named `<out>.rge-staging-…` and holding
//!   [`STAGING_MARKER`]) that an interrupted run left;
//! - `<out>.rge-old-…` folders holding [`EXPORT_MARKER`]: when `<out>` is
//!   missing, an interrupted run had moved the old export aside, so the
//!   newest of them (by modification time, then name) is moved back to
//!   `<out>` and the rest deleted; when `<out>` exists, they are leftovers of
//!   a finished swap and deleted.
//!
//! A folder is never removed unless it carries one of these markers or is
//! empty, so `--out` cannot wipe unrelated files, and a finished export never
//! carries the staging marker, so no cleanup takes it for staging. Neither
//! `<out>` nor staging may overlap a folder the export copies from (asset
//! folders, the `app://` folder, the page's `web/`), whether or not that
//! folder exists yet. `web.rs` decides what goes in an export.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};

/// Marks a finished export that this tool may replace.
pub(crate) const EXPORT_MARKER: &str = ".rge-web-export";
/// Marks a run's staging folder; a finished export never holds it.
pub(crate) const STAGING_MARKER: &str = ".rge-web-staging";
const LOCK_SUFFIX: &str = ".rge-lock";
const STAGING_INFIX: &str = ".rge-staging-";
const BACKUP_INFIX: &str = ".rge-old-";

/// The export folder of one run, holding its destination's lock.
#[derive(Debug)]
pub(crate) struct ExportDir {
    /// Absolute, under a canonical parent.
    pub(crate) out: PathBuf,
    /// This run's staging folder.
    pub(crate) staging: PathBuf,
    /// Held until the run ends; the lock goes with the handle.
    _lock: File,
}

impl ExportDir {
    /// Resolves `out`, refuses it when it overlaps one of `sources` (before
    /// creating any folder) or holds unrelated files, takes its lock, and
    /// recovers what an interrupted run left.
    pub(crate) fn new(out: &Path, sources: &[&Path]) -> Result<Self> {
        let absolute =
            std::path::absolute(out).with_context(|| format!("resolving {}", out.display()))?;
        let (Some(parent), Some(name)) = (absolute.parent(), absolute.file_name()) else {
            bail!(
                "{} cannot be an export folder; name a folder",
                out.display()
            );
        };
        let resolved_out = resolve(&absolute);
        for source in sources {
            let source = resolve(&std::path::absolute(source).unwrap_or(source.to_path_buf()));
            if resolved_out.starts_with(&source) || source.starts_with(&resolved_out) {
                bail!(
                    "the export folder {} overlaps {}, which it copies from; choose another --out",
                    out.display(),
                    source.display()
                );
            }
        }
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        let parent = parent
            .canonicalize()
            .with_context(|| format!("reading {}", parent.display()))?;
        let name = name.to_string_lossy().into_owned();
        let lock = lock(&parent.join(format!("{name}{LOCK_SUFFIX}")))?;
        let places = Self {
            out: parent.join(&name),
            staging: parent.join(format!("{name}{STAGING_INFIX}{}", run_id())),
            _lock: lock,
        };
        places.recover(&parent, &name)?;
        ensure_replaceable(&places.out)?;
        Ok(places)
    }

    /// Canonical folders a copy must never descend into.
    pub(crate) fn avoid(&self) -> Vec<PathBuf> {
        vec![self.out.clone(), self.staging.clone()]
    }

    /// Builds the export with `build` in this run's staging folder, then
    /// puts it in place of the old one. On failure the old export is kept.
    pub(crate) fn replace_with(&self, build: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        self.replace_with_renamer(build, |from, to| fs::rename(from, to))
    }

    /// [`replace_with`](Self::replace_with), moving folders with `rename`
    /// (tests make it fail).
    fn replace_with_renamer(
        &self,
        build: impl FnOnce(&Path) -> Result<()>,
        rename: impl Fn(&Path, &Path) -> io::Result<()>,
    ) -> Result<()> {
        fs::create_dir_all(&self.staging)
            .with_context(|| format!("creating {}", self.staging.display()))?;
        fs::write(self.staging.join(STAGING_MARKER), "")
            .with_context(|| format!("writing {}", self.staging.display()))?;
        let built = build(&self.staging).and_then(|()| {
            fs::write(self.staging.join(EXPORT_MARKER), "")
                .with_context(|| format!("writing {}", self.staging.display()))
        });
        if let Err(error) = built {
            let _ = fs::remove_dir_all(&self.staging);
            return Err(error);
        }
        if let Err(error) = self.promote(&rename) {
            let _ = fs::remove_dir_all(&self.staging);
            return Err(error);
        }
        // The finished export must not look like staging to a later cleanup,
        // which also only looks at folders with a staging name.
        let _ = fs::remove_file(self.out.join(STAGING_MARKER));
        Ok(())
    }

    /// Moves the old export aside, the staging folder in, and deletes the
    /// old one; moves the old one back when the new one cannot move in.
    fn promote(&self, rename: &impl Fn(&Path, &Path) -> io::Result<()>) -> Result<()> {
        let backup = self.out.exists().then(|| {
            let mut name = self.out.as_os_str().to_os_string();
            name.push(format!("{BACKUP_INFIX}{}", run_id()));
            PathBuf::from(name)
        });
        if let Some(backup) = &backup {
            rename(&self.out, backup)
                .with_context(|| format!("moving the old export {} aside", self.out.display()))?;
        }
        if let Err(error) = rename(&self.staging, &self.out) {
            if let Some(backup) = &backup {
                rename(backup, &self.out).with_context(|| {
                    format!(
                        "moving the new export in failed ({error}), and moving the old one back from {} failed too",
                        backup.display()
                    )
                })?;
            }
            return Err(error).with_context(|| {
                format!(
                    "moving {} to {}",
                    self.staging.display(),
                    self.out.display()
                )
            });
        }
        if let Some(backup) = &backup {
            if let Err(error) = fs::remove_dir_all(backup) {
                eprintln!(
                    "warning: could not delete the previous export {}: {error}; the next run deletes it",
                    backup.display()
                );
            }
        }
        Ok(())
    }

    /// Cleans what interrupted runs for this destination left; see the
    /// module comment for the rule.
    fn recover(&self, parent: &Path, name: &str) -> Result<()> {
        let staging_prefix = format!("{name}{STAGING_INFIX}");
        let backup_prefix = format!("{name}{BACKUP_INFIX}");
        let mut backups = Vec::new();
        for item in fs::read_dir(parent).with_context(|| format!("listing {}", parent.display()))? {
            let item = item.with_context(|| format!("listing {}", parent.display()))?;
            let file_name = item.file_name().to_string_lossy().into_owned();
            let path = item.path();
            if file_name.starts_with(&staging_prefix) && path.join(STAGING_MARKER).is_file() {
                fs::remove_dir_all(&path)
                    .with_context(|| format!("removing the stale {}", path.display()))?;
            } else if file_name.starts_with(&backup_prefix) && path.join(EXPORT_MARKER).is_file() {
                let modified = item.metadata().and_then(|meta| meta.modified()).ok();
                backups.push((modified, path));
            }
        }
        // Newest last; ties broken by name, so the choice is deterministic.
        backups.sort();
        if !self.out.exists() {
            if let Some((_, newest)) = backups.pop() {
                eprintln!(
                    "restoring the previous export from {}, which an interrupted run left",
                    newest.display()
                );
                fs::rename(&newest, &self.out)
                    .with_context(|| format!("restoring {}", newest.display()))?;
            }
        }
        for (_, backup) in backups {
            fs::remove_dir_all(&backup)
                .with_context(|| format!("removing the stale {}", backup.display()))?;
        }
        Ok(())
    }
}

/// Opens and locks `path`, waiting for another run that holds it.
fn lock(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::WouldBlock) => {
            eprintln!(
                "waiting for another export to the same folder ({})",
                path.display()
            );
        }
        Err(TryLockError::Error(error)) => {
            return Err(error).with_context(|| format!("locking {}", path.display()));
        }
    }
    file.lock()
        .with_context(|| format!("locking {}", path.display()))?;
    Ok(file)
}

/// A name part unique to this run.
fn run_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    format!("{}-{nanos}", std::process::id())
}

/// `path` with `.` and `..` folded, then its longest existing ancestor made
/// canonical and the rest appended, so a folder that does not exist yet
/// still compares with canonical ones.
fn resolve(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                folded.pop();
            }
            other => folded.push(other),
        }
    }
    let mut existing = folded;
    let mut rest = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|name| name.to_os_string()) else {
            break;
        };
        rest.push(name);
        existing.pop();
    }
    let mut resolved = existing.canonicalize().unwrap_or(existing);
    for part in rest.iter().rev() {
        resolved.push(part);
    }
    resolved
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn export(out: &Path, file: &str) -> Result<()> {
        ExportDir::new(out, &[])?.replace_with(|staging| {
            fs::write(staging.join(file), file)?;
            Ok(())
        })
    }

    fn siblings(dir: &TestDir) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|item| item.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_failed_build_keeps_the_previous_export_and_a_retry_works() {
        let dir = TestDir::new("export-replace");
        let out = dir.path().join("out");
        export(&out, "first.js").unwrap();
        assert!(out.join("first.js").is_file());
        assert!(out.join(EXPORT_MARKER).is_file());
        assert!(!out.join(STAGING_MARKER).exists());

        let error = ExportDir::new(&out, &[])
            .unwrap()
            .replace_with(|staging| {
                fs::write(staging.join("half.js"), "")?;
                bail!("wasm-bindgen failed")
            })
            .unwrap_err();
        assert!(error.to_string().contains("wasm-bindgen"));
        assert!(out.join("first.js").is_file());
        assert_eq!(siblings(&dir), ["out", "out.rge-lock"]);

        export(&out, "second.js").unwrap();
        assert!(out.join("second.js").is_file() && !out.join("first.js").exists());
        assert_eq!(siblings(&dir), ["out", "out.rge-lock"]);
    }

    #[test]
    fn a_failed_promotion_puts_the_old_export_back() {
        let dir = TestDir::new("export-promote");
        let out = dir.path().join("out");
        export(&out, "first.js").unwrap();
        let places = ExportDir::new(&out, &[]).unwrap();
        let staging = places.staging.clone();
        let error = places
            .replace_with_renamer(
                |staging| Ok(fs::write(staging.join("new.js"), "")?),
                |from, to| {
                    if from == staging {
                        Err(io::Error::other("disk full"))
                    } else {
                        fs::rename(from, to)
                    }
                },
            )
            .unwrap_err();
        assert!(format!("{error:#}").contains("disk full"), "{error:#}");
        drop(places);
        assert!(out.join("first.js").is_file() && !out.join("new.js").exists());
        assert_eq!(siblings(&dir), ["out", "out.rge-lock"]);
    }

    #[test]
    fn an_interrupted_swap_is_recovered_and_stale_staging_removed() {
        let dir = TestDir::new("export-recover");
        let out = dir.path().join("out");
        export(&out, "first.js").unwrap();
        // A run killed after moving the old export aside, and one killed
        // while building.
        fs::rename(&out, dir.path().join("out.rge-old-1-2")).unwrap();
        dir.write("out.rge-staging-3-4/.rge-web-staging", b"");
        dir.write("out.rge-staging-3-4/half.js", b"");
        let places = ExportDir::new(&out, &[]).unwrap();
        assert!(out.join("first.js").is_file());
        drop(places);
        assert_eq!(siblings(&dir), ["out", "out.rge-lock"]);

        // With the export in place, a leftover backup is deleted.
        dir.write("out.rge-old-5-6/.rge-web-export", b"");
        drop(ExportDir::new(&out, &[]).unwrap());
        assert_eq!(siblings(&dir), ["out", "out.rge-lock"]);
    }

    #[test]
    fn a_finished_export_is_never_taken_for_staging() {
        let dir = TestDir::new("export-alias");
        // An export whose own name looks like another's staging folder.
        let aliased = dir.path().join("dist.rge-staging-1-2");
        export(&aliased, "kept.js").unwrap();
        export(&dir.path().join("dist"), "dist.js").unwrap();
        assert!(aliased.join("kept.js").is_file());
    }

    #[test]
    fn unrelated_folders_are_never_replaced() {
        let dir = TestDir::new("export-unrelated");
        let notes = dir.write("notes/todo.txt", b"keep me");
        let error = ExportDir::new(&dir.path().join("notes"), &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a web export"), "{error}");
        // Unmarked folders with the tool's names are left alone.
        dir.write("out.rge-staging-1-2/mine.txt", b"keep");
        dir.write("out.rge-old-1-2/mine.txt", b"keep");
        export(&dir.path().join("out"), "a.js").unwrap();
        assert!(dir.path().join("out.rge-staging-1-2/mine.txt").is_file());
        assert!(dir.path().join("out.rge-old-1-2/mine.txt").is_file());
        assert!(notes.exists());
        fs::create_dir_all(dir.path().join("empty")).unwrap();
        assert!(ExportDir::new(&dir.path().join("empty"), &[]).is_ok());
    }

    #[test]
    fn overlaps_are_refused_whether_or_not_the_source_exists() {
        let dir = TestDir::new("export-overlap");
        // `web/` does not exist: the answer is the same on every run, and
        // nothing is created.
        let web = dir.path().join("pkg-dir/web");
        for _ in 0..2 {
            let error = ExportDir::new(&web.join("dist"), &[&web])
                .unwrap_err()
                .to_string();
            assert!(error.contains("overlaps"), "{error}");
            assert!(!web.exists());
        }
        fs::create_dir_all(&web).unwrap();
        for out in [web.join("dist"), dir.path().join("pkg-dir")] {
            let error = ExportDir::new(&out, &[&web]).unwrap_err().to_string();
            assert!(error.contains("overlaps"), "{error}");
        }
        let relative = dir.path().join("pkg-dir/assets/../web/dist");
        assert!(ExportDir::new(&relative, &[&web]).is_err());
        assert!(ExportDir::new(&dir.path().join("out"), &[&web]).is_ok());
    }

    #[test]
    fn a_second_run_waits_for_the_lock() {
        let dir = TestDir::new("export-lock");
        let out = dir.path().join("out");
        let first = ExportDir::new(&out, &[]).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let second_out = out.clone();
        let second = std::thread::spawn(move || {
            let places = ExportDir::new(&second_out, &[]).unwrap();
            sender.send(()).unwrap();
            drop(places);
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(receiver.try_recv().is_err(), "the lock was not held");
        first
            .replace_with(|staging| Ok(fs::write(staging.join("a.js"), "")?))
            .unwrap();
        drop(first);
        second.join().unwrap();
        receiver.recv().unwrap();
        assert!(out.join("a.js").is_file());
    }
}
