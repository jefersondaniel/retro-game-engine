//! Tiles for images larger than the backend's maximum texture size (ADR 0030).
//!
//! An image or indexed image may be any size. When one is wider or taller than
//! `RendererBackendCaps::max_texture_size`, extraction draws each sprite of it
//! as one quad per tile its source rectangle covers, and each tile is an
//! ordinary texture with its own id. `TileCache` builds a source's tiles the
//! first time it is drawn, by copying rows, and keeps them until the source is
//! unloaded or the maximum texture size changes, so tile ids stay stable and
//! hosts upload each tile once.
//!
//! The extra CPU copy exists only for oversized sources. Tiles meet without
//! gaps because sprites sample nearest texels and adjacent tile quads compute
//! their shared edge from the same source coordinate (`split_quad`). Meshes
//! cannot use tiled sources; their UVs would cross tile edges.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{UVec2, Vec2};

use crate::Result;

use super::texture_id::allocate_texture_id;
use super::AtlasRegionRect;

#[derive(Debug, Default)]
pub(crate) struct TileCache {
    tile_size: UVec2,
    sets: HashMap<u64, TileSet>,
}

/// The tiles of one source, in row-major order.
#[derive(Debug)]
pub(crate) struct TileSet {
    pub(crate) tiles: Vec<Tile>,
}

#[derive(Debug)]
pub(crate) struct Tile {
    /// Where the tile lies in its source, in source pixels.
    pub(crate) rect: AtlasRegionRect,
    pub(crate) texture_id: u64,
    pub(crate) pixels: Arc<[u8]>,
}

/// A source texture to tile: its texture id names it in the cache.
pub(crate) struct TileSource<'a> {
    pub(crate) texture_id: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes_per_texel: usize,
    pub(crate) pixels: &'a [u8],
}

impl TileCache {
    pub(crate) fn new(max_texture_size: UVec2) -> Self {
        Self {
            tile_size: max_texture_size,
            sets: HashMap::new(),
        }
    }

    /// Tiles are at most `max_texture_size`; a different size drops every
    /// tile set, and later draws rebuild them.
    pub(crate) fn set_tile_size(&mut self, max_texture_size: UVec2) {
        if self.tile_size != max_texture_size {
            self.tile_size = max_texture_size;
            self.sets.clear();
        }
    }

    pub(crate) fn needs_tiles(&self, width: u32, height: u32) -> bool {
        width > self.tile_size.x || height > self.tile_size.y
    }

    /// The tiles of `source`, built on first use.
    pub(crate) fn tiles(&mut self, source: TileSource<'_>) -> Result<&TileSet> {
        if !self.sets.contains_key(&source.texture_id) {
            let set = build_tiles(&source, self.tile_size)?;
            self.sets.insert(source.texture_id, set);
        }
        Ok(&self.sets[&source.texture_id])
    }

    pub(crate) fn remove(&mut self, texture_id: u64) {
        self.sets.remove(&texture_id);
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.sets.len()
    }
}

fn build_tiles(source: &TileSource<'_>, tile_size: UVec2) -> Result<TileSet> {
    anyhow::ensure!(
        tile_size.x > 0 && tile_size.y > 0,
        "tile size must be non-zero"
    );
    let row_bytes = source.width as usize * source.bytes_per_texel;
    anyhow::ensure!(
        source.pixels.len() == row_bytes * source.height as usize,
        "tiled source has {} bytes, expected {}",
        source.pixels.len(),
        row_bytes * source.height as usize
    );
    let mut tiles = Vec::new();
    for y in (0..source.height).step_by(tile_size.y as usize) {
        for x in (0..source.width).step_by(tile_size.x as usize) {
            let rect = AtlasRegionRect {
                x,
                y,
                width: tile_size.x.min(source.width - x),
                height: tile_size.y.min(source.height - y),
            };
            let tile_row = rect.width as usize * source.bytes_per_texel;
            let mut pixels = Vec::new();
            pixels.try_reserve_exact(tile_row * rect.height as usize)?;
            for row in rect.y..rect.y + rect.height {
                let start = row as usize * row_bytes + x as usize * source.bytes_per_texel;
                pixels.extend_from_slice(&source.pixels[start..start + tile_row]);
            }
            tiles.push(Tile {
                rect,
                texture_id: allocate_texture_id()?,
                pixels: Arc::from(pixels.into_boxed_slice()),
            });
        }
    }
    Ok(TileSet { tiles })
}

