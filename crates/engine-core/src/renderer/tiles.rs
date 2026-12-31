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
//! The same cache makes a standalone copy of an image packed in an atlas
//! page, for meshes that must sample it on its own (`atlas_pages.rs`): the
//! copy is a single tile of a region of the page, keyed by the image's own
//! texture id. A linearly filtered image that a mesh repeats gets a copy too,
//! bordered with its opposite edges along the axes that repeat
//! ([`TileBorder::Wrapped`]).
//!
//! The extra CPU copy exists only for oversized sources and those copies.
//! Tiles meet without gaps because adjacent tile quads compute their shared
//! edge from the same source coordinate (`split_quad`). Nearest sampling reads
//! only the texel under each pixel, so nearest tiles hold just their own
//! texels; a linearly filtered image's tiles also hold the texel past each
//! join ([`TileBorder::Neighbors`]), so a sample beside a join blends the same
//! texels the whole image would. Meshes cannot use tiled sources; their UVs
//! would cross tile edges.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{uvec2, UVec2, Vec2};

use crate::{Result, TexturePixels};

use super::mesh::{MeshWrap, TextureWrap};
use super::primitives::UvRect;
use super::texture_id::allocate_texture_id;
use super::SpriteRegionRect;

/// The texels a tile holds around its own, for linear sampling (ADR 0062).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum TileBorder {
    /// None: a nearest sample reads only the texel under it.
    None,
    /// The source's texel past each edge the tile shares with another tile,
    /// so a linear sample beside a join blends the texels on both sides of
    /// it, as it would in the whole source. An edge of the source itself has
    /// no border; the GPU clamps there as it does for the whole source.
    Neighbors,
    /// Around a single tile of the whole source, along each axis that
    /// repeats, the texels of the opposite edge, so a linear sample beside a
    /// repeat's edge blends the last texels with the first, as repeating
    /// hardware does. An axis clamped to its edges has no border, and
    /// neither has a repeating axis too large for one (`wrapped_tile`).
    Wrapped(MeshWrap),
}

#[derive(Debug, Default)]
pub(crate) struct TileCache {
    tile_size: UVec2,
    sets: HashMap<(u64, TileBorder), TileSet>,
}

/// The tiles of one source, in row-major order.
#[derive(Debug)]
pub(crate) struct TileSet {
    revision: u64,
    pub(crate) tiles: Vec<Tile>,
}

#[derive(Debug)]
pub(crate) struct Tile {
    /// Where the tile's own texels lie in its source, in source pixels.
    pub(crate) rect: SpriteRegionRect,
    /// Where they lie in the tile's texture, past its border.
    pub(crate) inset: UVec2,
    /// The tile texture's size: its own texels and its border.
    pub(crate) size: UVec2,
    pub(crate) texture_id: u64,
    pub(crate) pixels: Arc<[u8]>,
}

impl Tile {
    /// Where `part` of the source, inside the tile's own texels, lies in
    /// the tile's texture.
    pub(crate) fn texture_rect(&self, part: SpriteRegionRect) -> SpriteRegionRect {
        SpriteRegionRect {
            x: part.x - self.rect.x + self.inset.x,
            y: part.y - self.rect.y + self.inset.y,
            ..part
        }
    }

    /// The tile's own texels as a rectangle of its texture's coordinates:
    /// one repeat of a mesh that samples it. The whole texture when the tile
    /// has no border.
    pub(crate) fn own_uv_rect(&self) -> UvRect {
        let (width, height) = (self.size.x as f32, self.size.y as f32);
        UvRect {
            x: self.inset.x as f32 / width,
            y: self.inset.y as f32 / height,
            width: self.rect.width as f32 / width,
            height: self.rect.height as f32 / height,
        }
    }
}

