//! Threaded asset loading for hosts with OS threads (native desktop,
//! Android, iOS, and libretro).
//!
//! The game thread only drains completions in `Assets::prepare`. Worker
//! threads take requests, answer them against the host's blocking sources
//! (`loading::serve_request`: reads, ranged reads, probes, listings, and
//! mounted game sources), decode, and send `CompletedLoad`s back. Dropping
//! the pool stops and joins every worker, which libretro needs because the
//! frontend may unload the core's code afterwards. Drop `Assets` first: a
//! worker can be waiting on an owner-thread dependency reservation, which
//! `Assets` releases when it closes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex};
use std::thread::{Builder as ThreadBuilder, JoinHandle};
use std::time::Duration;

use super::threads::receive_within;
use crate::loading::{serve_request, ServedSources};
use crate::{
    AssetSource, CompletedLoadTx, LoadDependencyRequester, LoadDeps, LoadRequestRx, Result,
};

/// Threads each pool starts: one can block on a large read while the other
/// keeps small loads moving.
pub const LOAD_WORKERS: usize = 2;

/// The sources a host serves requests from.
#[derive(Clone)]
pub struct HostSources {
    /// The game's own content.
    pub content: Arc<dyn AssetSource>,
    /// `user://`, where the host has player content.
    pub user: Option<Arc<dyn AssetSource>>,
    /// `app://`, where the host has files shipped with the program.
    pub app: Option<Arc<dyn AssetSource>>,
}

impl HostSources {
    fn served(&self) -> ServedSources<'_> {
        ServedSources {
            content: self.content.as_ref(),
            user: self.user.as_deref(),
            app: self.app.as_deref(),
        }
    }
}

pub struct LoadWorkerPool {
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl LoadWorkerPool {
    /// Finish game construction before starting any worker that can request
    /// an owner-thread reservation; requests queued meanwhile wait.
    pub fn start_after<T>(
        initialize: impl FnOnce() -> Result<T>,
        name: &str,
        requests: LoadRequestRx,
        completions: CompletedLoadTx,
        deps: Arc<dyn LoadDependencyRequester>,
        sources: HostSources,
    ) -> Result<(T, Self)> {
        let value = initialize()?;
        let pool = Self::start(name, requests, completions, deps, sources)?;
        Ok((value, pool))
    }

    pub fn start(
        name: &str,
        requests: LoadRequestRx,
        completions: CompletedLoadTx,
        deps: Arc<dyn LoadDependencyRequester>,
        sources: HostSources,
    ) -> Result<Self> {
        let requests = Arc::new(Mutex::new(requests));
        let stop = Arc::new(AtomicBool::new(false));
        let mut workers = Vec::with_capacity(LOAD_WORKERS);
        // No worker may consume a queued request until every spawn succeeds.
        // A partial startup failure must not join a loader blocked on an
        // owner-thread dependency reservation.
        let startup_guard = requests.lock().expect("new request receiver");

        for worker_index in 0..LOAD_WORKERS {
            let requests = Arc::clone(&requests);
            let completions = completions.clone();
            let deps = Arc::clone(&deps);
            let worker_stop = Arc::clone(&stop);
            let sources = sources.clone();
            let worker = ThreadBuilder::new()
                .name(format!("{name}-load-worker-{worker_index}"))
                .spawn(move || {
                    while !worker_stop.load(Ordering::Relaxed) {
                        let request = {
                            let Ok(receiver) = requests.lock() else {
                                break;
                            };
                            if worker_stop.load(Ordering::Relaxed) {
                                break;
                            }
                            receive_within(&receiver, Duration::from_millis(25))
                        };
                        let request = match request {
                            Ok(request) => request,
                            Err(RecvTimeoutError::Timeout) => continue,
                            Err(RecvTimeoutError::Disconnected) => break,
                        };
                        let completed = serve_request(
                            &request,
                            sources.served(),
                            LoadDeps::new(request.path.clone(), Arc::clone(&deps)),
                        );
                        if completions.send(completed).is_err() {
                            break;
                        }
                    }
                });
            match worker {
                Ok(worker) => workers.push(worker),
                Err(error) => {
                    stop.store(true, Ordering::Relaxed);
                    drop(startup_guard);
                    for worker in workers {
                        join_with_warning(worker);
                    }
                    anyhow::bail!(
                        "{name} asset load worker {worker_index} failed to start: {error}"
                    );
                }
            }
        }

        drop(startup_guard);
        Ok(Self { stop, workers })
    }
}

impl Drop for LoadWorkerPool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for worker in self.workers.drain(..) {
            join_with_warning(worker);
        }
    }
}

fn join_with_warning(worker: JoinHandle<()>) {
    let name = worker.thread().name().unwrap_or("load worker").to_owned();
    if let Err(panic) = worker.join() {
        let message = panic
            .downcast_ref::<&str>()
            .map(|message| message.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "non-string panic".to_owned());
        log::warn!(
            "{name} panicked during shutdown: {message}. Background asset loads may have ended early."
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::sources::DirectorySource;
    use crate::host::RuntimeBuilder;
    use crate::{Asset, AssetPath, AssetPathCase, Loader, StreamPayload};

    #[test]
    fn failed_game_initialization_never_starts_dependency_workers() {
        struct Data;
        impl Asset for Data {}
        struct DependencyLoader(Arc<AtomicBool>);
        impl Loader for DependencyLoader {
            type Output = Data;
            fn extensions(&self) -> &'static [&'static str] {
                &["toml"]
            }
            fn load(&self, _: StreamPayload, deps: &LoadDeps) -> Result<Data> {
                self.0.store(true, Ordering::Relaxed);
                deps.load_image(AssetPath::root("pending.png"))?;
                Ok(Data)
            }
        }
        let mut builder = RuntimeBuilder::new().unwrap();
        let mut assets = builder.take_assets().unwrap();
        let entered = Arc::new(AtomicBool::new(false));
        assets
            .register_loader(DependencyLoader(entered.clone()))
            .unwrap();
        let channels = assets.load_channels().unwrap();
        let requester = assets.dependency_requester();
        let sources = HostSources {
            content: Arc::new(DirectorySource::new(".", AssetPathCase::Exact)),
            user: None,
            app: None,
        };
        let result = LoadWorkerPool::start_after(
            || -> Result<()> {
                assets.load::<Data>("Cargo.toml");
                // Exceed the dependency broker capacity: root submission must
                // still be safe before the worker pool exists.
                for index in 0..128 {
                    assets.load_image(&format!("queued-{index}.png"));
                }
                anyhow::bail!("game initialization failed")
            },
            "test",
            channels.requests,
            channels.completions,
            requester,
            sources,
        );
        assert!(matches!(result, Err(error) if error.to_string() == "game initialization failed"));
        assert!(!entered.load(Ordering::Relaxed));
        // Assets is intentionally alive until after the failed start returns.
        drop(assets);
    }
}
