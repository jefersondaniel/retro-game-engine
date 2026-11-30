//! Where an export is written, and how it replaces the previous one.
//!
//! Files beside `<out>`, all in its parent (one filesystem, so renames are
//! moves, not copies):
//!
//! ```text
//! <out>/                      the export; holds EXPORT_MARKER
//! <out>.rge-lock              locked by the run writing <out>, for its whole build
//! <out>.rge-journal           the staging and backup folders this destination created
//! <out>.rge-staging-<id>/     one run's export being built; holds STAGING_MARKER
//! <out>.rge-old-<id>/         the previous export, moved aside while the new one moves in
//! ```
//!
//! Ownership is structural, not by name: **the tool deletes only a path it
//! created in this run or recorded in this destination's journal, and checks
//! at that moment that the folder is still eligible** (empty, or holding the
//! marker of what it is supposed to be). No folder is found by scanning for a
//! name pattern, so other exports that merely look alike (`dist.rge-old-x`,
//! or another destination's staging) are never touched.
//!
//! A run:
//! 1. resolves `<out>` component by component, following symbolic links
//!    before each `..`, and uses that path for every check and write;
//!    refuses it if it overlaps a folder the export copies from (asset
//!    folders, the `app://` folder, the page's `web/`, existing or not) or
//!    lies in Cargo's target directory outside `<target>/rge-web/`, where
//!    Cargo writes its own files;
//! 2. takes the lock (trunk locks its destination the same way), so runs for
//!    one destination take turns, and recovers what the journal lists;
//! 3. records its staging folder in the journal before creating it, builds
//!    there, and marks the result finished;
//! 4. checks again that `<out>` is missing, empty or an export, records the
//!    backup path, moves `<out>` aside intact, checks the moved folder is
//!    still eligible (else moves it back and fails), moves the new export
//!    in (moving the old one back if that fails), deletes the backup after
//!    one more check, and drops from the journal what no longer exists;
//! 5. releases the lock ([`ExportDir::finish`]) before anything long, such as
//!    serving.
//!
//! Recovery acts only on journal entries that still carry their marker: a
//! staging folder is deleted; when `<out>` is missing, the last recorded
//! backup is moved back to `<out>` and the others deleted; when `<out>`
//! exists, backups are deleted. Entries without their marker are dropped
//! from the journal and left on disk.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Marks a finished export.
pub(crate) const EXPORT_MARKER: &str = ".rge-web-export";
/// Marks a run's staging folder; a finished export never keeps it.
pub(crate) const STAGING_MARKER: &str = ".rge-web-staging";
const LOCK_SUFFIX: &str = ".rge-lock";
const JOURNAL_SUFFIX: &str = ".rge-journal";
const STAGING_INFIX: &str = ".rge-staging-";
const BACKUP_INFIX: &str = ".rge-old-";
/// The folder of Cargo's target directory exports may be written in.
const EXPORTS_IN_TARGET: &str = "rge-web";

/// What a journal entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Kind {
    Staging,
    Backup,
}

impl Kind {
    fn marker(self) -> &'static str {
        match self {
            Kind::Staging => STAGING_MARKER,
            Kind::Backup => EXPORT_MARKER,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    kind: Kind,
    path: PathBuf,
}

/// The folders a destination created and has not cleaned up yet, in the
/// order they were created. Read and written only under the lock.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Journal {
    entries: Vec<Entry>,
}

/// The export folder of one run, holding its destination's lock.
#[derive(Debug)]
pub(crate) struct ExportDir {
    /// Resolved: symbolic links followed, under a canonical parent.
    pub(crate) out: PathBuf,
    /// This run's staging folder.
    pub(crate) staging: PathBuf,
    journal: PathBuf,
    /// Held until [`finish`](Self::finish) or drop.
    _lock: File,
}

