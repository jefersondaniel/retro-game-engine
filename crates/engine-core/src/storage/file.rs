//! `FileStorage`: one file per key under `<root>/<storage id>/`.
//!
//! Used by the native desktop host (OS user-data directory) and libretro
//! (frontend save directory); games can also point it at their own root.
//! Keys are restricted to portable file-name characters by `Storage`, so a key
//! maps directly to `<key>.bin`. Each write goes to `<key>.bin.tmp`, is synced,
//! and is renamed over the old file, so a crash leaves either the old or the
//! new value, never a torn one. Writes run on a background thread; the startup
//! load reads synchronously because it happens before the first frame.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::task::Poll;

use super::backend::{StorageBackend, StorageChange, StorageChanges, StoredEntries};

const VALUE_EXTENSION: &str = "bin";

/// Saves each key as a file under `<root>/<storage id>/`, writing atomically
/// on a background thread. The native desktop, Android, iOS, and libretro hosts use
/// it by default;
/// return one from `Game::storage()` to choose a different root.
pub struct FileStorage {
    root: PathBuf,
    dir: Option<PathBuf>,
    loaded: Option<anyhow::Result<StoredEntries>>,
    worker: Option<Worker>,
    write_result: Option<Receiver<anyhow::Result<()>>>,
}

struct Worker {
    jobs: Sender<(PathBuf, StorageChanges, Sender<anyhow::Result<()>>)>,
}

impl FileStorage {
    /// Store data in `<root>/<storage id>/`. The directory is created on the
    /// first write.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            dir: None,
            loaded: None,
            worker: None,
            write_result: None,
        }
    }

    fn worker(&mut self) -> anyhow::Result<&Worker> {
        if self.worker.is_none() {
            let (jobs, receiver) = mpsc::channel();
            std::thread::Builder::new()
                .name("engine-storage".to_owned())
                .spawn(move || run_worker(receiver))?;
            self.worker = Some(Worker { jobs });
        }
        Ok(self.worker.as_ref().expect("worker was just created"))
    }
}

impl StorageBackend for FileStorage {
    fn start_load(&mut self, id: &str) -> anyhow::Result<()> {
        let dir = self.root.join(id);
        self.loaded = Some(read_entries(&dir));
        self.dir = Some(dir);
        Ok(())
    }

    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>> {
        match self.loaded.take() {
            Some(result) => Poll::Ready(result),
            None => Poll::Ready(Err(anyhow::anyhow!("storage load was not started"))),
        }
    }

    fn start_write(&mut self, changes: StorageChanges) -> anyhow::Result<()> {
        let dir = self
            .dir
            .clone()
            .ok_or_else(|| anyhow::anyhow!("storage write before load"))?;
        let (result_tx, result_rx) = mpsc::channel();
        self.worker()?
            .jobs
            .send((dir, changes, result_tx))
            .map_err(|_| anyhow::anyhow!("storage worker thread stopped"))?;
        self.write_result = Some(result_rx);
        Ok(())
    }

    fn poll_write(&mut self) -> Poll<anyhow::Result<()>> {
        let Some(result) = &self.write_result else {
            return Poll::Ready(Ok(()));
        };
        match result.try_recv() {
            Ok(result) => {
                self.write_result = None;
                Poll::Ready(result)
            }
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => {
                self.write_result = None;
                Poll::Ready(Err(anyhow::anyhow!("storage worker thread stopped")))
            }
        }
    }
}

fn run_worker(jobs: Receiver<(PathBuf, StorageChanges, Sender<anyhow::Result<()>>)>) {
    for (dir, changes, result) in jobs {
        let _ = result.send(write_changes(&dir, &changes));
    }
}

fn read_entries(dir: &Path) -> anyhow::Result<StoredEntries> {
    let mut entries = StoredEntries::new();
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        // First run: nothing saved yet. The PlayStation Vita's C library says "not a
        // directory" of a folder that isn't there, so the folder itself is asked for too.
        Err(error)
            if error.kind() == io::ErrorKind::NotFound || matches!(dir.try_exists(), Ok(false)) =>
        {
            return Ok(entries)
        }
        Err(error) => return Err(anyhow::anyhow!("reading {}: {error}", dir.display())),
    };
    for entry in listing {
        let path = entry?.path();
        // Skip temp files and anything not written by this backend.
        if path.extension().and_then(|ext| ext.to_str()) != Some(VALUE_EXTENSION) {
            continue;
        }
        let Some(key) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let value = fs::read(&path)
            .map_err(|error| anyhow::anyhow!("reading {}: {error}", path.display()))?;
        entries.push(key, value);
    }
    Ok(entries)
}

fn write_changes(dir: &Path, changes: &StorageChanges) -> anyhow::Result<()> {
    fs::create_dir_all(dir)
        .map_err(|error| anyhow::anyhow!("creating {}: {error}", dir.display()))?;
    for change in changes {
        let path = dir.join(format!("{}.{VALUE_EXTENSION}", change.key()));
        match change {
            StorageChange::Set { value, .. } => write_atomically(&path, value)
                .map_err(|error| anyhow::anyhow!("writing {}: {error}", path.display()))?,
            StorageChange::Remove { .. } => match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(anyhow::anyhow!("removing {}: {error}", path.display())),
            },
        }
    }
    Ok(())
}

fn write_atomically(path: &Path, value: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("{VALUE_EXTENSION}.tmp"));
    let mut file = fs::File::create(&temp)?;
    file.write_all(value)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp, path)
}
