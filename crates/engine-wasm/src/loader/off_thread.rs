//! Built-in PNG/JPEG decoding in Web Workers, off the browser main thread.
//!
//! Fetched image bytes go to a small `JobPool` of `ImageDecodeJob` workers,
//! owned by the host and separate from `ctx.workers`, so the engine's workers
//! never count against a game's `MAX_WORKERS`. The pool starts with the first
//! image. Everything else (fonts, sounds, custom loaders) still decodes on the
//! main thread through `DecodeScheduler`, and so do images when Web Workers
//! are unavailable: the inline executor would decode them unbudgeted inside a
//! frame, which is worse than the budgeted queue.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use engine_core::host::ImageDecodeJob;
use engine_core::{
    AssetKind, CompletedLoad, CompletedLoadTx, JobId, JobPool, LoadRequest, LoadedAsset,
    LoaderRoute, WorkerRegistry, Workers,
};

use crate::diagnostics::Diagnostics;
use crate::worker::WebWorkerExecutor;

use super::{deliver, diagnose_decode_failure, LoadDiagnosticContext};

const DECODE_WORKERS: usize = 2;

/// Shared handle; cheap to clone into load futures.
#[derive(Clone)]
pub(crate) struct OffThreadDecoder {
    inner: Rc<RefCell<Inner>>,
}

struct Inner {
    workers: Workers,
    /// Set once Web Workers turn out to be unavailable.
    inline_only: Rc<Cell<bool>>,
    /// `None` until the first image, and after the pool could not start.
    pool: Option<JobPool<ImageDecodeJob>>,
    pool_failed: bool,
    pending: HashMap<JobId, Pending>,
    diagnostics: Diagnostics,
}

struct Pending {
    request: LoadRequest,
    context: LoadDiagnosticContext,
    completions: CompletedLoadTx,
}

impl OffThreadDecoder {
    pub(crate) fn new(registry: Arc<WorkerRegistry>, diagnostics: Diagnostics) -> Self {
        let executor = WebWorkerExecutor::new(Arc::clone(&registry), diagnostics.clone());
        let inline_only = executor.inline_only();
        Self {
            inner: Rc::new(RefCell::new(Inner {
                workers: Workers::new(registry, Box::new(executor)),
                inline_only,
                pool: None,
                pool_failed: false,
                pending: HashMap::new(),
                diagnostics,
            })),
        }
    }

    pub(crate) fn handles(request: &LoadRequest) -> bool {
        request.kind == AssetKind::Image && request.route == LoaderRoute::BuiltIn
    }

    /// Queue a built-in image decode on a worker. Returns the bytes when no
    /// worker can take it, so the caller decodes on the main thread.
    pub(crate) fn submit(
        &self,
        request: LoadRequest,
        bytes: Vec<u8>,
        context: LoadDiagnosticContext,
        completions: CompletedLoadTx,
    ) -> Result<(), (LoadRequest, Vec<u8>, CompletedLoadTx)> {
        let mut inner = self.inner.borrow_mut();
        let Some(pool) = inner.pool() else {
            return Err((request, bytes, completions));
        };
        if !pool.can_submit() {
            return Err((request, bytes, completions));
        }
        match pool.submit((request.path.clone(), bytes)) {
            Ok(id) => {
                inner.pending.insert(
                    id,
                    Pending {
                        request,
                        context,
                        completions,
                    },
                );
            }
            Err(error) => {
                let completed = CompletedLoad::failed_error(&request, error.into());
                diagnose_decode_failure(&inner.diagnostics, &context, &completed);
                deliver(&completions, completed, &inner.diagnostics);
            }
        }
        Ok(())
    }

    /// Deliver finished decodes. Called once per frame before `Assets`
    /// prepares completions.
    pub(crate) fn pump(&self) {
        let mut inner = self.inner.borrow_mut();
        let inner = &mut *inner;
        if inner.pool.is_none() {
            return;
        }
        inner.workers.pump();
        let Some(pool) = inner.pool.as_mut() else {
            return;
        };
        while let Some((id, result)) = pool.next_finished() {
            let Some(pending) = inner.pending.remove(&id) else {
                continue;
            };
            let result = result
                .map_err(anyhow::Error::msg)
                .and_then(|decoded| decoded.into_image_data());
            let completed = match result {
                Ok(image) => CompletedLoad {
                    id: pending.request.id,
                    result: Ok(LoadedAsset::Image(image)),
                },
                Err(error) => CompletedLoad::failed_error(&pending.request, error),
            };
            diagnose_decode_failure(&inner.diagnostics, &pending.context, &completed);
            deliver(&pending.completions, completed, &inner.diagnostics);
        }
    }
}

impl OffThreadDecoder {
    /// Terminate the decode workers; later images decode on the main thread.
    pub(crate) fn shutdown(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.pool = None;
        inner.pool_failed = true;
        inner.workers.shutdown(Duration::ZERO);
    }
}

impl Inner {
    fn pool(&mut self) -> Option<&mut JobPool<ImageDecodeJob>> {
        if self.inline_only.get() || self.pool_failed {
            return None;
        }
        if self.pool.is_none() {
            match self.workers.pool::<ImageDecodeJob>(DECODE_WORKERS) {
                Ok(pool) => self.pool = Some(pool),
                Err(error) => {
                    self.pool_failed = true;
                    self.diagnostics
                        .workers_run_inline(&format!("image decode workers: {error}"));
                    return None;
                }
            }
        }
        self.pool.as_mut()
    }
}