impl ExportDir {
    /// Resolves and checks `out` (before creating any folder), takes its
    /// lock, and recovers what the journal lists. `target_dir` is Cargo's
    /// target directory, when there is one.
    pub(crate) fn new(out: &Path, sources: &[&Path], target_dir: Option<&Path>) -> Result<Self> {
        let resolved = resolve(out)?;
        let (Some(parent), Some(name)) = (resolved.parent(), resolved.file_name()) else {
            bail!(
                "{} cannot be an export folder; name a folder",
                out.display()
            );
        };
        for source in sources {
            let source = resolve(source)?;
            if resolved.starts_with(&source) || source.starts_with(&resolved) {
                bail!(
                    "the export folder {} overlaps {}, which it copies from; choose another --out",
                    resolved.display(),
                    source.display()
                );
            }
        }
        if let Some(target_dir) = target_dir {
            let target_dir = resolve(target_dir)?;
            if (resolved.starts_with(&target_dir) || target_dir.starts_with(&resolved))
                && !resolved.starts_with(target_dir.join(EXPORTS_IN_TARGET))
            {
                bail!(
                    "{} is in Cargo's target directory, where Cargo writes its own files; use a folder under {} or outside it",
                    resolved.display(),
                    target_dir.join(EXPORTS_IN_TARGET).display()
                );
            }
        }
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        let name = name.to_string_lossy().into_owned();
        let lock = lock(&parent.join(format!("{name}{LOCK_SUFFIX}")))?;
        let places = Self {
            out: resolved.clone(),
            staging: parent.join(format!("{name}{STAGING_INFIX}{}", run_id())),
            journal: parent.join(format!("{name}{JOURNAL_SUFFIX}")),
            _lock: lock,
        };
        places.recover()?;
        if !eligible(&places.out, EXPORT_MARKER) {
            bail!(
                "{} already holds files that are not a web export; choose an empty or new --out",
                places.out.display()
            );
        }
        Ok(places)
    }

    /// Canonical folders a copy must never descend into.
    pub(crate) fn avoid(&self) -> Vec<PathBuf> {
        vec![self.out.clone(), self.staging.clone()]
    }

    /// Releases the lock and returns the export's path.
    pub(crate) fn finish(self) -> PathBuf {
        self.out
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
        self.record(Kind::Staging, &self.staging)?;
        fs::create_dir(&self.staging)
            .with_context(|| format!("creating {}", self.staging.display()))?;
        fs::write(self.staging.join(STAGING_MARKER), "")
            .with_context(|| format!("writing {}", self.staging.display()))?;
        let result = build(&self.staging)
            .and_then(|()| {
                fs::write(self.staging.join(EXPORT_MARKER), "")
                    .with_context(|| format!("writing {}", self.staging.display()))
            })
            .and_then(|()| self.promote(&rename));
        if result.is_err() {
            // Created by this run, and still checked: it must hold its marker.
            remove_if_eligible(&self.staging, STAGING_MARKER);
        }
        // Whatever is still on disk stays recorded for the next run.
        self.prune_journal()?;
        result?;
        // A finished export does not keep the staging marker.
        let _ = fs::remove_file(self.out.join(STAGING_MARKER));
        Ok(())
    }

    /// Moves the old export aside, the staging folder in, and deletes the
    /// old one, checking eligibility at every step that could lose files.
    fn promote(&self, rename: &impl Fn(&Path, &Path) -> io::Result<()>) -> Result<()> {
        let refuse = |path: &Path| {
            anyhow::anyhow!(
                "{} now holds files that are not a web export (something else wrote there during the build); nothing was replaced",
                path.display()
            )
        };
        let mut backup = None;
        if self.out.exists() {
            if !eligible(&self.out, EXPORT_MARKER) {
                return Err(refuse(&self.out));
            }
            let mut name = self.out.as_os_str().to_os_string();
            name.push(format!("{BACKUP_INFIX}{}", run_id()));
            let aside = PathBuf::from(name);
            self.record(Kind::Backup, &aside)?;
            rename(&self.out, &aside)
                .with_context(|| format!("moving the old export {} aside", self.out.display()))?;
            if !eligible(&aside, EXPORT_MARKER) {
                rename(&aside, &self.out)
                    .with_context(|| format!("moving {} back", aside.display()))?;
                return Err(refuse(&self.out));
            }
            backup = Some(aside);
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
            remove_if_eligible(backup, EXPORT_MARKER);
        }
        Ok(())
    }

