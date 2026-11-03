//! Storage for retained items: sprites, meshes and text.
//!
//! Items live in a plain array in roughly the order they were created, because
//! rebuilding a layer reads all of them, and on the small CPU caches of low-end
//! devices that walk costs far less than jumping around a hash table. Draw order
//! entries remember their item's slot (`OrderedItem::slot`), so extraction reaches
//! an item with an index, and only game-facing calls that start from an `ItemId`
//! go through the map from ids to slots. Measurements are in
//! `spec/references/layer-rebuild-measurements.md`.
//!
//! Slots are reused, so an entry that outlived its item can name a slot that now
//! holds another one: `ItemStore::at` compares ids and treats that as gone. Ids are
//! never reused, so a stale handle never finds a newer item. Godot's `RID_Alloc`
//! (`core/templates/rid_owner.h`, b251066) is the same idea: an array with a free
//! list, and a value in each slot that says whose it is.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use super::ItemId;

/// A map keyed by ids the engine makes itself.
pub(super) type IdMap<K, V> = HashMap<K, V, BuildHasherDefault<IdHasher>>;

/// A cheap hash for engine-made ids. The default hash resists keys chosen by an
/// attacker, which ids cannot be, and it costs too much to run for every item on
/// 32-bit ARM. Bevy makes the same trade for its entities (`EntityHasher` in
/// `crates/bevy_ecs/src/entity/hash.rs`, ae61521).
#[derive(Default)]
pub(super) struct IdHasher(u32);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        // The hash table picks a bucket with the low bits and a tag with the top
        // seven of `usize`, so both ends of both widths need to vary.
        let hash = self.0;
        (u64::from(hash) << 32) | u64::from(hash ^ (hash >> 15))
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u32(u32::from(*byte));
        }
    }

    fn write_u32(&mut self, value: u32) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x9E37_79B9);
    }

    fn write_u64(&mut self, value: u64) {
        self.write_u32(value as u32);
        self.write_u32((value >> 32) as u32);
    }
}

#[derive(Debug)]
struct Entry<T> {
    id: ItemId,
    value: T,
}

#[derive(Debug)]
pub(super) struct ItemStore<T> {
    slots: Vec<Option<Entry<T>>>,
    free: Vec<u32>,
    by_id: IdMap<ItemId, u32>,
}

impl<T> Default for ItemStore<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            by_id: IdMap::default(),
        }
    }
}

impl<T> ItemStore<T> {
    /// Store a new item and return its slot.
    pub(super) fn insert(&mut self, id: ItemId, value: T) -> u32 {
        let entry = Some(Entry { id, value });
        let slot = match self.free.pop() {
            Some(slot) => {
                self.slots[slot as usize] = entry;
                slot
            }
            None => {
                self.slots.push(entry);
                (self.slots.len() - 1) as u32
            }
        };
        self.by_id.insert(id, slot);
        slot
    }

    /// The item in `slot`, if it is still `id`.
    #[inline]
    pub(super) fn at(&self, slot: u32, id: ItemId) -> Option<&T> {
        match self.slots.get(slot as usize)? {
            Some(entry) if entry.id == id => Some(&entry.value),
            _ => None,
        }
    }

    pub(super) fn get(&self, id: &ItemId) -> Option<&T> {
        self.at(*self.by_id.get(id)?, *id)
    }

    pub(super) fn get_mut(&mut self, id: &ItemId) -> Option<&mut T> {
        let slot = *self.by_id.get(id)?;
        match self.slots.get_mut(slot as usize)? {
            Some(entry) => Some(&mut entry.value),
            None => None,
        }
    }

    pub(super) fn contains_key(&self, id: &ItemId) -> bool {
        self.by_id.contains_key(id)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub(super) fn remove(&mut self, id: &ItemId) -> Option<T> {
        let slot = self.by_id.remove(id)?;
        self.free.push(slot);
        self.slots[slot as usize].take().map(|entry| entry.value)
    }

    /// Keep the items `keep` says to keep.
    pub(super) fn retain(&mut self, mut keep: impl FnMut(&mut T) -> bool) {
        for (slot, stored) in self.slots.iter_mut().enumerate() {
            let Some(entry) = stored else {
                continue;
            };
            if !keep(&mut entry.value) {
                self.by_id.remove(&entry.id);
                self.free.push(slot as u32);
                *stored = None;
            }
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&ItemId, &T)> {
        self.slots
            .iter()
            .flatten()
            .map(|entry| (&entry.id, &entry.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{OwnedId, ResourceOwner};

    fn ids(count: u64) -> Vec<ItemId> {
        let owner = ResourceOwner::new().expect("owner").id();
        (1..=count)
            .map(|id| ItemId(OwnedId::new(owner, id)))
            .collect()
    }

    #[test]
    fn a_reused_slot_does_not_answer_for_the_item_that_left_it() {
        let [old, new] = ids(2)[..] else { panic!() };
        let mut store = ItemStore::default();
        let slot = store.insert(old, "old");
        assert_eq!(store.at(slot, old), Some(&"old"));

        assert_eq!(store.remove(&old), Some("old"));
        assert_eq!(store.at(slot, old), None);
        assert_eq!(store.get(&old), None);
        assert!(store.is_empty());

        assert_eq!(store.insert(new, "new"), slot);
        assert_eq!(store.at(slot, old), None, "a stale entry finds nothing");
        assert_eq!(store.get(&old), None, "a stale handle finds nothing");
        assert_eq!(store.at(slot, new), Some(&"new"));
        assert_eq!(store.remove(&old), None);
        assert_eq!(store.get(&new), Some(&"new"));
    }

    #[test]
    fn retain_frees_the_slots_of_what_it_removes() {
        let all = ids(3);
        let mut store = ItemStore::default();
        for (index, id) in all.iter().enumerate() {
            store.insert(*id, index);
        }
        store.retain(|value| *value != 1);
        assert_eq!(store.get(&all[1]), None);
        assert!(!store.contains_key(&all[1]));
        assert_eq!(store.iter().count(), 2);
        assert_eq!(store.get(&all[2]), Some(&2));
        if let Some(value) = store.get_mut(&all[2]) {
            *value = 20;
        }
        assert_eq!(store.get(&all[2]), Some(&20));

        let extra = ids(4)[3];
        assert_eq!(store.insert(extra, 3), 1, "the freed slot is reused");
    }

    #[test]
    fn id_hash_spreads_sequential_ids_over_buckets_and_tags() {
        use std::hash::{BuildHasher, BuildHasherDefault};
        let build = BuildHasherDefault::<IdHasher>::default();
        let hashes: Vec<u64> = ids(4096).iter().map(|id| build.hash_one(id)).collect();
        let distinct = |bits: fn(u64) -> u64| {
            let mut seen: Vec<u64> = hashes.iter().map(|hash| bits(*hash)).collect();
            seen.sort_unstable();
            seen.dedup();
            seen.len()
        };
        // What a table of 4096 buckets and its 7-bit tags use, for both widths
        // of `usize`.
        assert!(distinct(|hash| hash & 0xFFF) > 2048);
        assert!(distinct(|hash| hash >> 57) > 64);
        assert!(distinct(|hash| (hash & 0xFFFF_FFFF) >> 25) > 64);
    }
}
