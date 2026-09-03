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
        OWNER_REGISTRY.with(|registry| {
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