/// The part of a quad that draws `part` of the quad's source rectangle.
///
/// `positions` are the quad's corners (top-left, top-right, bottom-left,
/// bottom-right) drawing `source`; a corner of the part is the bilinear blend
/// of those corners at the part's fraction of the source. The weighted form
/// `a * (1 - t) + b * t` returns the quad's own corners exactly at fractions 0
/// and 1, so a part on the quad's border keeps its edge where the untiled
/// quad had it, and adjacent parts evaluate their shared edge from the same
/// fractions, so they meet exactly.
pub(crate) fn split_quad(
    positions: [Vec2; 4],
    source: AtlasRegionRect,
    part: AtlasRegionRect,
) -> [Vec2; 4] {
    let [top_left, top_right, bottom_left, bottom_right] = positions;
    let fraction = |x: u32, y: u32| {
        (
            (x - source.x) as f32 / source.width as f32,
            (y - source.y) as f32 / source.height as f32,
        )
    };
    let blend = |a: Vec2, b: Vec2, t: f32| a * (1.0 - t) + b * t;
    let point = |(fx, fy): (f32, f32)| {
        blend(
            blend(top_left, top_right, fx),
            blend(bottom_left, bottom_right, fx),
            fy,
        )
    };
    let (x0, x1) = (part.x, part.x + part.width);
    let (y0, y1) = (part.y, part.y + part.height);
    [
        point(fraction(x0, y0)),
        point(fraction(x1, y0)),
        point(fraction(x0, y1)),
        point(fraction(x1, y1)),
    ]
}

/// The overlap of two rectangles, if any.
pub(crate) fn intersect(a: AtlasRegionRect, b: AtlasRegionRect) -> Option<AtlasRegionRect> {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    (x0 < x1 && y0 < y1).then(|| AtlasRegionRect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{uvec2, vec2};

    fn rect(x: u32, y: u32, width: u32, height: u32) -> AtlasRegionRect {
        AtlasRegionRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn tiles_cover_the_source_in_row_major_order_with_copied_rows() {
        // 5x3 one-byte texels whose value is their index.
        let pixels = (0..15u8).collect::<Vec<_>>();
        let mut cache = TileCache::default();
        cache.set_tile_size(uvec2(2, 2));
        let set = cache
            .tiles(TileSource {
                texture_id: 9,
                width: 5,
                height: 3,
                bytes_per_texel: 1,
                pixels: &pixels,
            })
            .unwrap();
        let rects = set.tiles.iter().map(|tile| tile.rect).collect::<Vec<_>>();
        assert_eq!(
            rects,
            [
                rect(0, 0, 2, 2),
                rect(2, 0, 2, 2),
                rect(4, 0, 1, 2),
                rect(0, 2, 2, 1),
                rect(2, 2, 2, 1),
                rect(4, 2, 1, 1),
            ]
        );
        assert_eq!(set.tiles[1].pixels.as_ref(), &[2, 3, 7, 8]);
        assert_eq!(set.tiles[5].pixels.as_ref(), &[14]);
    }

    #[test]
    fn tile_sets_and_ids_are_stable_until_the_tile_size_changes() {
        let pixels = vec![0u8; 3 * 3 * 4];
        let source = || TileSource {
            texture_id: 1,
            width: 3,
            height: 3,
            bytes_per_texel: 4,
            pixels: &pixels,
        };
        let mut cache = TileCache::default();
        cache.set_tile_size(uvec2(2, 2));
        assert!(cache.needs_tiles(3, 1));
        assert!(!cache.needs_tiles(2, 2));
        let first = cache.tiles(source()).unwrap().tiles[0].texture_id;
        assert_eq!(cache.tiles(source()).unwrap().tiles[0].texture_id, first);
        assert_eq!(cache.tiles(source()).unwrap().tiles[0].pixels.len(), 16);

        cache.set_tile_size(uvec2(2, 2));
        assert_eq!(cache.len(), 1);
        cache.set_tile_size(uvec2(4, 4));
        assert_eq!(cache.len(), 0);
        cache.tiles(source()).unwrap();
        cache.remove(1);
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn split_quads_share_their_edges_and_follow_transforms() {
        // A rotated, scaled quad over source x 10..15.
        let positions = [
            vec2(1.0, 1.0),
            vec2(1.0, 11.0),
            vec2(-5.0, 1.0),
            vec2(-5.0, 11.0),
        ];
        let source = rect(10, 0, 5, 3);
        let left = split_quad(positions, source, rect(10, 0, 2, 3));
        let right = split_quad(positions, source, rect(12, 0, 3, 3));
        assert_eq!(left[0], positions[0]);
        assert_eq!(right[3], positions[3]);
        assert_eq!(left[1], right[0]);
        assert_eq!(left[3], right[2]);
        assert_eq!(left[1], vec2(1.0, 5.0));
    }

    #[test]
    fn intersections_are_empty_unless_rectangles_overlap() {
        assert_eq!(
            intersect(rect(0, 0, 4, 4), rect(2, 3, 4, 4)),
            Some(rect(2, 3, 2, 1))
        );
        assert_eq!(intersect(rect(0, 0, 2, 2), rect(2, 0, 2, 2)), None);
    }
}
