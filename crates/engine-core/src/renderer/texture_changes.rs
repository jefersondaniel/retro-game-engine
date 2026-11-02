//! Which parts of an engine-owned texture changed, by revision (ADR 0045).
//!
//! Atlas pages, palette pages, and glyph pages change in place: an image
//! added to a page, a palette row written, a glyph rasterized. Each write
//! bumps the texture's revision and logs the rectangle it touched here, so a
//! host holding an older revision can upload just those rectangles
//! (`glTexSubImage2D`) instead of the whole texture. The log is short and
//! bounded: a host too far behind (`floor`) or with many changes to make
//! uploads the whole texture, as it does on first use and after context loss.
//!
//! Snapshots share the log with an `Arc`. Hosts drop snapshots after every
//! render, so writers update it in place; a log still shared is copied
//! (it is at most `MAX_REGIONS` entries).

use std::sync::Arc;

use super::SpriteRegionRect;

/// Most rectangles a log keeps; older ones raise the floor.
const MAX_REGIONS: usize = 32;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextureChanges {
    /// The oldest revision this log can bring up to date.
    floor: u64,
    /// `(revision after the write, rectangle written)`, oldest first.
    regions: Option<Arc<Vec<(u64, SpriteRegionRect)>>>,
}

impl TextureChanges {
    /// A texture that never changes, or whose changes are not logged.
    pub const fn none() -> Self {
        Self {
            floor: 0,
            regions: None,
        }
    }

    /// Note that writing `rect` produced `revision`. A rectangle directly
    /// below or overlapping the last one, with the same columns, merges with
    /// it, so consecutive rows or shelf cells become one upload.
    pub fn record(&mut self, revision: u64, rect: SpriteRegionRect) {
        let regions = Arc::make_mut(self.regions.get_or_insert_with(Default::default));
        if let Some((last_revision, last)) = regions.last_mut() {
            let same_columns = last.x == rect.x && last.width == rect.width;
            let touches = rect.y <= last.y + last.height && last.y <= rect.y + rect.height;
            if same_columns && touches {
                let top = last.y.min(rect.y);
                let bottom = (last.y + last.height).max(rect.y + rect.height);
                last.y = top;
                last.height = bottom - top;
                *last_revision = revision;
                return;
            }
        }
        if regions.len() == MAX_REGIONS {
            let (dropped, _) = regions.remove(0);
            self.floor = self.floor.max(dropped);
        }
        regions.push((revision, rect));
    }

    /// The rectangles written after `revision`, or `None` when the log
    /// cannot tell (it was trimmed past `revision`, or never kept).
    pub fn since(&self, revision: u64) -> Option<impl Iterator<Item = SpriteRegionRect> + '_> {
        if revision < self.floor {
            return None;
        }
        let regions = self.regions.as_deref()?;
        Some(
            regions
                .iter()
                .filter(move |(written, _)| *written > revision)
                .map(|(_, rect)| *rect),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: u32, y: u32, width: u32, height: u32) -> SpriteRegionRect {
        SpriteRegionRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn regions_after_a_revision_are_listed_and_untracked_textures_list_none() {
        let mut changes = TextureChanges::none();
        assert!(changes.since(0).is_none());
        changes.record(1, rect(0, 0, 4, 4));
        changes.record(2, rect(10, 0, 2, 2));
        let after_one: Vec<_> = changes.since(1).unwrap().collect();
        assert_eq!(after_one, [rect(10, 0, 2, 2)]);
        assert_eq!(changes.since(0).unwrap().count(), 2);
        assert_eq!(changes.since(2).unwrap().count(), 0);
    }

    #[test]
    fn rows_below_each_other_merge() {
        let mut changes = TextureChanges::none();
        changes.record(1, rect(0, 3, 256, 1));
        changes.record(2, rect(0, 4, 256, 1));
        changes.record(3, rect(0, 9, 256, 1));
        let regions: Vec<_> = changes.since(0).unwrap().collect();
        assert_eq!(regions, [rect(0, 3, 256, 2), rect(0, 9, 256, 1)]);
        // A host at revision 1 still gets the merged rectangle: uploading
        // current pixels twice is harmless.
        assert_eq!(changes.since(1).unwrap().count(), 2);
    }

    #[test]
    fn a_full_log_raises_its_floor() {
        let mut changes = TextureChanges::none();
        for revision in 1..=MAX_REGIONS as u64 + 2 {
            changes.record(revision, rect(revision as u32 * 3, 0, 1, 1));
        }
        assert!(changes.since(1).is_none());
        assert_eq!(changes.since(2).unwrap().count(), MAX_REGIONS);
    }
}
