//! The export folder, which the tool owns, and how a build replaces its
//! contents (ADR 0103).
//!
//! Like trunk's `dist/` and Cargo's `target/`, the export folder belongs to
//! the tool: **rge empties and rewrites it; don't keep your own files in
//! it.** Everything happens inside it; nothing beside it is created,
//! renamed or deleted.
//!
//! ```text
//! <out>/.rge-export       marker: this folder is an export (a regular file)
//! <out>/.rge-lock         locked by the run writing <out> while it builds
//! <out>/.rge-stage/       the next export, assembled before it replaces the current one
//! <out>/…                 the current export
//! ```
//!
//! A run:
//! 1. resolves `<out>` component by component, following symbolic links
//!    before each `..`, and uses that path for every check and write; refuses
//!    it if it overlaps a folder the export copies from (asset folders, the
//!    `app://` folder, the page's `web/`, the default `assets/` when
//!    discovery applies, existing or not; names compared without regard to
//!    case, see [`within`]) or lies in Cargo's target directory outside a
//!    folder under the command's own folder there (`<target>/rge-web/`,
//!    `<target>/rge-ios/`);
//! 2. requires `<out>` to be missing, empty, or holding the marker as a
//!    regular file, so first use is unambiguous. Steps 1 and 2 write nothing
//!    ([`ExportDir::check`]) and run before the wasm-bindgen preflight and the
//!    build; after the build ([`ExportDir::open`]) step 2 is checked again,
//!    then `<out>` and the marker are created (exclusively, so two first runs
//!    agree);
//! 3. takes the lock (trunk locks its `dist/` the same way), so runs for one
//!    folder take turns; the caller already holds the build lock, which is
//!    always taken first (`lock.rs`); clears a stale stage and builds into
//!    a new one;
//! 4. only when every step succeeded, removes every entry of `<out>` but the
//!    marker, the lock and the stage, moves each stage entry in (renames in
//!    one folder) and removes the empty stage;
//! 5. releases the lock ([`ExportDir::finish`]) before anything long, such
//!    as serving.
//!
//! A failure before step 4 leaves the current export as it was. A failure
//! during step 4 (a Windows handle that denies a deletion, say) names the
//! path, keeps the marker, and the next run replaces the partial export.
//!
//! Removing never follows links: a symbolic link or Windows junction inside
//! the folder (`dist/assets` pointing at shared art) is removed as a link and
//! its target is untouched. Each entry of the folder is removed on its own:
//! links and files directly, folders with std's `fs::remove_dir_all`, which
//! does not follow links even when one is swapped in mid-walk (see
//! [`remove_entry`]). A folder directly inside the export that is another
//! filesystem (a different device id, on Unix) is refused; a mount deeper
//! inside, or a bind mount from the same filesystem, is outside the
//! guarantee: don't mount anything into an export folder.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::lock::lock_file;
#[cfg(test)]
#[cfg(test)]
use crate::web::WEB_FOLDER_IN_TARGET;

/// Marks a folder as an export this tool may empty and rewrite. iOS exports
/// carry the same marker: the ownership rules are the same, and a folder
/// one command exported to may be reused by another.
pub(crate) const EXPORT_MARKER: &str = ".rge-export";
/// Locked while a run builds into the folder.
pub(crate) const LOCK_FILE: &str = ".rge-lock";
/// Where the next export is assembled.
pub(crate) const STAGE_FOLDER: &str = ".rge-stage";

/// The export folder of one run, holding its lock.
#[derive(Debug)]
pub(crate) struct ExportDir {
    /// Resolved: symbolic links followed.
    pub(crate) out: PathBuf,
    /// `<out>/.rge-stage`.
    pub(crate) stage: PathBuf,
    /// Held until [`finish`](Self::finish) or drop.
    _lock: File,
}

impl ExportDir {
    /// Resolves and checks `out`, makes it an export folder if it is new,
    /// and takes its lock. `target_dir` is Cargo's target directory.
    #[cfg(test)]
    pub(crate) fn new(out: &Path, sources: &[&Path], target_dir: Option<&Path>) -> Result<Self> {
        Self::open(Self::check(out, sources, target_dir, WEB_FOLDER_IN_TARGET)?)
    }

