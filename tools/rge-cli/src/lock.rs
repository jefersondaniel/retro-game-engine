//! Advisory file locks that make concurrent runs take turns (ADR 0103).
//!
//! Two locks, always taken in this order, so no two runs wait on each other:
//!
//! 1. the **build lock**, `<target>/rge-web/.build-lock` ([`BuildLock`]):
//!    Cargo writes a package's artifact (`<target>/<triple>/<profile>/game.wasm`)
//!    to one path for every build, and Cargo's own lock only covers the
//!    build itself. Between one run's build and its reading of the artifact,
//!    another run's build could overwrite it, and the first run would export
//!    the second's code. So a run holds the build lock from before
//!    `cargo build` until it has read the artifact (for the web export, until
//!    wasm-bindgen has written its output into the stage; for an iOS app,
//!    until the executable is copied and the bundle signed);
//! 2. the export folder's lock, `<out>/.rge-lock` (`export_dir.rs`), taken
//!    while holding the build lock and released before it.
//!
//! A run takes the export lock only while holding the build lock, and never
//! takes the build lock again once it has released it (`cargo rge ios`
//! keeps the export lock while installing, after the build lock is gone),
//! so no two runs wait on each other in a cycle. `cargo rge apk`
//! takes the same build lock the same way, from before its builds until the
//! libraries are in the APK, then its work folder's lock; `cargo rge ios`
//! from before its build until the executable is in the bundle. Both are
//! `std::fs::File::lock`: released when the file is closed,
//! including when the process dies, so a crash leaves no stale lock.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::path::Path;

use anyhow::{bail, Context, Result};

/// The build lock's file, in the tool's own folder of Cargo's target
/// directory.
pub(crate) const BUILD_LOCK: &str = ".build-lock";
/// The tool's own folder of Cargo's target directory, where exports go by
/// default.
pub(crate) const TOOL_FOLDER_IN_TARGET: &str = "rge-web";

/// Held from before a build until its artifact has been read.
#[derive(Debug)]
pub(crate) struct BuildLock {
    _file: File,
}

impl BuildLock {
    /// Takes the build lock of Cargo target directory `target_dir`, waiting
    /// for another run that holds it.
    pub(crate) fn acquire(target_dir: &Path) -> Result<Self> {
        let folder = target_dir.join(TOOL_FOLDER_IN_TARGET);
        fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
        let file = lock_file(
            &folder.join(BUILD_LOCK),
            "another build in the same target directory",
        )?;
        Ok(Self { _file: file })
    }
}

/// Opens `path`, creating it if missing, and locks it exclusively, waiting
/// (after saying so) for `holder` to release it. Refuses a link or anything
/// but a regular file, so a lock never opens a file elsewhere.
pub(crate) fn lock_file(path: &Path, holder: &str) -> Result<File> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.file_type().is_file() => bail!(
            "{} is not a regular file; refusing to lock it",
            path.display()
        ),
        _ => {}
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => return Ok(file),
        Err(TryLockError::WouldBlock) => {
            eprintln!("waiting for {holder} ({})", path.display());
        }
        Err(TryLockError::Error(error)) => {
            return Err(error).with_context(|| format!("locking {}", path.display()));
        }
    }
    file.lock()
        .with_context(|| format!("locking {}", path.display()))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn a_second_build_waits_for_the_first() {
        let dir = TestDir::new("build-lock");
        let target = dir.path().join("target");
        let first = BuildLock::acquire(&target).unwrap();
        assert!(target
            .join(TOOL_FOLDER_IN_TARGET)
            .join(BUILD_LOCK)
            .is_file());
        let (sender, receiver) = std::sync::mpsc::channel();
        let second_target = target.clone();
        let second = std::thread::spawn(move || {
            let lock = BuildLock::acquire(&second_target).unwrap();
            sender.send(()).unwrap();
            drop(lock);
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(receiver.try_recv().is_err(), "the build lock was not held");
        drop(first);
        second.join().unwrap();
        receiver.recv().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_the_build_lock_is_refused() {
        let dir = TestDir::new("build-lock-link");
        let elsewhere = dir.write("elsewhere.txt", b"keep");
        let folder = dir.path().join("target").join(TOOL_FOLDER_IN_TARGET);
        fs::create_dir_all(&folder).unwrap();
        std::os::unix::fs::symlink(&elsewhere, folder.join(BUILD_LOCK)).unwrap();
        let error = BuildLock::acquire(&dir.path().join("target"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a regular file"), "{error}");
        assert_eq!(fs::read(&elsewhere).unwrap(), b"keep");
    }
}
