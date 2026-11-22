//! The residents, in a dense table of slots, and the hasher of its key map.
//!
//! `ResidentTable` keeps each resident texture in a slot of one `Vec`, with
//! a free list for slots that emptied, and a map from key to slot for the
//! paths that start from a key: an upload, a delete, a texture a frame draws
//! for the first time, `holds_current`. A frame whose textures are all
//! resident and current finds them by slot, through hints kept from the frame
//! before (`steady.rs`), and so walks a few slots instead of hashing. A slot
//! is checked against the key it is asked for, so a stale hint never finds
//! another texture: a key is in at most one slot at a time.
//!
//! The table keeps the sum of its residents' bytes as they come and go,
//! rather than summing them each frame.
//!
//! The key map hashes with `TextureKeyHasher`, a multiply-and-rotate hash on
//! 32-bit words. Keys are engine ids, never chosen by an attacker, so the
//! flooding resistance of std's SipHash buys nothing here, and SipHash's
//! 64-bit arithmetic is slow on the 32-bit ARM cores of TV sticks and older
//! phones. Hosts key their GPU texture names the same way
//! (`ResidentTextureMap`).

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use super::{DrawableFrameIndex, ResidentTexture, ResidentTextureKey};

/// The index of a resident's slot in a `ResidentTable`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ResidentSlot(u32);

impl ResidentSlot {
    pub(super) fn index(self) -> usize {
        self.0 as usize
    }
}

/// A slot's resident and the key it is resident under.
#[derive(Debug, Clone, Copy)]
struct ResidentEntry {
    key: ResidentTextureKey,
    texture: ResidentTexture,
}

/// A map keyed by resident texture, hashed for engine ids rather than with
/// SipHash (see the module comment): what hosts keep their GPU texture
/// names in, and look up for every draw.
pub type ResidentTextureMap<V> =
    HashMap<ResidentTextureKey, V, BuildHasherDefault<TextureKeyHasher>>;

#[derive(Debug, Default)]
pub(super) struct ResidentTable {
    /// `None` for a slot that emptied, which `vacant` lists for reuse.
    slots: Vec<Option<ResidentEntry>>,
    vacant: Vec<ResidentSlot>,
    slot_of: ResidentTextureMap<ResidentSlot>,
    /// The sum of every resident's `bytes`.
    bytes: u64,
}

impl ResidentTable {
    pub(super) fn len(&self) -> usize {
        self.slot_of.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.slot_of.is_empty()
    }

    /// The bytes of every resident, as counted against the resident budget.
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// One past the highest slot in use so far: the length per-slot marks
    /// need.
    pub(super) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub(super) fn contains(&self, key: ResidentTextureKey) -> bool {
        self.slot_of.contains_key(&key)
    }

    pub(super) fn slot_of(&self, key: ResidentTextureKey) -> Option<ResidentSlot> {
        self.slot_of.get(&key).copied()
    }

    pub(super) fn get(&self, key: ResidentTextureKey) -> Option<&ResidentTexture> {
        self.slot_of(key).and_then(|slot| self.at(slot, key))
    }

    /// The resident in `slot`, if it is resident there under `key`.
    pub(super) fn at(
        &self,
        slot: ResidentSlot,
        key: ResidentTextureKey,
    ) -> Option<&ResidentTexture> {
        match self.slots.get(slot.index()) {
            Some(Some(entry)) if entry.key == key => Some(&entry.texture),
            _ => None,
        }
    }

    /// Change a resident's revision, sampler or last use. Its size and bytes
    /// change only through `insert`, which keeps `bytes` in step.
    pub(super) fn update(
        &mut self,
        key: ResidentTextureKey,
        change: impl FnOnce(&mut ResidentTexture),
    ) {
        let Some(slot) = self.slot_of(key) else {
            return;
        };
        if let Some(Some(entry)) = self.slots.get_mut(slot.index()) {
            let bytes = entry.texture.bytes;
            change(&mut entry.texture);
            debug_assert_eq!(entry.texture.bytes, bytes, "bytes change through insert");
        }
    }

    /// Note that the resident in `slot` was drawn in `frame`.
    pub(super) fn mark_drawn(&mut self, slot: ResidentSlot, frame: DrawableFrameIndex) {
        if let Some(Some(entry)) = self.slots.get_mut(slot.index()) {
            entry.texture.last_used = frame;
        }
    }

    /// Make `texture` the resident of `key`, in the slot it has or a new one.
    pub(super) fn insert(&mut self, key: ResidentTextureKey, texture: ResidentTexture) {
        if let Some(slot) = self.slot_of(key) {
            if let Some(Some(entry)) = self.slots.get_mut(slot.index()) {
                self.bytes = self.bytes - entry.texture.bytes + texture.bytes;
                entry.texture = texture;
            }
            return;
        }
        let entry = Some(ResidentEntry { key, texture });
        let slot = match self.vacant.pop() {
            Some(slot) => {
                self.slots[slot.index()] = entry;
                slot
            }
            None => {
                let slot = ResidentSlot(
                    u32::try_from(self.slots.len()).expect("fewer than 2^32 resident textures"),
                );
                self.slots.push(entry);
                slot
            }
        };
        self.slot_of.insert(key, slot);
        self.bytes += texture.bytes;
    }

