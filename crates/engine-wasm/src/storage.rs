//! IndexedDB storage backend for the browser host (ADR 0021).
//!
//! Each game gets its own database, `retro-game-engine/<storage id>`, with one
//! object store `entries` mapping key strings to `Uint8Array` values. IndexedDB
//! only completes through callbacks, so the callbacks just record results in
//! shared state and the engine's `StorageDriver` polls them once per frame.
//!
//! wasm-bindgen closures must stay alive until the browser calls them and must
//! not be dropped while running, so they are parked in `keep_alive` and only
//! released from `poll_*`, which runs from the frame loop, never a callback.

use std::cell::RefCell;
use std::rc::Rc;
use std::task::Poll;

use engine_core::{StorageBackend, StorageChange, StorageChanges, StoredEntries};
use js_sys::Uint8Array;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, IdbCursorWithValue, IdbDatabase, IdbRequest, IdbTransactionMode};

use crate::browser::js_error;

const STORE: &str = "entries";
const DB_VERSION: u32 = 1;

type Callback = Closure<dyn FnMut(Event)>;

#[derive(Default)]
pub(crate) struct IndexedDbStorage {
    shared: Rc<RefCell<Shared>>,
}

#[derive(Default)]
struct Shared {
    db: Option<IdbDatabase>,
    loading: Option<StoredEntries>,
    load_result: Option<anyhow::Result<StoredEntries>>,
    write_result: Option<anyhow::Result<()>>,
    keep_alive: Vec<Callback>,
}

impl IndexedDbStorage {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

impl StorageBackend for IndexedDbStorage {
    fn start_load(&mut self, id: &str) -> anyhow::Result<()> {
        let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
        let factory = window
            .indexed_db()
            .map_err(|error| js_error("IndexedDB is unavailable", error))?
            .ok_or_else(|| anyhow::anyhow!("IndexedDB is unavailable in this browser context"))?;
        request_persistence(&window);

        let open = factory
            .open_with_u32(&format!("retro-game-engine/{id}"), DB_VERSION)
            .map_err(|error| js_error("failed to open IndexedDB", error))?;
        self.shared.borrow_mut().loading = Some(StoredEntries::new());

        let upgrade = Closure::wrap(Box::new(|event: Event| {
            if let Some(db) = request_result::<IdbDatabase>(&event) {
                if !db.object_store_names().contains(STORE) {
                    let _ = db.create_object_store(STORE);
                }
            }
        }) as Box<dyn FnMut(Event)>);
        let shared = Rc::clone(&self.shared);
        let opened = Closure::wrap(Box::new(move |event: Event| {
            let Some(db) = request_result::<IdbDatabase>(&event) else {
                fail_load(
                    &shared,
                    anyhow::anyhow!("IndexedDB open returned no database"),
                );
                return;
            };
            if let Err(error) = read_all(&shared, &db) {
                fail_load(&shared, error);
            }
            shared.borrow_mut().db = Some(db);
        }) as Box<dyn FnMut(Event)>);
        let shared = Rc::clone(&self.shared);
        let failed = Closure::wrap(Box::new(move |event: Event| {
            fail_load(&shared, request_error("failed to open IndexedDB", &event));
        }) as Box<dyn FnMut(Event)>);

        open.set_onupgradeneeded(Some(upgrade.as_ref().unchecked_ref()));
        open.set_onsuccess(Some(opened.as_ref().unchecked_ref()));
        // No `onblocked`: the version never changes, so upgrades never wait on
        // other tabs.
        open.set_onerror(Some(failed.as_ref().unchecked_ref()));
        self.shared
            .borrow_mut()
            .keep_alive
            .extend([upgrade, opened, failed]);
        Ok(())
    }

    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>> {
        let mut shared = self.shared.borrow_mut();
        match shared.load_result.take() {
            Some(result) => {
                shared.keep_alive.clear();
                Poll::Ready(result)
            }
            None => Poll::Pending,
        }
    }

