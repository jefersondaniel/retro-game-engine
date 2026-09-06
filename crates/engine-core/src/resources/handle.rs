//! Private owner-tagged identity shared by built-in resources and runtime IDs.
//!
//! Public handles wrap these values rather than exposing raw owner or arena
//! keys. Owner tags prevent equal local identifiers from aliasing across
//! independently built runtimes while keeping handles `Copy + Send + Sync`.

use std::fmt;
use thunderdome::Index;

use super::owner::ResourceOwnerId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct OwnedIndex {
    owner: ResourceOwnerId,
    index: Index,
}

impl OwnedIndex {
    pub(crate) const fn new(owner: ResourceOwnerId, index: Index) -> Self {
        Self { owner, index }
    }

    pub(crate) const fn owner(self) -> ResourceOwnerId {
        self.owner
    }

    pub(crate) const fn index(self) -> Index {
        self.index
    }
}

impl fmt::Debug for OwnedIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedIndex")
            .field("owner", &self.owner.debug_fingerprint())
            .field("index", &self.index.to_bits())
            .finish()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct OwnedId {
    owner: ResourceOwnerId,
    id: u64,
}

impl OwnedId {
    pub(crate) const fn new(owner: ResourceOwnerId, id: u64) -> Self {
        Self { owner, id }
    }

    pub(crate) const fn owner(self) -> ResourceOwnerId {
        self.owner
    }

    pub(crate) const fn id(self) -> u64 {
        self.id
    }
}

impl fmt::Debug for OwnedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedId")
            .field("owner", &self.owner.debug_fingerprint())
            .field("id", &self.id)
            .finish()
    }
}
