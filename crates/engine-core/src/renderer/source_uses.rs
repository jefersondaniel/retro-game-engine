//! [`SourceUses`]: how many sprites and meshes draw each image, sprite region
//! and palette variant.
//!
//! The renderer counts them as items are created, change source and go, so
//! it can tell whether anything still draws a resource without walking every
//! item (ADR 0068). A game that frees images during play asks before each
//! one (`Renderer::unload_image_if_unused` and its siblings), and freeing one
//! that nothing draws skips the walk over every item that removes those
//! drawing it.
//!
//! Hidden items count: they keep their source, and showing them again draws
//! it. A game that wants an image freed points the items that showed it at
//! another source first.
//!
//! Counts live in a map keyed by the resource, an entry only while
//! something draws it. The map keeps its largest size, so after the busiest
//! frame counting allocates nothing.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use crate::{Image, PaletteVariant};

use super::item_store::IdHasher;
use super::{MeshSource, SpriteRegion, SpriteSource};

/// A resource a sprite or a mesh draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum DrawnSource {
    Image(Image),
    SpriteRegion(SpriteRegion),
    PaletteVariant(PaletteVariant),
}

impl From<&SpriteSource> for DrawnSource {
    fn from(source: &SpriteSource) -> Self {
        match *source {
            SpriteSource::Image(image) => Self::Image(image),
            SpriteSource::SpriteRegion(region) => Self::SpriteRegion(region),
            SpriteSource::PaletteVariant(variant) => Self::PaletteVariant(variant),
        }
    }
}

impl From<MeshSource> for DrawnSource {
    fn from(source: MeshSource) -> Self {
        match source {
            MeshSource::Image(image) => Self::Image(image),
            MeshSource::SpriteRegion(region) => Self::SpriteRegion(region),
            MeshSource::PaletteVariant(variant) => Self::PaletteVariant(variant),
        }
    }
}

/// How many items draw each resource that something draws.
#[derive(Debug, Default, PartialEq)]
pub(super) struct SourceUses {
    counts: HashMap<DrawnSource, u32, BuildHasherDefault<IdHasher>>,
}

impl SourceUses {
    /// An item now draws `source`.
    pub(super) fn add(&mut self, source: DrawnSource) {
        *self.counts.entry(source).or_insert(0) += 1;
    }

    /// An item no longer draws `source`: it went, or draws another.
    pub(super) fn remove(&mut self, source: DrawnSource) {
        if let Entry::Occupied(mut entry) = self.counts.entry(source) {
            if *entry.get() <= 1 {
                entry.remove();
            } else {
                *entry.get_mut() -= 1;
            }
        }
    }

    /// An item that drew `previous` draws `current`.
    pub(super) fn replace(&mut self, previous: DrawnSource, current: DrawnSource) {
        if previous != current {
            self.remove(previous);
            self.add(current);
        }
    }

    /// Whether some item draws `source`.
    pub(super) fn is_drawn(&self, source: DrawnSource) -> bool {
        self.counts.contains_key(&source)
    }
}