    /// Every check on `out` that needs no write: resolution, overlaps, the
    /// target directory and first use. Returns the resolved path for
    /// [`open`](Self::open). Runs before the slow preflight and build, so a
    /// refused or failed run creates nothing.
    pub(crate) fn check(
        out: &Path,
        sources: &[&Path],
        target_dir: Option<&Path>,
        folder_in_target: &str,
    ) -> Result<PathBuf> {
        let out = resolve(out)?;
        if out.parent().is_none() {
            bail!("{} cannot be an export folder", out.display());
        }
        for source in sources {
            let source = resolve(source)?;
            if overlap(&out, &source) {
                bail!(
                    "the export folder {} overlaps {}, which it copies from; choose another --out",
                    out.display(),
                    source.display()
                );
            }
        }
        if let Some(target_dir) = target_dir {
            let target_dir = resolve(target_dir)?;
            let tool_folder = target_dir.join(folder_in_target);
            // The command's folder itself is shared by every package: only
            // folders under it are exports. The lock folder (`lock.rs`) is
            // no command's folder, so it is refused like the rest of Cargo's.
            if overlap(&out, &target_dir)
                && !(within(&out, &tool_folder)
                    && out.components().count() > tool_folder.components().count())
            {
                bail!(
                    "{} is in Cargo's target directory, where Cargo writes its own files; use a folder under {} or outside it",
                    out.display(),
                    tool_folder.display()
                );
            }
        }

        check_first_use(&out)?;
        Ok(out)
    }

    /// Makes `out` (from [`check`](Self::check)) an export folder if it is
    /// new, and takes its lock. First use is checked again: the folder may
    /// have changed during the build.
    pub(crate) fn open(out: PathBuf) -> Result<Self> {
        check_first_use(&out)?;
        fs::create_dir_all(&out).with_context(|| format!("creating {}", out.display()))?;
        let marker = out.join(EXPORT_MARKER);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker)
        {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if !is_regular_file(&marker)? {
                    bail!(
                        "{} is not a regular file; refusing to use this folder",
                        marker.display()
                    );
                }
            }
            Err(error) => {
                return Err(error).with_context(|| format!("writing {}", marker.display()))
            }
        }
        let lock = lock_file(&out.join(LOCK_FILE), "another export to the same folder")?;
        let stage = out.join(STAGE_FOLDER);
        refuse_link(&stage)?;
        Ok(Self {
            out,
            stage,
            _lock: lock,
        })
    }

    /// Folders a copy must never descend into.
    pub(crate) fn avoid(&self) -> Vec<PathBuf> {
        vec![self.out.clone()]
    }

    /// Releases the lock and returns the export's path.
    pub(crate) fn finish(self) -> PathBuf {
        self.out
    }

    /// Builds the next export with `build` in the stage, then moves it into
    /// the folder. A failure in `build` leaves the current export as it was.
    pub(crate) fn replace_with(&self, build: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
        if fs::symlink_metadata(&self.stage).is_ok() {
            remove_entry(&self.stage, &self.out)
                .with_context(|| format!("clearing the stale {}", self.stage.display()))?;
        }
        fs::create_dir(&self.stage)
            .with_context(|| format!("creating {}", self.stage.display()))?;
        if let Err(error) = build(&self.stage) {
            if let Err(cleanup) = remove_entry(&self.stage, &self.out) {
                eprintln!("warning: {cleanup:#}");
            }
            return Err(error);
        }
        self.finalize()
    }

    /// Replaces the folder's contents with the stage's.
    fn finalize(&self) -> Result<()> {
        let reserved = [EXPORT_MARKER, LOCK_FILE, STAGE_FOLDER];
        for item in
            fs::read_dir(&self.out).with_context(|| format!("listing {}", self.out.display()))?
        {
            let item = item.with_context(|| format!("listing {}", self.out.display()))?;
            if reserved.iter().any(|name| item.file_name() == *name) {
                continue;
            }
            remove_entry(&item.path(), &self.out).with_context(|| {
                format!(
                    "replacing the export in {} (the next run finishes it)",
                    self.out.display()
                )
            })?;
        }
        for item in fs::read_dir(&self.stage)
            .with_context(|| format!("listing {}", self.stage.display()))?
        {
            let item = item.with_context(|| format!("listing {}", self.stage.display()))?;
            let to = self.out.join(item.file_name());
            fs::rename(item.path(), &to).with_context(|| {
                format!(
                    "moving {} to {} (the next run finishes it)",
                    item.path().display(),
                    to.display()
                )
            })?;
        }
        fs::remove_dir(&self.stage).with_context(|| format!("removing {}", self.stage.display()))
    }
}