/// A source to tile: a `width` x `height` region at `origin` of `pixels`,
/// whose rows are `stride` texels apart. `texture_id` and `border` name it in
/// the cache, and a new `revision` rebuilds its tiles.
pub(crate) struct TileSource<'a> {
    pub(crate) texture_id: u64,
    pub(crate) revision: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes_per_texel: usize,
    pub(crate) pixels: &'a TexturePixels,
    pub(crate) stride: u32,
    pub(crate) origin: UVec2,
    pub(crate) border: TileBorder,
}

impl<'a> TileSource<'a> {
    /// A whole texture.
    pub(crate) fn whole(
        texture_id: u64,
        revision: u64,
        width: u32,
        height: u32,
        bytes_per_texel: usize,
        pixels: &'a TexturePixels,
        border: TileBorder,
    ) -> Self {
        Self {
            texture_id,
            revision,
            width,
            height,
            bytes_per_texel,
            pixels,
            stride: width,
            origin: UVec2::ZERO,
            border,
        }
    }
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

    /// The tiles of `source`, built on first use or when its revision changed.
    pub(crate) fn tiles(&mut self, source: TileSource<'_>) -> Result<&TileSet> {
        let key = (source.texture_id, source.border);
        let current = self
            .sets
            .get(&key)
            .is_some_and(|set| set.revision == source.revision);
        if !current {
            let set = build_tiles(&source, self.tile_size)?;
            self.sets.insert(key, set);
        }
        Ok(&self.sets[&key])
    }

    /// Tiles built earlier for `texture_id` with `border`, without building
    /// any.
    pub(crate) fn get(&self, texture_id: u64, border: TileBorder) -> Option<&TileSet> {
        self.sets.get(&(texture_id, border))
    }

    /// The part of the bordered copy `texture_id` that a mesh repeats: `None`
    /// for any other texture. Looks through every copy, so not for each draw.
    pub(crate) fn repeated_part(&self, texture_id: u64) -> Option<UvRect> {
        self.sets
            .iter()
            .filter(|((_, border), _)| matches!(border, TileBorder::Wrapped(_)))
            .flat_map(|(_, set)| &set.tiles)
            .find(|tile| tile.texture_id == texture_id)
            .map(Tile::own_uv_rect)
    }