    fn start_write(&mut self, changes: StorageChanges) -> anyhow::Result<()> {
        let db = self
            .shared
            .borrow()
            .db
            .clone()
            .ok_or_else(|| anyhow::anyhow!("IndexedDB was not opened"))?;
        let transaction = db
            .transaction_with_str_and_mode(STORE, IdbTransactionMode::Readwrite)
            .map_err(|error| js_error("failed to start IndexedDB write", error))?;
        let store = transaction
            .object_store(STORE)
            .map_err(|error| js_error("failed to open IndexedDB store", error))?;
        for change in &changes {
            let key = JsValue::from_str(change.key());
            let request = match change {
                StorageChange::Set { value, .. } => {
                    store.put_with_key(&Uint8Array::from(&value[..]), &key)
                }
                StorageChange::Remove { .. } => store.delete(&key),
            };
            if let Err(error) = request {
                let _ = transaction.abort();
                return Err(js_error("failed to queue IndexedDB write", error));
            }
        }

        let shared = Rc::clone(&self.shared);
        let complete = Closure::wrap(Box::new(move |_: Event| {
            shared.borrow_mut().write_result = Some(Ok(()));
        }) as Box<dyn FnMut(Event)>);
        let shared = Rc::clone(&self.shared);
        let tx = transaction.clone();
        let failed = Closure::wrap(Box::new(move |_: Event| {
            let reason = tx
                .error()
                .map(|error| format!("{}: {}", error.name(), error.message()))
                .unwrap_or_else(|| "transaction aborted".to_owned());
            shared.borrow_mut().write_result =
                Some(Err(anyhow::anyhow!("IndexedDB write failed: {reason}")));
        }) as Box<dyn FnMut(Event)>);
        transaction.set_oncomplete(Some(complete.as_ref().unchecked_ref()));
        transaction.set_onerror(Some(failed.as_ref().unchecked_ref()));
        transaction.set_onabort(Some(failed.as_ref().unchecked_ref()));
        self.shared
            .borrow_mut()
            .keep_alive
            .extend([complete, failed]);
        Ok(())
    }

    fn poll_write(&mut self) -> Poll<anyhow::Result<()>> {
        let mut shared = self.shared.borrow_mut();
        match shared.write_result.take() {
            Some(result) => {
                shared.keep_alive.clear();
                Poll::Ready(result)
            }
            None => Poll::Pending,
        }
    }
}

/// Walk every entry with a cursor; finish the load when the cursor ends.
fn read_all(shared: &Rc<RefCell<Shared>>, db: &IdbDatabase) -> anyhow::Result<()> {
    let transaction = db
        .transaction_with_str(STORE)
        .map_err(|error| js_error("failed to start IndexedDB read", error))?;
    let request = transaction
        .object_store(STORE)
        .and_then(|store| store.open_cursor())
        .map_err(|error| js_error("failed to read IndexedDB", error))?;

    let cursor_shared = Rc::clone(shared);
    let next = Closure::wrap(Box::new(move |event: Event| {
        let Some(cursor) = request_result::<IdbCursorWithValue>(&event) else {
            let mut shared = cursor_shared.borrow_mut();
            let entries = shared.loading.take().unwrap_or_default();
            shared.load_result = Some(Ok(entries));
            return;
        };
        if let (Some(key), Ok(value)) = (
            cursor.key().ok().and_then(|key| key.as_string()),
            cursor.value(),
        ) {
            if let Some(loading) = cursor_shared.borrow_mut().loading.as_mut() {
                loading.push(key, Uint8Array::new(&value).to_vec());
            }
        }
        if let Err(error) = cursor.continue_() {
            fail_load(&cursor_shared, js_error("IndexedDB cursor failed", error));
        }
    }) as Box<dyn FnMut(Event)>);
    let error_shared = Rc::clone(shared);
    let failed = Closure::wrap(Box::new(move |event: Event| {
        fail_load(
            &error_shared,
            request_error("failed to read IndexedDB", &event),
        );
    }) as Box<dyn FnMut(Event)>);
    request.set_onsuccess(Some(next.as_ref().unchecked_ref()));
    request.set_onerror(Some(failed.as_ref().unchecked_ref()));
    shared.borrow_mut().keep_alive.extend([next, failed]);
    Ok(())
}

fn fail_load(shared: &Rc<RefCell<Shared>>, error: anyhow::Error) {
    let mut shared = shared.borrow_mut();
    shared.loading = None;
    if shared.load_result.is_none() {
        shared.load_result = Some(Err(error));
    }
}

fn request_result<T: JsCast>(event: &Event) -> Option<T> {
    let request = event.target()?.dyn_into::<IdbRequest>().ok()?;
    request.result().ok()?.dyn_into::<T>().ok()
}

fn request_error(context: &str, event: &Event) -> anyhow::Error {
    let reason = event
        .target()
        .and_then(|target| target.dyn_into::<IdbRequest>().ok())
        .and_then(|request| request.error().ok().flatten())
        .map(|error| format!("{}: {}", error.name(), error.message()))
        .unwrap_or_else(|| "unknown error".to_owned());
    anyhow::anyhow!("{context}: {reason}")
}

/// Ask the browser not to evict this origin's data under storage pressure.
/// Best effort: browsers may decline, and the result is not needed.
fn request_persistence(window: &web_sys::Window) {
    if let Ok(promise) = window.navigator().storage().persist() {
        let _ = promise;
    }
}