/// Removes one entry of the export folder (`path`, directly inside `root`)
/// without following links. A link (or Windows junction) is removed as a
/// link and a file as a file; a folder goes to `fs::remove_dir_all`, after
/// refusing one on another device than `root` (a mounted filesystem).
///
/// Not a walk of our own: checking an entry and then reopening it by path
/// races with another process swapping a folder for a link. std's
/// `remove_dir_all` was hardened against exactly that (CVE-2022-21658, Rust
/// 1.58.1); in the toolchain read for this (1.96.1) it walks with
/// `openat(O_NOFOLLOW | O_DIRECTORY)`, `fdopendir` and `unlinkat` on Unix
/// (`sys/fs/unix.rs`) and with handle-relative `NtOpenFile` without
/// reparsing (`FILE_OPEN_REPARSE_POINT`, `OBJ_DONT_REPARSE`) on Windows
/// (`sys/fs/windows/remove_dir_all.rs`), and its docs state the protection
/// on all platforms but Redox and Miri. It does cross a filesystem mounted
/// deeper inside a folder, so only this top-level entry is checked for
/// that; a deeper mount is outside the guarantee.
fn remove_entry(path: &Path, root: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).with_context(|| format!("reading {}", path.display()))?;
    let kind = meta.file_type();
    if kind.is_symlink() {
        // A link to a folder is a directory entry on Windows.
        return fs::remove_file(path)
            .or_else(|_| fs::remove_dir(path))
            .with_context(|| format!("removing the link {}", path.display()));
    }
    if !kind.is_dir() {
        return fs::remove_file(path).with_context(|| format!("removing {}", path.display()));
    }
    refuse_other_device(path, &meta, root)?;
    fs::remove_dir_all(path).with_context(|| format!("removing {}", path.display()))
}

#[cfg(unix)]
fn refuse_other_device(path: &Path, meta: &fs::Metadata, root: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let root_device = fs::metadata(root)
        .with_context(|| format!("reading {}", root.display()))?
        .dev();
    if meta.dev() != root_device {
        bail!(
            "{} is another filesystem mounted in the export folder; unmount it, the export folder must hold only its own files",
            path.display()
        );
    }
    Ok(())
}

#[cfg(not(unix))]
fn refuse_other_device(_path: &Path, _meta: &fs::Metadata, _root: &Path) -> Result<()> {
    // Windows mount points are reparse points, removed above as links.
    Ok(())
}

/// Before writing anything, `out` must be missing, empty, or already an
/// export (holding the marker as a regular file).
fn check_first_use(out: &Path) -> Result<()> {
    match fs::symlink_metadata(out) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| format!("reading {}", out.display())),
        Ok(meta) if !meta.is_dir() => {
            bail!("{} is not a folder", out.display())
        }
        Ok(_) => {
            let empty = fs::read_dir(out)
                .with_context(|| format!("reading {}", out.display()))?
                .next()
                .is_none();
            if !empty && !is_regular_file(&out.join(EXPORT_MARKER))? {
                bail!(
                        "{} holds files and is not a web export; rge empties and rewrites its export folder, so choose an empty or new --out",
                        out.display()
                    );
            }
        }
    }
    Ok(())
}

