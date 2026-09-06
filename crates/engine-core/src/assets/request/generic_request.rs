//! One reservation path for generic roots and loader dependencies.
//!
//! Path resolution belongs to callers. This coordinator caches both successful
//! selection and failed handles, and never waits for child decoding or executes
//! loader code while holding reservation state.

use std::any::TypeId;
use std::sync::Arc;

use super::{AssetLoadShared, GenericHandleKey, GenericRequest};
use crate::{AssetKind, LoadRequest};

impl AssetLoadShared {
    pub(super) fn reserve_generic_type(
        &self,
        path: &str,
        type_id: TypeId,
        type_name: &'static str,
    ) -> GenericHandleKey {
        let mut state = self.state.lock().expect("asset load state poisoned");
        let path_key = (path.to_string(), type_id);
        if let Some(key) = state.generic_by_path.get(&path_key) {
            if self.contains_generic_key(*key) {
                return *key;
            }
            state.generic_by_path.remove(&path_key);
        }
        let id = Self::next_id(&mut state);
        let key = self.insert_generic_loading(type_id);
        state.generic_by_path.insert(path_key, key);
        let loader = match self.registry.loader_for_type(path, type_id, type_name) {
            Ok(loader) => loader,
            Err(error) => {
                drop(state);
                self.set_generic_failed_key(key, Arc::new(error));
                return key;
            }
        };
        state
            .generic_by_request
            .insert(id, GenericRequest { key, type_id });
        let request = LoadRequest {
            id,
            path: path.to_string(),
            kind: AssetKind::Custom,
            asset_type: type_id,
            asset_type_name: type_name,
            route: loader.route(AssetKind::Custom),
            loader: Some(loader),
        };
        drop(state);
        if let Err(error) = self.request_tx.send(request) {
            self.set_generic_failed_key(key, Arc::new(anyhow::anyhow!(error)));
        }
        key
    }
}
