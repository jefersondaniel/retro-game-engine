//! Native load worker pool.
//!
//! The game thread only drains request notifications and subsystem prepares.
//! Worker threads own blocking reads plus framework decode calls, then deliver
//! pure Rust `CompletedLoad` values through the existing asset channel. Desktop
//! reads files under the current directory, iOS under the `.app` bundle, and
//! Android reads the same relative paths from the APK `assets/` directory. All
//! apply the same path rules.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc::RecvTimeoutError, Arc, Mutex};
use std::thread::{Builder as ThreadBuilder, JoinHandle};
use std::time::Duration;

use engine_core::{
    decode_load_request_with_deps, CompletedLoad, CompletedLoadTx, LoadDependencyRequester,
    LoadDeps, LoadRequestRx,
};

use super::diagnostics::join_worker_with_warning;

const DEFAULT_WORKERS: usize = 2;

pub(crate) struct NativeLoadWorkerPool {
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl NativeLoadWorkerPool {
    /// Finish game construction before starting any worker that can request an
    /// owner-thread reservation. Queued asset requests remain unbounded here.
    pub(crate) fn start_after<T>(
        initialize: impl FnOnce() -> anyhow::Result<T>,
        requests: LoadRequestRx,
        completions: CompletedLoadTx,
        deps: Arc<dyn LoadDependencyRequester>,
    ) -> anyhow::Result<(T, Self)> {
        let value = initialize()?;
        let pool = Self::start(requests, completions, deps)?;
        Ok((value, pool))
    }

    pub(crate) fn start(
        requests: LoadRequestRx,
        completions: CompletedLoadTx,
        deps: Arc<dyn LoadDependencyRequester>,
    ) -> anyhow::Result<Self> {
        let root = asset_root()?;
        let requests = Arc::new(Mutex::new(requests));
        let stop = Arc::new(AtomicBool::new(false));
        let mut workers = Vec::with_capacity(DEFAULT_WORKERS);
        // No worker may consume a queued request until every spawn succeeds.
        // A partial startup failure must not join a loader blocked on an
        // owner-thread dependency reservation.
        let startup_guard = requests.lock().expect("new request receiver");

        for worker_index in 0..DEFAULT_WORKERS {
            let requests = Arc::clone(&requests);
            let completions = completions.clone();
            let deps = Arc::clone(&deps);
            let worker_stop = Arc::clone(&stop);
            let root = root.clone();
            let worker = ThreadBuilder::new()
                .name(format!("engine-native-load-worker-{worker_index}"))
                .spawn(move || {
                    while !worker_stop.load(Ordering::Relaxed) {
                        let request = {
                            let Ok(receiver) = requests.lock() else {
                                break;
                            };
                            if worker_stop.load(Ordering::Relaxed) {
                                break;
                            }
                            receiver.recv_timeout(Duration::from_millis(25))
                        };
                        let request = match request {
                            Ok(request) => request,
                            Err(RecvTimeoutError::Timeout) => continue,
                            Err(RecvTimeoutError::Disconnected) => break,
                        };

                        let completed = match read_asset_bytes(&root, &request.path) {
                            Ok(bytes) => decode_load_request_with_deps(
                                &request,
                                bytes,
                                LoadDeps::new(request.path.clone(), Arc::clone(&deps)),
                            ),
                            Err(error) => CompletedLoad::failed_error(&request, error),
                        };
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
                        join_worker_with_warning(worker);
                    }
                    anyhow::bail!(
                        "native asset load worker {worker_index} failed to start: {error}"
                    );
                }
            }
        }

        drop(startup_guard);
        Ok(Self { stop, workers })
    }
}

impl Drop for NativeLoadWorkerPool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for worker in self.workers.drain(..) {
            join_worker_with_warning(worker);
        }
    }
}

/// iOS apps start with `/` as the working directory; assets ship inside the
/// app bundle, next to the executable.
#[cfg(target_os = "ios")]
fn asset_root() -> anyhow::Result<PathBuf> {
    let executable = std::env::current_exe().map_err(|error| {
        anyhow::anyhow!("native asset root discovery failed from the app executable: {error}")
    })?;
    executable.parent().map(PathBuf::from).ok_or_else(|| {
        anyhow::anyhow!("native app executable {executable:?} has no bundle directory")
    })
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn asset_root() -> anyhow::Result<PathBuf> {
    std::env::current_dir().map_err(|error| {
        anyhow::anyhow!("native asset root discovery failed from current directory: {error}")
    })
}

/// APK asset names are relative to `assets/`, so the root is empty.
#[cfg(target_os = "android")]
fn asset_root() -> anyhow::Result<PathBuf> {
    Ok(PathBuf::new())
}

#[cfg(not(target_os = "android"))]
fn read_asset_bytes(root: &Path, path: &str) -> anyhow::Result<Vec<u8>> {
    let resolved = resolve_asset_path(root, path)?;
    std::fs::read(&resolved).map_err(|error| asset_read_error(root, path, &resolved, error))
}

#[cfg(target_os = "android")]
fn read_asset_bytes(root: &Path, path: &str) -> anyhow::Result<Vec<u8>> {
    let resolved = resolve_asset_path(root, path)?;
    let name = resolved
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("asset path {path:?} is not valid UTF-8"))?;
    super::android::read_apk_asset(name)
}

