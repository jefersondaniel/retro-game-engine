//! Per-runtime ownership and the narrow same-thread dependency lookup registry.
//!
//! `ResourceOwner` is authoritative: facades borrow its store directly on the
//! game thread. The weak thread-local registry exists only so synchronous
//! owner-thread loaders can reserve built-in dependencies without sending a
//! request to themselves. Worker threads never receive this `Rc`-backed type.

use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::Result;

use super::ResourceStores;

static NEXT_OWNER_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static OWNER_REGISTRY: RefCell<HashMap<ResourceOwnerId, Weak<RefCell<ResourceStores>>>> =
        RefCell::new(HashMap::new());

    #[cfg(test)]
    static WEAK_LOOKUP_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ResourceOwnerId(NonZeroU64);

impl ResourceOwnerId {
    fn allocate() -> Result<Self> {
        let raw = NEXT_OWNER_ID
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
                next.checked_add(1)
            })
            .map_err(|_| anyhow::anyhow!("runtime resource owner ID space is exhausted"))?;
        let id = NonZeroU64::new(raw)
            .ok_or_else(|| anyhow::anyhow!("runtime resource owner allocator produced zero"))?;
        Ok(Self(id))
    }

    pub(crate) const fn debug_fingerprint(self) -> u64 {
        self.0.get()
    }
}

#[derive(Clone)]
pub(crate) struct ResourceOwner {
    inner: Rc<ResourceOwnerInner>,
}

struct ResourceOwnerInner {
    id: ResourceOwnerId,
    stores: Rc<RefCell<ResourceStores>>,
}

impl ResourceOwner {
    pub(crate) fn new() -> Result<Self> {
        let id = ResourceOwnerId::allocate()?;
        let stores = Rc::new(RefCell::new(ResourceStores::new(id)));
        OWNER_REGISTRY.with(|registry| {
            let previous = registry.borrow_mut().insert(id, Rc::downgrade(&stores));
            debug_assert!(previous.is_none());
        });
        Ok(Self {
            inner: Rc::new(ResourceOwnerInner { id, stores }),
        })
    }

    pub(crate) fn id(&self) -> ResourceOwnerId {
        self.inner.id
    }

    pub(crate) fn with_store<R>(&self, f: impl FnOnce(&ResourceStores) -> R) -> R {
        f(&self.inner.stores.borrow())
    }

    pub(crate) fn with_store_mut<R>(&self, f: impl FnOnce(&mut ResourceStores) -> R) -> R {
        f(&mut self.inner.stores.borrow_mut())
    }

    pub(crate) fn same_runtime(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Drop for ResourceOwnerInner {
    fn drop(&mut self) {
        // A host may retain its runtime in TLS initialized before this weak
        // lookup registry. Thread exit then destroys the registry first. The
        // stores remain owned by `self`; removing a dead cache entry is moot.
        let _ = OWNER_REGISTRY.try_with(|registry| {
            registry.borrow_mut().remove(&self.id);
        });
    }
}

pub(crate) fn with_registered_store_mut<R>(
    owner: ResourceOwnerId,
    f: impl FnOnce(&mut ResourceStores) -> R,
) -> Option<R> {
    #[cfg(test)]
    WEAK_LOOKUP_COUNT.with(|count| count.set(count.get() + 1));

    let stores = OWNER_REGISTRY.with(|registry| registry.borrow().get(&owner)?.upgrade())?;
    let result = f(&mut stores.borrow_mut());
    Some(result)
}

impl std::fmt::Debug for ResourceOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourceOwner")
            .field("owner", &self.id().debug_fingerprint())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
pub(crate) fn weak_lookup_count() -> usize {
    WEAK_LOOKUP_COUNT.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(crate) fn reset_weak_lookup_count() {
    WEAK_LOOKUP_COUNT.with(|count| count.set(0));
}

#[cfg(test)]
pub(crate) fn registered_owner_count() -> usize {
    OWNER_REGISTRY.with(|registry| registry.borrow().len())
}

#[cfg(test)]
mod teardown_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    struct ThreadRuntime {
        _owner: ResourceOwner,
        dropped: Arc<AtomicBool>,
    }
    impl Drop for ThreadRuntime {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    thread_local! {
        static RUNTIME: RefCell<Option<ThreadRuntime>> = const { RefCell::new(None) };
    }

    #[test]
    fn thread_exit_drops_runtime_after_weak_registry_is_destroyed() {
        let dropped = Arc::new(AtomicBool::new(false));
        let observed = dropped.clone();
        std::thread::spawn(move || {
            // Register runtime TLS first, matching a libretro owner session.
            // ResourceOwner::new then registers its registry for destruction
            // first. Neither explicit unload nor process-wide leaks are needed.
            RUNTIME.with(|slot| {
                *slot.borrow_mut() = Some(ThreadRuntime {
                    _owner: ResourceOwner::new().unwrap(),
                    dropped,
                });
            });
        })
        .join()
        .expect("owner cleanup must tolerate an already-destroyed weak registry");
        assert!(
            observed.load(Ordering::SeqCst),
            "runtime cleanup must execute, not leak"
        );
    }
}