    /// Acts on the journal an interrupted run left; see the module comment.
    fn recover(&self) -> Result<()> {
        let journal = self.read_journal()?;
        if journal.entries.is_empty() {
            return Ok(());
        }
        let mut backups = Vec::new();
        for entry in journal.entries {
            if !entry.path.join(entry.kind.marker()).is_file() {
                continue;
            }
            match entry.kind {
                Kind::Staging => remove_if_eligible(&entry.path, STAGING_MARKER),
                Kind::Backup => backups.push(entry.path),
            }
        }
        if !self.out.exists() {
            if let Some(newest) = backups.pop() {
                eprintln!(
                    "restoring the previous export from {}, which an interrupted run left",
                    newest.display()
                );
                fs::rename(&newest, &self.out)
                    .with_context(|| format!("restoring {}", newest.display()))?;
            }
        }
        for backup in backups {
            remove_if_eligible(&backup, EXPORT_MARKER);
        }
        self.clear_journal()
    }

    fn read_journal(&self) -> Result<Journal> {
        match fs::read(&self.journal) {
            Ok(bytes) if bytes.is_empty() => Ok(Journal::default()),
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("reading {}", self.journal.display())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Journal::default()),
            Err(error) => Err(error).with_context(|| format!("reading {}", self.journal.display())),
        }
    }

    /// Adds `path` to the journal, on disk, before it is created.
    fn record(&self, kind: Kind, path: &Path) -> Result<()> {
        let mut journal = self.read_journal()?;
        journal.entries.push(Entry {
            kind,
            path: path.to_path_buf(),
        });
        self.write_journal(&journal)
    }

    /// Drops the entries whose folders no longer exist.
    fn prune_journal(&self) -> Result<()> {
        let mut journal = self.read_journal()?;
        journal.entries.retain(|entry| entry.path.exists());
        self.write_journal(&journal)
    }

    fn clear_journal(&self) -> Result<()> {
        self.write_journal(&Journal::default())
    }

    /// Writes through a temporary file, synced, so a crash leaves the old or
    /// the new journal, never half of one.
    fn write_journal(&self, journal: &Journal) -> Result<()> {
        let mut temporary = self.journal.as_os_str().to_os_string();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        let mut file =
            File::create(&temporary).with_context(|| format!("writing {}", temporary.display()))?;
        file.write_all(&serde_json::to_vec_pretty(journal)?)
            .and_then(|()| file.sync_all())
            .with_context(|| format!("writing {}", temporary.display()))?;
        drop(file);
        fs::rename(&temporary, &self.journal)
            .with_context(|| format!("writing {}", self.journal.display()))
    }
}

/// Whether `dir` may be replaced or deleted now: missing, an empty folder,
/// or a folder holding `marker`.
fn eligible(dir: &Path, marker: &str) -> bool {
    if !dir.exists() {
        return true;
    }
    if !dir.is_dir() {
        return false;
    }
    dir.join(marker).is_file()
        || fs::read_dir(dir).is_ok_and(|mut listing| listing.next().is_none())
}