    pub(super) fn remove(&mut self, key: ResidentTextureKey) {
        let Some(slot) = self.slot_of.remove(&key) else {
            return;
        };
        if let Some(entry) = self.slots[slot.index()].take() {
            self.bytes -= entry.texture.bytes;
        }
        self.vacant.push(slot);
    }

    pub(super) fn clear(&mut self) {
        self.slots.clear();
        self.vacant.clear();
        self.slot_of.clear();
        self.bytes = 0;
    }

    /// Every resident with its key, in slot order.
    pub(super) fn iter(&self) -> impl Iterator<Item = (ResidentTextureKey, &ResidentTexture)> + '_ {
        self.slots
            .iter()
            .flatten()
            .map(|entry| (entry.key, &entry.texture))
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = ResidentTextureKey> + '_ {
        self.iter().map(|(key, _)| key)
    }
}

/// Multiply-and-rotate hashing of 32-bit words, for keys that are engine
/// ids (see the module comment). The multiplier is 2^32 divided by the
/// golden ratio, the usual choice for multiplicative hashing (Knuth, TAOCP
/// vol. 3, 6.4).
#[derive(Debug, Clone, Copy, Default)]
pub struct TextureKeyHasher {
    hash: u32,
}

const GOLDEN_RATIO_MULTIPLIER: u32 = 0x9E37_79B9;
/// How far the hash turns before taking each word, so that equal words in
/// different places hash differently.
const WORD_ROTATION: u32 = 5;

impl TextureKeyHasher {
    fn add(&mut self, word: u32) {
        self.hash =
            (self.hash.rotate_left(WORD_ROTATION) ^ word).wrapping_mul(GOLDEN_RATIO_MULTIPLIER);
    }
}

impl Hasher for TextureKeyHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(4);
        for word in &mut words {
            self.add(u32::from_le_bytes([word[0], word[1], word[2], word[3]]));
        }
        for &byte in words.remainder() {
            self.add(u32::from(byte));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(u32::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        self.add(u32::from(value));
    }

    fn write_u32(&mut self, value: u32) {
        self.add(value);
    }

    fn write_u64(&mut self, value: u64) {
        self.add(value as u32);
        self.add((value >> 32) as u32);
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_isize(&mut self, value: isize) {
        self.write_u64(value as u64);
    }

    /// The hash in both halves: hash tables take a bucket from the low bits
    /// and a tag from the top ones. The multiply mixes upwards, so the low
    /// half takes the top bits folded in.
    fn finish(&self) -> u64 {
        let folded = self.hash ^ (self.hash >> 16);
        (u64::from(self.hash) << 32) | u64::from(folded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::residency::SamplerKey;
    use crate::texture::{TextureIdentity, TextureRevision, TextureSize};
    use engine_core::TextureFilter;

    fn key(id: u64) -> ResidentTextureKey {
        ResidentTextureKey::new(TextureIdentity::Image { id })
    }

    fn texture(bytes: u64) -> ResidentTexture {
        ResidentTexture {
            revision: TextureRevision::Version(1),
            size: TextureSize::new(1, 1),
            bytes,
            sampler: Some(SamplerKey::new(TextureFilter::Nearest)),
            last_used: DrawableFrameIndex::new(0),
        }
    }

    #[test]
    fn bytes_follow_inserts_replacements_and_removals() {
        let mut table = ResidentTable::default();
        table.insert(key(1), texture(10));
        table.insert(key(2), texture(20));
        assert_eq!(table.bytes(), 30);
        table.insert(key(1), texture(5));
        assert_eq!(table.bytes(), 25);
        table.remove(key(2));
        assert_eq!(table.bytes(), 5);
        assert_eq!(table.len(), 1);
        table.clear();
        assert_eq!(table.bytes(), 0);
    }

    #[test]
    fn a_slot_answers_only_for_the_key_resident_in_it() {
        let mut table = ResidentTable::default();
        table.insert(key(1), texture(10));
        let slot = table.slot_of(key(1)).expect("resident");
        table.remove(key(1));
        assert!(table.at(slot, key(1)).is_none());
        // The emptied slot is reused by another texture.
        table.insert(key(2), texture(10));
        assert_eq!(table.slot_of(key(2)), Some(slot));
        assert!(table.at(slot, key(1)).is_none());
        assert!(table.at(slot, key(2)).is_some());
        assert_eq!(table.slot_count(), 1);
    }

    #[test]
    fn keys_of_every_kind_and_id_hash_apart() {
        use std::hash::BuildHasher;
        let build = BuildHasherDefault::<TextureKeyHasher>::default();
        let mut hashes = std::collections::HashSet::new();
        for id in 0..1000 {
            for identity in [
                TextureIdentity::Image { id },
                TextureIdentity::IndexedImage { id },
                TextureIdentity::PalettePage { id },
                TextureIdentity::GlyphAtlas { id },
                TextureIdentity::BitmapFontPage {
                    font_id: id,
                    page_id: 1,
                },
            ] {
                hashes.insert(build.hash_one(ResidentTextureKey::new(identity)));
            }
        }
        assert_eq!(hashes.len(), 5000);
    }
}
