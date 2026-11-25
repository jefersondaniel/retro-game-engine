//! One reservation path for generic roots and loader dependencies.
//!
//! Path resolution belongs to callers. This coordinator caches both successful
//! selection and failed handles, and never waits for child decoding or executes
//! loader code while holding reservation state.

use std::any::TypeId;
use std::sync::Arc;

use super::{AssetLoadShared, GenericHandleKey, GenericRequest, MissingFile};
use crate::loading::dedup_key;
use crate::{AssetKind, LoadOperation};

impl AssetLoadShared {
    pub(super) fn reserve_generic_type(
        &self,
        path: &str,
        type_id: TypeId,
        type_name: &'static str,
    ) -> GenericHandleKey {
        self.reserve_generic(
            path,
            type_id,
            type_name,
            LoadOperation::Read,
            MissingFile::Warn,
        )
    }

    /// Reads, ranged reads and mapped reads share a handle per (path,
    /// range or mapping, type);
    /// probes and listings are fresh queries every time. Only whole reads
    /// take a loader. `missing` says whether a missing file is worth a
    /// warning; a required request reusing a quiet miss reports it now.
    pub(in crate::assets) fn reserve_generic(
        &self,
        path: &str,
        type_id: TypeId,
        type_name: &'static str,
        operation: LoadOperation,
        missing: MissingFile,
    ) -> GenericHandleKey {
        let mut state = self.state.lock().expect("asset load state poisoned");
        let path_key = match &operation {
            LoadOperation::Read => Some((dedup_key(path, state.path_case), type_id)),
            LoadOperation::ReadRange(range) => Some((
                format!(
                    "{}#{}..{}",
                    dedup_key(path, state.path_case),
                    range.start,
                    range.end
                ),
                type_id,
            )),
            // A NUL never appears in an asset path, so a mapped read never
            // shares a handle with a whole read of the same file.
            LoadOperation::ReadMapped => Some((
                format!("{}\0mapped", dedup_key(path, state.path_case)),
                type_id,
            )),
            LoadOperation::Probe | LoadOperation::List => None,
        };
        if let Some(path_key) = &path_key {
            if let Some(&key) = state.generic_by_path.get(path_key) {
                if self.contains_generic_key(key) {
                    let unreported = state.missing_reports.reused(key, missing);
                    drop(state);
                    if let Some(error) = unreported {
                        self.report_failure(&error, super::FailureReport::Warning);
                    }
                    return key;
                }
                state.generic_by_path.remove(path_key);
            }
        }
        let id = Self::next_id(&mut state);
        let key = self.insert_generic_loading(type_id);
        if let Some(path_key) = path_key {
            state.generic_by_path.insert(path_key, key);
        }
        // Part of a file, and a mapping, are raw bytes: no loader decodes
        // them.
        let loader = match operation {
            LoadOperation::ReadRange(_)
            | LoadOperation::ReadMapped
            | LoadOperation::Probe
            | LoadOperation::List => Ok(None),
            LoadOperation::Read => self
                .registry
                .loader_for_type(path, type_id, type_name)
                .map(Some),
        };
        let request = loader.and_then(|loader| {
            Self::new_request(
                &state,
                id,
                path,
                AssetKind::Custom,
                type_id,
                type_name,
                operation,
                loader,
            )
        });
        let request = match request {
            Ok(request) => request,
            Err(error) => {
                drop(state);
                self.set_generic_failed_key(key, Arc::new(error));
                return key;
            }
        };
        state
            .generic_by_request
            .insert(id, GenericRequest { key, type_id });
        state.missing_reports.requested(key, missing);
        drop(state);
        if let Err(error) = self.request_tx.send(request) {
            self.set_generic_failed_key(key, Arc::new(anyhow::anyhow!(error)));
        }
        key
    }
}