/// Deletes `dir` if it is [`eligible`] at this moment; warns otherwise or on
/// failure. Callers pass only paths this run created or the journal lists.
fn remove_if_eligible(dir: &Path, marker: &str) {
    if !dir.exists() {
        return;
    }
    if !eligible(dir, marker) {
        eprintln!(
            "warning: left {} in place: it no longer holds {marker}",
            dir.display()
        );
        return;
    }
    if let Err(error) = fs::remove_dir_all(dir) {
        eprintln!("warning: could not delete {}: {error}", dir.display());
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

/// `path` as the filesystem sees it: absolute, each existing prefix made
/// canonical (following symbolic links) before the next component, so a
/// `..` after a link climbs from the link's target, not from its name. The
/// part that does not exist yet is appended as written, `..` folded.
pub(crate) fn resolve(path: &Path) -> Result<PathBuf> {
    let absolute =
        std::path::absolute(path).with_context(|| format!("resolving {}", path.display()))?;
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            other => {
                resolved.push(other);
                if let Ok(canonical) = resolved.canonicalize() {
                    resolved = canonical;
                }
            }
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn export(out: &Path, file: &str) -> Result<()> {
        let places = ExportDir::new(out, &[], None)?;
        places.replace_with(|staging| {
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

    const CLEAN: [&str; 3] = ["out", "out.rge-journal", "out.rge-lock"];

    #[test]
    fn a_failed_build_keeps_the_previous_export_and_a_retry_works() {
        let dir = TestDir::new("export-replace");
        let out = dir.path().join("out");
        export(&out, "first.js").unwrap();
        assert!(out.join("first.js").is_file() && out.join(EXPORT_MARKER).is_file());
        assert!(!out.join(STAGING_MARKER).exists());

        let error = ExportDir::new(&out, &[], None)
            .unwrap()
            .replace_with(|staging| {
                fs::write(staging.join("half.js"), "")?;
                bail!("wasm-bindgen failed")
            })
            .unwrap_err();
        assert!(error.to_string().contains("wasm-bindgen"));
        assert!(out.join("first.js").is_file());
        assert_eq!(siblings(&dir), CLEAN);

        export(&out, "second.js").unwrap();
        assert!(out.join("second.js").is_file() && !out.join("first.js").exists());
        assert_eq!(siblings(&dir), CLEAN);
    }

    #[test]
    fn a_failed_promotion_puts_the_old_export_back() {
        let dir = TestDir::new("export-promote");
        let out = dir.path().join("out");
        export(&out, "first.js").unwrap();
        let places = ExportDir::new(&out, &[], None).unwrap();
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
        assert_eq!(siblings(&dir), CLEAN);
    }

    /// (a) Other exports whose names look like this one's staging or backup
    /// folders are never touched.
    #[test]
    fn look_alike_exports_are_never_touched() {
        let dir = TestDir::new("export-alias");
        export(&dir.path().join("dist"), "dist.js").unwrap();
        export(&dir.path().join("dist.rge-old-preview"), "old.js").unwrap();
        export(&dir.path().join("dist.rge-staging-preview"), "staging.js").unwrap();
        // Another run's staging, marked, but not in this destination's journal.
        dir.write("dist.rge-staging-9-9/.rge-web-staging", b"");
        export(&dir.path().join("dist"), "again.js").unwrap();
        assert!(dir.path().join("dist.rge-old-preview/old.js").is_file());
        assert!(dir
            .path()
            .join("dist.rge-staging-preview/staging.js")
            .is_file());
        assert!(dir.path().join("dist.rge-staging-9-9").is_dir());
        assert!(dir.path().join("dist/again.js").is_file());
    }

    /// (b) A file written into an empty --out during the build is kept, and
    /// the export fails.
    #[test]
    fn files_that_appear_in_the_destination_are_never_deleted() {
        let dir = TestDir::new("export-foreign");
        let out = dir.path().join("out");
        fs::create_dir_all(&out).unwrap();
        let places = ExportDir::new(&out, &[], None).unwrap();
        let error = places
            .replace_with(|staging| {
                fs::write(staging.join("a.js"), "")?;
                // Cargo, say, writes into the folder meanwhile.
                fs::write(out.join("libgame.rlib"), "mine")?;
                Ok(())
            })
            .unwrap_err();
        assert!(error.to_string().contains("not a web export"), "{error}");
        drop(places);
        assert_eq!(fs::read(out.join("libgame.rlib")).unwrap(), b"mine");
        assert!(!out.join("a.js").exists());
        assert_eq!(siblings(&dir), CLEAN);
    }

    /// (c) A swap the journal recorded is recovered; an unrecorded
    /// look-alike backup is not.
    #[test]
    fn an_interrupted_swap_in_the_journal_is_recovered() {
        let dir = TestDir::new("export-recover");
        let out = dir.path().join("out");
        export(&out, "first.js").unwrap();
        let unrecorded = dir.path().join("out.rge-old-0-0");
        export(&unrecorded, "unrecorded.js").unwrap();
        // A run killed after recording and moving the old export aside, and
        // one killed while building.
        let places = ExportDir::new(&out, &[], None).unwrap();
        let backup = dir.path().join("out.rge-old-1-2");
        let staging = dir.path().join("out.rge-staging-3-4");
        places.record(Kind::Backup, &backup).unwrap();
        places.record(Kind::Staging, &staging).unwrap();
        drop(places);
        fs::rename(&out, &backup).unwrap();
        dir.write("out.rge-staging-3-4/.rge-web-staging", b"");
        dir.write("out.rge-staging-3-4/half.js", b"");

        drop(ExportDir::new(&out, &[], None).unwrap());
        assert!(out.join("first.js").is_file());
        assert!(!backup.exists() && !staging.exists());
        assert!(unrecorded.join("unrecorded.js").is_file());
    }

    /// (d) Serving happens after `finish`, which lets another export run.
    #[test]
    fn finish_releases_the_lock() {
        let dir = TestDir::new("export-finish");
        let out = dir.path().join("out");
        let places = ExportDir::new(&out, &[], None).unwrap();
        places
            .replace_with(|staging| Ok(fs::write(staging.join("a.js"), "")?))
            .unwrap();
        let lock_path = dir.path().join("out.rge-lock");
        let other = File::options().write(true).open(&lock_path).unwrap();
        assert!(other.try_lock().is_err(), "the lock is held while building");
        let served = places.finish();
        assert!(other.try_lock().is_ok(), "finish released the lock");
        assert!(served.join("a.js").is_file());
    }

    #[test]
    fn a_second_run_waits_for_the_lock() {
        let dir = TestDir::new("export-lock");
        let out = dir.path().join("out");
        let first = ExportDir::new(&out, &[], None).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let second_out = out.clone();
        let second = std::thread::spawn(move || {
            let places = ExportDir::new(&second_out, &[], None).unwrap();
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

    #[test]
    fn unrelated_folders_are_never_replaced() {
        let dir = TestDir::new("export-unrelated");
        let notes = dir.write("notes/todo.txt", b"keep me");
        let error = ExportDir::new(&dir.path().join("notes"), &[], None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a web export"), "{error}");
        assert!(notes.exists());
        fs::create_dir_all(dir.path().join("empty")).unwrap();
        assert!(ExportDir::new(&dir.path().join("empty"), &[], None).is_ok());
    }

    #[test]
    fn cargos_build_folders_are_refused_but_rge_web_is_not() {
        let dir = TestDir::new("export-target");
        let target = dir.path().join("target");
        for out in [
            target.join("wasm32-unknown-unknown/debug"),
            target.clone(),
            dir.path().to_path_buf(),
        ] {
            let error = ExportDir::new(&out, &[], Some(&target))
                .unwrap_err()
                .to_string();
            assert!(error.contains("target directory"), "{error}");
        }
        assert!(ExportDir::new(&target.join("rge-web/game"), &[], Some(&target)).is_ok());
    }

    #[test]
    fn overlaps_are_refused_whether_or_not_the_source_exists() {
        let dir = TestDir::new("export-overlap");
        // `web/` does not exist: the answer is the same on every run, and
        // nothing is created.
        let web = dir.path().join("pkg-dir/web");
        for _ in 0..2 {
            let error = ExportDir::new(&web.join("dist"), &[&web], None)
                .unwrap_err()
                .to_string();
            assert!(error.contains("overlaps"), "{error}");
            assert!(!web.exists());
        }
        fs::create_dir_all(&web).unwrap();
        for out in [web.join("dist"), dir.path().join("pkg-dir")] {
            let error = ExportDir::new(&out, &[&web], None).unwrap_err().to_string();
            assert!(error.contains("overlaps"), "{error}");
        }
        let relative = dir.path().join("pkg-dir/assets/../web/dist");
        assert!(ExportDir::new(&relative, &[&web], None).is_err());
        assert!(ExportDir::new(&dir.path().join("out"), &[&web], None).is_ok());
    }

    /// (e) `alias/..` climbs from the link's target, as the filesystem does.
    #[cfg(unix)]
    #[test]
    fn a_dot_dot_after_a_link_climbs_from_its_target() {
        let dir = TestDir::new("export-symlink");
        let web = dir.path().join("pkg-dir/web");
        fs::create_dir_all(web.join("sub")).unwrap();
        std::os::unix::fs::symlink(web.join("sub"), dir.path().join("alias")).unwrap();
        let out = dir.path().join("alias/../dist");
        assert_eq!(
            resolve(&out).unwrap(),
            web.canonicalize().unwrap().join("dist")
        );
        let error = ExportDir::new(&out, &[&web], None).unwrap_err().to_string();
        assert!(error.contains("overlaps"), "{error}");
        assert!(!dir.path().join("dist").exists());
    }
}