    /// Drop every tile of a source, adding their texture ids to `released`
    /// so the caller can release their textures.
    pub(crate) fn remove(&mut self, texture_id: u64, released: &mut Vec<u64>) {
        self.sets.retain(|(source, _), set| {
            let kept = *source != texture_id;
            if !kept {
                released.extend(set.tiles.iter().map(|tile| tile.texture_id));
            }
            kept
        });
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
    // Made here, when they aren't in memory, and let go once the tiles are cut.
    let texels = &source.pixels.read()[..];
    let row_bytes = source.stride as usize * source.bytes_per_texel;
    let rows = (source.origin.y + source.height) as usize;
    anyhow::ensure!(
        source.origin.x + source.width <= source.stride && source.pixels.len() >= row_bytes * rows,
        "tiled region {}x{} at {} does not fit {} bytes of {}-texel rows",
        source.width,
        source.height,
        source.origin,
        source.pixels.len(),
        source.stride
    );
    let tiles = match source.border {
        TileBorder::Wrapped(wrap) => vec![wrapped_tile(source, texels, tile_size, wrap)?],
        TileBorder::None | TileBorder::Neighbors => split_tiles(source, texels, tile_size)?,
    };
    Ok(TileSet {
        revision: source.revision,
        tiles,
    })
}

/// The tiles covering `source`, each with the texel past every join when
/// its border is `Neighbors`.
fn split_tiles(source: &TileSource<'_>, texels: &[u8], tile_size: UVec2) -> Result<Vec<Tile>> {
    let neighbors = source.border == TileBorder::Neighbors;
    // A border texel on each side of a tile leaves two fewer of its own,
    // along the axes that have joins.
    let step_along = |size: u32, tile: u32| match neighbors && size > tile && tile > 2 {
        true => tile - 2,
        false => tile,
    };
    let step = uvec2(
        step_along(source.width, tile_size.x),
        step_along(source.height, tile_size.y),
    );
    let mut tiles = Vec::new();
    for y in (0..source.height).step_by(step.y as usize) {
        for x in (0..source.width).step_by(step.x as usize) {
            let rect = SpriteRegionRect {
                x,
                y,
                width: step.x.min(source.width - x),
                height: step.y.min(source.height - y),
            };
            let (before, after) = if neighbors {
                (
                    uvec2((rect.x > 0) as u32, (rect.y > 0) as u32),
                    uvec2(
                        (rect.x + rect.width < source.width) as u32,
                        (rect.y + rect.height < source.height) as u32,
                    ),
                )
            } else {
                (UVec2::ZERO, UVec2::ZERO)
            };
            let texture_size = uvec2(rect.width, rect.height) + before + after;
            let origin = uvec2(rect.x, rect.y) - before;
            let mut pixels = Vec::new();
            pixels.try_reserve_exact(
                (texture_size.x * texture_size.y) as usize * source.bytes_per_texel,
            )?;
            for row in origin.y..origin.y + texture_size.y {
                pixels.extend_from_slice(source_row(source, texels, row, origin.x, texture_size.x));
            }
            tiles.push(Tile {
                rect,
                inset: before,
                size: texture_size,
                texture_id: allocate_texture_id()?,
                pixels: Arc::from(pixels.into_boxed_slice()),
            });
        }
    }
    Ok(tiles)
}

/// The whole of `source` as one tile, bordered along each axis `wrap`
/// repeats with its opposite edges, when the border fits in a texture along
/// that axis. An axis it clamps has no border: clamping hardware samples the
/// copy's edge as it would the source's. A repeating axis too large for the
/// border has none, and the shader blends across the repeat's edge itself
/// (`engine-gl`'s `u_repeat_seams`).
fn wrapped_tile(
    source: &TileSource<'_>,
    texels: &[u8],
    tile_size: UVec2,
    wrap: MeshWrap,
) -> Result<Tile> {
    let border_along = |wrap: TextureWrap, size: u32, limit: u32| {
        (wrap == TextureWrap::Repeat && size + 2 <= limit) as u32
    };
    let border = uvec2(
        border_along(wrap.horizontal, source.width, tile_size.x),
        border_along(wrap.vertical, source.height, tile_size.y),
    );
    let texture_size = uvec2(source.width, source.height) + border * 2;
    let texel = source.bytes_per_texel;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact((texture_size.x * texture_size.y) as usize * texel)?;
    let last_column = (source.width as usize - 1) * texel;
    for texture_row in 0..texture_size.y {
        // The row above the first is the last, and the row below the last
        // the first; the column left of the first is the last, and the
        // column right of the last the first.
        let row = (texture_row + source.height - border.y) % source.height;
        let row = source_row(source, texels, row, 0, source.width);
        if border.x > 0 {
            pixels.extend_from_slice(&row[last_column..last_column + texel]);
        }
        pixels.extend_from_slice(row);
        if border.x > 0 {
            pixels.extend_from_slice(&row[..texel]);
        }
    }
    Ok(Tile {
        rect: SpriteRegionRect {
            x: 0,
            y: 0,
            width: source.width,
            height: source.height,
        },
        inset: border,
        size: texture_size,
        texture_id: allocate_texture_id()?,
        pixels: Arc::from(pixels.into_boxed_slice()),
    })
}

/// `width` of `source`'s `texels`, in row `row`, from column `x`, both relative to
/// its origin.
fn source_row<'a>(
    source: &TileSource<'_>,
    texels: &'a [u8],
    row: u32,
    x: u32,
    width: u32,
) -> &'a [u8] {
    let row_bytes = source.stride as usize * source.bytes_per_texel;
    let start = (source.origin.y + row) as usize * row_bytes
        + (source.origin.x + x) as usize * source.bytes_per_texel;
    &texels[start..start + width as usize * source.bytes_per_texel]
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
    source: SpriteRegionRect,
    part: SpriteRegionRect,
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
pub(crate) fn intersect(a: SpriteRegionRect, b: SpriteRegionRect) -> Option<SpriteRegionRect> {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    (x0 < x1 && y0 < y1).then(|| SpriteRegionRect {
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

    fn rect(x: u32, y: u32, width: u32, height: u32) -> SpriteRegionRect {
        SpriteRegionRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn tiles_cover_the_source_in_row_major_order_with_copied_rows() {
        // 5x3 one-byte texels whose value is their index.
        let pixels = TexturePixels::from((0..15u8).collect::<Vec<_>>());
        let mut cache = TileCache::default();
        cache.set_tile_size(uvec2(2, 2));
        let set = cache
            .tiles(TileSource::whole(9, 0, 5, 3, 1, &pixels, TileBorder::None))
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
        let pixels = TexturePixels::from(vec![0u8; 3 * 3 * 4]);
        let source = || TileSource::whole(1, 0, 3, 3, 4, &pixels, TileBorder::None);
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
        cache
            .tiles(TileSource::whole(
                1,
                0,
                3,
                3,
                4,
                &pixels,
                TileBorder::Wrapped(MeshWrap::REPEAT),
            ))
            .unwrap();
        assert_eq!(cache.len(), 2);
        let mut released = Vec::new();
        cache.remove(1, &mut released);
        assert_eq!(cache.len(), 0);
        assert_eq!(released.len(), 2);
    }

    #[test]
    fn regions_copy_from_their_origin_and_revisions_rebuild() {
        // A 4x3 texture of one-byte texels numbered by index.
        let pixels = TexturePixels::from((0..12u8).collect::<Vec<_>>());
        let region = |revision| TileSource {
            texture_id: 3,
            revision,
            width: 2,
            height: 2,
            bytes_per_texel: 1,
            pixels: &pixels,
            stride: 4,
            origin: uvec2(1, 1),
            border: TileBorder::None,
        };
        let mut cache = TileCache::new(uvec2(8, 8));
        let first = cache.tiles(region(0)).unwrap();
        assert_eq!(first.tiles.len(), 1);
        assert_eq!(first.tiles[0].pixels.as_ref(), &[5, 6, 9, 10]);
        let id = first.tiles[0].texture_id;
        assert_eq!(cache.tiles(region(0)).unwrap().tiles[0].texture_id, id);
        assert_ne!(cache.tiles(region(1)).unwrap().tiles[0].texture_id, id);
        assert!(cache.get(3, TileBorder::None).is_some());
        assert!(cache
            .get(3, TileBorder::Wrapped(MeshWrap::REPEAT))
            .is_none());
    }

    #[test]
    fn linear_tiles_hold_the_texel_past_each_join_and_stay_within_the_tile_size() {
        // A 6x3 texture of one-byte texels numbered by index, in tiles of at
        // most 4x4: two of their own texels across, all three rows down.
        let pixels = TexturePixels::from((0..18u8).collect::<Vec<_>>());
        let mut cache = TileCache::new(uvec2(4, 4));
        let set = cache
            .tiles(TileSource::whole(
                9,
                0,
                6,
                3,
                1,
                &pixels,
                TileBorder::Neighbors,
            ))
            .unwrap();
        let rects = set.tiles.iter().map(|tile| tile.rect).collect::<Vec<_>>();
        assert_eq!(
            rects,
            [rect(0, 0, 2, 3), rect(2, 0, 2, 3), rect(4, 0, 2, 3)]
        );
        let shapes = set
            .tiles
            .iter()
            .map(|tile| (tile.inset, tile.size))
            .collect::<Vec<_>>();
        assert_eq!(
            shapes,
            [
                (uvec2(0, 0), uvec2(3, 3)),
                (uvec2(1, 0), uvec2(4, 3)),
                (uvec2(1, 0), uvec2(3, 3)),
            ]
        );
        assert_eq!(
            set.tiles[0].pixels.as_ref(),
            &[0, 1, 2, 6, 7, 8, 12, 13, 14]
        );
        assert_eq!(
            set.tiles[1].pixels.as_ref(),
            &[1, 2, 3, 4, 7, 8, 9, 10, 13, 14, 15, 16]
        );
        assert_eq!(
            set.tiles[2].pixels.as_ref(),
            &[3, 4, 5, 9, 10, 11, 15, 16, 17]
        );
        assert_eq!(
            set.tiles[1].texture_rect(rect(3, 1, 1, 2)),
            rect(2, 1, 1, 2)
        );
    }

    #[test]
    fn wrapped_copies_border_a_source_with_its_opposite_edges_when_they_fit() {
        // A 3x2 texture numbered by index: rows 0 1 2 and 3 4 5.
        let pixels = TexturePixels::from((0..6u8).collect::<Vec<_>>());
        let mut cache = TileCache::new(uvec2(8, 8));
        let set = cache
            .tiles(TileSource::whole(
                4,
                0,
                3,
                2,
                1,
                &pixels,
                TileBorder::Wrapped(MeshWrap::REPEAT),
            ))
            .unwrap();
        let [tile] = set.tiles.as_slice() else {
            panic!("a wrapped copy is one tile");
        };
        assert_eq!((tile.inset, tile.size), (uvec2(1, 1), uvec2(5, 4)));
        assert_eq!(
            tile.pixels.as_ref(),
            &[5, 3, 4, 5, 3, 2, 0, 1, 2, 0, 5, 3, 4, 5, 3, 2, 0, 1, 2, 0]
        );
        assert_eq!(
            tile.own_uv_rect(),
            UvRect {
                x: 0.2,
                y: 0.25,
                width: 0.6,
                height: 0.5
            }
        );

        let mut narrow = TileCache::new(uvec2(4, 8));
        let set = narrow
            .tiles(TileSource::whole(
                4,
                0,
                3,
                2,
                1,
                &pixels,
                TileBorder::Wrapped(MeshWrap::REPEAT),
            ))
            .unwrap();
        // Too wide for a border across, which the shader then blends; down
        // it still has one.
        assert_eq!(
            (set.tiles[0].inset, set.tiles[0].size),
            (uvec2(0, 1), uvec2(3, 4))
        );
        assert_eq!(
            set.tiles[0].pixels.as_ref(),
            &[3, 4, 5, 0, 1, 2, 3, 4, 5, 0, 1, 2]
        );
        assert_eq!(
            set.tiles[0].own_uv_rect(),
            UvRect {
                x: 0.0,
                y: 0.25,
                width: 1.0,
                height: 0.5
            }
        );
    }

    #[test]
    fn wrapped_copies_have_no_border_along_the_axes_that_dont_repeat() {
        // A 3x2 texture numbered by index: rows 0 1 2 and 3 4 5, repeating
        // across and clamped down, then the other way round. Clamping
        // hardware samples the copy's edge as it would the source's.
        let pixels = TexturePixels::from((0..6u8).collect::<Vec<_>>());
        let mut cache = TileCache::new(uvec2(8, 8));
        let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
        let set = cache
            .tiles(TileSource::whole(
                4,
                0,
                3,
                2,
                1,
                &pixels,
                TileBorder::Wrapped(across),
            ))
            .unwrap();
        assert_eq!(
            set.tiles[0].pixels.as_ref(),
            &[2, 0, 1, 2, 0, 5, 3, 4, 5, 3]
        );
        let down = MeshWrap::new(TextureWrap::ClampToEdge, TextureWrap::Repeat);
        let set = cache
            .tiles(TileSource::whole(
                4,
                0,
                3,
                2,
                1,
                &pixels,
                TileBorder::Wrapped(down),
            ))
            .unwrap();
        assert_eq!(
            set.tiles[0].pixels.as_ref(),
            &[3, 4, 5, 0, 1, 2, 3, 4, 5, 0, 1, 2]
        );
        assert_eq!(cache.len(), 2, "each wrap has a copy of its own");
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