#[cfg_attr(target_os = "android", allow(dead_code))]
fn asset_read_error(
    root: &Path,
    path: &str,
    resolved: &Path,
    error: std::io::Error,
) -> anyhow::Error {
    anyhow::anyhow!(
        "failed to read native asset {path:?} at {resolved:?} using asset root {root:?}: {error}. \
         Run native examples from the workspace or game project root so relative asset paths resolve."
    )
}

fn resolve_asset_path(root: &Path, path: &str) -> anyhow::Result<PathBuf> {
    if path.is_empty() || path.starts_with('/') || path.contains("://") {
        anyhow::bail!("asset paths must be workspace-relative, got {path:?}");
    }
    if path.contains('\\') {
        anyhow::bail!("asset paths must use forward slashes, got {path:?}");
    }
    let mut resolved = root.to_path_buf();
    for component in Path::new(path).components() {
        match component {
            Component::Normal(part) => resolved.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                anyhow::bail!("asset path {path:?} escapes the native asset root")
            }
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_game_initialization_never_starts_dependency_workers() {
        use engine_core::{Asset, AssetPath, Loader, StreamPayload};
        struct Data;
        impl Asset for Data {}
        struct DependencyLoader(Arc<AtomicBool>);
        impl Loader for DependencyLoader {
            type Output = Data;
            fn extensions(&self) -> &'static [&'static str] {
                &["toml"]
            }
            fn load(&self, _: StreamPayload, deps: &LoadDeps) -> anyhow::Result<Data> {
                self.0.store(true, Ordering::Relaxed);
                deps.load_image(AssetPath::root("pending.png"))?;
                Ok(Data)
            }
        }
        let mut builder = engine_core::host::RuntimeBuilder::new().unwrap();
        let mut assets = builder.take_assets().unwrap();
        let entered = Arc::new(AtomicBool::new(false));
        assets
            .register_loader(DependencyLoader(entered.clone()))
            .unwrap();
        let channels = assets.load_channels().unwrap();
        let requester = assets.dependency_requester();
        let result = NativeLoadWorkerPool::start_after(
            || -> anyhow::Result<()> {
                assets.load::<Data>("Cargo.toml");
                // Exceed the dependency broker capacity: root submission must
                // still be safe before the worker pool exists.
                for index in 0..128 {
                    assets.load_image(&format!("queued-{index}.png"));
                }
                anyhow::bail!("game initialization failed")
            },
            channels.requests,
            channels.completions,
            requester,
        );
        assert!(matches!(result, Err(error) if error.to_string() == "game initialization failed"));
        assert!(!entered.load(Ordering::Relaxed));
        // Assets is intentionally alive until after the failed start returns.
        drop(assets);
    }

    #[test]
    fn resolves_workspace_relative_paths() {
        let root = Path::new("/tmp/root");
        assert_eq!(
            resolve_asset_path(root, "examples/assets/foo.png").unwrap(),
            PathBuf::from("/tmp/root/examples/assets/foo.png")
        );
    }

    #[test]
    fn rejects_absolute_parent_and_url_paths() {
        let root = Path::new("/tmp/root");
        assert!(resolve_asset_path(root, "/absolute.png").is_err());
        assert!(resolve_asset_path(root, "../outside.png").is_err());
        assert!(resolve_asset_path(root, "https://example.test/a.png").is_err());
        assert!(resolve_asset_path(root, r"examples\assets\foo.png").is_err());
    }

    #[test]
    fn read_errors_report_asset_root_and_launch_hint() {
        let root = Path::new("/tmp/native-root");
        let resolved = Path::new("/tmp/native-root/examples/assets/missing.png");
        let message = asset_read_error(
            root,
            "examples/assets/missing.png",
            resolved,
            std::io::Error::new(std::io::ErrorKind::NotFound, "missing"),
        )
        .to_string();

        assert!(message.contains("examples/assets/missing.png"));
        assert!(message.contains("/tmp/native-root"));
        assert!(message.contains("workspace or game project root"));
    }
}