/// Whether `path` is a regular file, not a link or folder. Missing is false.
fn is_regular_file(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.file_type().is_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
    }
}

/// Refuses a link where the tool keeps its own files.
fn refuse_link(path: &Path) -> Result<()> {
    if fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) {
        bail!(
            "{} is a link; the export folder's own files must be real",
            path.display()
        );
    }
    Ok(())
}

/// Whether either path lies within the other, see [`within`].
fn overlap(a: &Path, b: &Path) -> bool {
    within(a, b) || within(b, a)
}

/// Whether `path` lies within `base` (or is it), comparing each component
/// without regard to case. The part of a path that does not exist yet is
/// compared as written, and on a case-insensitive volume (macOS and Windows
/// by default) `Assets/dist` is inside a missing `assets/`. On a
/// case-sensitive filesystem this also refuses a folder whose name differs
/// from an input's only in case: harmless, and the same answer everywhere.
pub(crate) fn within(path: &Path, base: &Path) -> bool {
    let mut path = path.components();
    base.components().all(|base| {
        path.next().is_some_and(|component| {
            component.as_os_str().to_string_lossy().to_lowercase()
                == base.as_os_str().to_string_lossy().to_lowercase()
        })
    })
}

/// `path` as the filesystem sees it: absolute, each existing prefix made
/// canonical (following symbolic links) before the next component, so a
/// `..` after a link climbs from the link's target, not from its name. The
/// part that does not exist yet is appended as written, `..` folded.
///
/// On Windows, `dunce` drops the `\\?\` prefix std's canonical paths carry
/// whenever the path can be written without it: these paths reach Cargo,
/// wasm-bindgen, messages and the browser, and many tools (Java's
/// `apksigner`, `.bat` wrappers) reject the prefix. Every canonical path in
/// this crate goes through `dunce`, so comparisons see one form.
pub(crate) fn resolve(path: &Path) -> Result<PathBuf> {
    let absolute =
        std::path::absolute(path).with_context(|| format!("resolving {}", path.display()))?;
    let mut resolved = PathBuf::new();
    for component in dunce::simplified(&absolute).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            other => {
                resolved.push(other);
                if let Ok(canonical) = dunce::canonicalize(&resolved) {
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

    fn export(out: &Path, files: &[(&str, &str)]) -> Result<()> {
        ExportDir::new(out, &[], None)?.replace_with(|stage| {
            for (name, text) in files {
                let path = stage.join(name);
                fs::create_dir_all(path.parent().unwrap())?;
                fs::write(path, text)?;
            }
            Ok(())
        })
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|item| item.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_folder_with_other_files_is_refused_and_nothing_written() {
        let dir = TestDir::new("export-foreign");
        dir.write("notes/todo.txt", b"keep me");
        let error = ExportDir::new(&dir.path().join("notes"), &[], None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a web export"), "{error}");
        assert_eq!(listing(&dir.path().join("notes")), ["todo.txt"]);
    }

    #[test]
    fn the_first_run_creates_the_marker_and_the_lock() {
        let dir = TestDir::new("export-first");
        let out = dir.path().join("out");
        export(&out, &[("index.html", "page")]).unwrap();
        assert_eq!(listing(&out), [EXPORT_MARKER, LOCK_FILE, "index.html"]);
        // An empty folder is taken as well.
        fs::create_dir_all(dir.path().join("empty")).unwrap();
        export(&dir.path().join("empty"), &[]).unwrap();
        assert!(dir.path().join("empty").join(EXPORT_MARKER).is_file());
        // Nothing appears beside it.
        assert_eq!(listing(dir.path()), ["empty", "out"]);
    }

    #[test]
    fn a_rebuild_replaces_the_contents_and_a_failure_keeps_them() {
        let dir = TestDir::new("export-replace");
        let out = dir.path().join("out");
        export(&out, &[("old.js", "old"), ("pkg/game.js", "1")]).unwrap();

        let error = ExportDir::new(&out, &[], None)
            .unwrap()
            .replace_with(|stage| {
                fs::write(stage.join("half.js"), "")?;
                bail!("wasm-bindgen failed")
            })
            .unwrap_err();
        assert!(error.to_string().contains("wasm-bindgen"));
        assert_eq!(fs::read(out.join("old.js")).unwrap(), b"old");
        assert_eq!(fs::read(out.join("pkg/game.js")).unwrap(), b"1");
        assert!(!out.join(STAGE_FOLDER).exists() && !out.join("half.js").exists());

        export(&out, &[("pkg/game.js", "2")]).unwrap();
        assert_eq!(listing(&out), [EXPORT_MARKER, LOCK_FILE, "pkg"]);
        assert_eq!(fs::read(out.join("pkg/game.js")).unwrap(), b"2");
    }

    #[test]
    fn a_stale_stage_is_cleared() {
        let dir = TestDir::new("export-stale");
        let out = dir.path().join("out");
        export(&out, &[("a.js", "")]).unwrap();
        fs::create_dir_all(out.join(STAGE_FOLDER).join("leftover")).unwrap();
        export(&out, &[("b.js", "")]).unwrap();
        assert_eq!(listing(&out), [EXPORT_MARKER, LOCK_FILE, "b.js"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_folder_inside_an_export_is_unlinked_and_its_target_kept() {
        let dir = TestDir::new("export-link");
        let shared = dir.write("shared-art/hero.png", b"art");
        let out = dir.path().join("out");
        export(&out, &[("index.html", "")]).unwrap();
        std::os::unix::fs::symlink(dir.path().join("shared-art"), out.join("assets")).unwrap();
        std::os::unix::fs::symlink(&shared, out.join("hero.png")).unwrap();
        // Deeper inside a folder: std's remove_dir_all unlinks it too.
        fs::create_dir_all(out.join("pkg")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("shared-art"), out.join("pkg/art")).unwrap();
        export(&out, &[("index.html", "")]).unwrap();
        assert!(fs::symlink_metadata(out.join("assets")).is_err());
        assert!(!out.join("pkg").exists());
        assert_eq!(fs::read(&shared).unwrap(), b"art");
    }

    #[cfg(unix)]
    #[test]
    fn links_in_place_of_the_tools_own_files_are_refused() {
        for name in [EXPORT_MARKER, LOCK_FILE, STAGE_FOLDER] {
            let dir = TestDir::new("export-own-links");
            let target = dir.write("elsewhere/file", b"keep");
            let out = dir.path().join("out");
            export(&out, &[]).unwrap();
            let own = out.join(name);
            let _ = fs::remove_file(&own);
            let target = if name == STAGE_FOLDER {
                target.parent().unwrap().to_path_buf()
            } else {
                target
            };
            std::os::unix::fs::symlink(&target, &own).unwrap();
            let refused =
                ExportDir::new(&out, &[], None).and_then(|places| places.replace_with(|_| Ok(())));
            assert!(refused.is_err(), "{name} as a link was accepted");
            assert_eq!(
                fs::read(dir.path().join("elsewhere/file")).unwrap(),
                b"keep"
            );
        }
    }

    /// Serving happens after `finish`, which lets another export run.
    #[test]
    fn finish_releases_the_lock() {
        let dir = TestDir::new("export-finish");
        let out = dir.path().join("out");
        let places = ExportDir::new(&out, &[], None).unwrap();
        let other = File::options()
            .write(true)
            .open(out.join(LOCK_FILE))
            .unwrap();
        assert!(other.try_lock().is_err(), "the lock is held while building");
        let served = places.finish();
        assert!(other.try_lock().is_ok(), "finish released the lock");
        assert_eq!(served, dunce::canonicalize(&out).unwrap());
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
            places
                .replace_with(|stage| Ok(fs::write(stage.join("b.js"), "")?))
                .unwrap();
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(receiver.try_recv().is_err(), "the lock was not held");
        first
            .replace_with(|stage| Ok(fs::write(stage.join("a.js"), "")?))
            .unwrap();
        drop(first);
        second.join().unwrap();
        receiver.recv().unwrap();
        assert_eq!(listing(&out), [EXPORT_MARKER, LOCK_FILE, "b.js"]);
    }

    /// The checks write nothing, so a run that stops after them (a refused
    /// folder, a failed wasm-bindgen preflight) leaves nothing behind.
    #[test]
    fn checking_creates_nothing() {
        let dir = TestDir::new("export-check");
        let out = dir.path().join("deep/er/out");
        let resolved = ExportDir::check(&out, &[], None, WEB_FOLDER_IN_TARGET).unwrap();
        assert!(!dir.path().join("deep").exists());
        // A default `assets/` that does not exist yet is still an input.
        let assets = dir.path().join("pkg/assets");
        for _ in 0..2 {
            let error =
                ExportDir::check(&assets.join("dist"), &[&assets], None, WEB_FOLDER_IN_TARGET)
                    .unwrap_err()
                    .to_string();
            assert!(error.contains("overlaps"), "{error}");
            assert!(!dir.path().join("pkg").exists());
        }
        ExportDir::open(resolved).unwrap();
        assert!(out.join(EXPORT_MARKER).is_file());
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
        // The command's folder itself is shared by every package, and the
        // build lock's folder belongs to no command.
        for shared in ["rge-web", "rge", "rge/game"] {
            let error = ExportDir::new(&target.join(shared), &[], Some(&target))
                .unwrap_err()
                .to_string();
            assert!(error.contains("target directory"), "{error}");
        }
        assert!(ExportDir::new(&target.join("rge-web/game"), &[], Some(&target)).is_ok());
        // Each command writes under its own folder.
        assert!(
            ExportDir::check(&target.join("rge-ios/game"), &[], Some(&target), "rge-ios").is_ok()
        );
        assert!(
            ExportDir::check(&target.join("rge-web/game"), &[], Some(&target), "rge-ios").is_err()
        );
    }

    #[test]
    fn overlaps_are_refused_whether_or_not_the_source_exists() {
        let dir = TestDir::new("export-overlap");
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
        // A case-insensitive volume would put these inside the inputs.
        let assets = dir.path().join("pkg-dir/assets");
        for (out, source) in [
            (dir.path().join("pkg-dir/Web/dist"), &web),
            (dir.path().join("pkg-dir/Assets/dist"), &assets),
            (dir.path().join("PKG-DIR"), &assets),
        ] {
            let error = ExportDir::check(&out, &[source], None, WEB_FOLDER_IN_TARGET)
                .unwrap_err()
                .to_string();
            assert!(error.contains("overlaps"), "{error}");
        }
        // A file the run reads (a signing profile) may not be inside the
        // folder, or its stage, which promotion empties.
        let out = dir.path().join("out");
        for profile in [out.join("dev.mobileprovision"), out.join(".rge-stage/p")] {
            let error = ExportDir::check(&out, &[&profile], None, WEB_FOLDER_IN_TARGET)
                .unwrap_err()
                .to_string();
            assert!(error.contains("overlaps"), "{error}");
        }
        let relative = dir.path().join("pkg-dir/assets/../web/dist");
        assert!(ExportDir::new(&relative, &[&web], None).is_err());
        assert!(ExportDir::new(&dir.path().join("out"), &[&web], None).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn resolved_paths_carry_no_verbatim_prefix() {
        let dir = TestDir::new("export-verbatim");
        for path in [dir.path().to_path_buf(), dir.path().join("missing/child")] {
            let resolved = resolve(&path).unwrap();
            assert!(
                !resolved.to_string_lossy().starts_with(r"\\?\"),
                "{}",
                resolved.display()
            );
        }
    }

    /// `alias/..` climbs from the link's target, as the filesystem does.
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
            dunce::canonicalize(&web).unwrap().join("dist")
        );
        let error = ExportDir::new(&out, &[&web], None).unwrap_err().to_string();
        assert!(error.contains("overlaps"), "{error}");
        assert!(!dir.path().join("dist").exists());
    }
}
