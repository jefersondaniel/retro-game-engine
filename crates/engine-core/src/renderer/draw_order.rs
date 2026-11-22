//! Draw order: which items draw in what order, kept per layer so that a change
//! costs what the changed layer holds, not what the scene holds (ADR 0053).
//!
//! The order itself is `(layer.priority, item.z, insertion_order)` (ADR 0009).
//! A layer's priority never changes, so only two lists can go out of date:
//!
//! - **Each layer's items**, sorted by `(z, insertion_order)` in `LayerOrder`.
//!   Creating an item adds it to a short list, and destroying one or changing
//!   its `z` marks the layer stale. Nothing moves until the next frame, when
//!   `LayerOrder::settle` applies everything a layer collected in one pass, so
//!   a thousand changes in a frame cost one pass and not a thousand.
//! - **The runs**, spans of a layer's own list that draw without another layer
//!   between them (`RunSpan`). A layer with a priority of its own is one run.
//!   Layers that share a priority interleave by `z` and are merged here.
//!
//! The merge finds where each run ends by binary search, because a run usually
//! holds many items: a large layer next to a small one with the same priority
//! costs a few comparisons per run, not a walk over the large layer.
//!
//! A run's items stay the same as long as its layer's contents and run
//! boundaries do, so `Layer::record_run_end` moves the layer's order revision
//! only when a boundary moved. Bullets on a layer sharing a priority with a
//! level therefore leave the level's geometry alone unless they land between
//! its items (`RunStamp`, `layer_runs.rs`).
//!
//! Godot also keeps a list per parent and sorts only a dirty one
//! (`children_order_dirty` in `servers/rendering/renderer_canvas_cull.cpp`,
//! b251066), though its lists hold sibling order and `z_index` is handled apart.
//! Extraction and the stamps themselves belong in `layer_runs.rs`.

use super::item_store::{IdMap, ItemStore};
use super::layer_runs::RunSpan;
use super::mesh::Mesh;
use super::sprite::Sprite;
use super::{ItemId, Layer, LayerId, Renderer};
use crate::text::TextItem;

/// One item in a layer's draw order.
#[derive(Debug, Clone, Copy)]
pub(super) struct OrderedItem {
    pub(super) z: i32,
    pub(super) insertion_order: u64,
    pub(super) kind: OrderedItemKind,
    /// Where the item lives in its `ItemStore`.
    pub(super) slot: u32,
}

impl OrderedItem {
    /// Insertion order makes every key unique, so an unstable sort gives the
    /// same order as a stable one without its scratch allocation.
    fn key(&self) -> (i32, u64) {
        (self.z, self.insertion_order)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum OrderedItemKind {
    Sprite(ItemId),
    Text(ItemId),
    Mesh(ItemId),
}

/// A layer's items in draw order, and where its runs end.
#[derive(Debug, Clone, Default)]
pub(super) struct LayerOrder {
    /// Sorted by `(z, insertion_order)`. Between frames, entries may name items
    /// that are gone or have another `z`; `stale` says so.
    items: Vec<OrderedItem>,
    /// Created since the layer last settled. Together with `items`, this holds
    /// every item on the layer.
    created: Vec<OrderedItem>,
    /// Something in `items` or `created` may be out of date.
    stale: bool,
    /// Where each of the layer's runs ends in `items`. A run starts where the
    /// one before it ended, so this describes all of them.
    run_ends: Vec<u32>,
    /// Where each of the layer's runs is in the frame's runs
    /// (`DrawOrder::spans`, and the run list made from it).
    run_indices: Vec<u32>,
}

impl LayerOrder {
    pub(super) fn item_created(&mut self, item: OrderedItem) {
        self.created.push(item);
    }

    /// An item was destroyed or changed its `z`. Finding its entry now would
    /// cost a search per change; settling looks at each entry once.
    pub(super) fn mark_stale(&mut self) {
        self.stale = true;
    }

    /// The layer's settled items in draw order.
    pub(super) fn items(&self) -> &[OrderedItem] {
        &self.items
    }

    /// Where the layer's runs are in the frame's runs, by ordinal.
    pub(super) fn run_indices(&self) -> &[u32] {
        &self.run_indices
    }

    /// Lend out the settled items, so extraction can read them while it changes
    /// the rest of the renderer without a map lookup per item. Runs are spans
    /// of this list, so give it back with `return_items`.
    pub(super) fn take_items(&mut self) -> Vec<OrderedItem> {
        std::mem::take(&mut self.items)
    }

    pub(super) fn return_items(&mut self, items: Vec<OrderedItem>) {
        self.items = items;
    }

    /// Every item on the layer, whether or not it has settled yet, and possibly
    /// some that are gone already.
    pub(super) fn all_entries(&self) -> impl Iterator<Item = &OrderedItem> {
        self.items.iter().chain(&self.created)
    }

    /// Apply what changed since the last frame. `current_z` gives an item's
    /// `z`, or `None` if it no longer exists.
    ///
    /// Cost: nothing if the layer did not change; one lookup per entry if an
    /// item was destroyed or moved; otherwise just the new items, because they
    /// usually sort last. Allocates only when the layer outgrows its capacity.
    fn settle(&mut self, current_z: impl Fn(&OrderedItem) -> Option<i32>) {
        if self.stale {
            self.stale = false;
            self.created.retain_mut(|item| match current_z(item) {
                Some(z) => {
                    item.z = z;
                    true
                }
                None => false,
            });
            // What keeps its `z` stays sorted, so only moved items need sorting.
            let moved = &mut self.created;
            self.items.retain(|item| match current_z(item) {
                Some(z) if z == item.z => true,
                Some(z) => {
                    moved.push(OrderedItem { z, ..*item });
                    false
                }
                None => false,
            });
        }
        if self.created.is_empty() {
            return;
        }
        self.created.sort_unstable_by_key(OrderedItem::key);
        self.merge_created();
    }

    /// Merge the sorted `created` into `items` from the back, which needs no
    /// scratch space and stops as soon as the new items are placed.
    fn merge_created(&mut self) {
        let mut from_items = self.items.len();
        let mut from_created = self.created.len();
        self.items.extend_from_slice(&self.created);
        let mut write = self.items.len();
        while from_created > 0 {
            write -= 1;
            let new = self.created[from_created - 1];
            if from_items > 0 && self.items[from_items - 1].key() > new.key() {
                self.items[write] = self.items[from_items - 1];
                from_items -= 1;
            } else {
                self.items[write] = new;
                from_created -= 1;
            }
        }
        self.created.clear();
    }
}

impl Layer {
    /// Note that run `ordinal` of this layer ends at `end` and is run `index`
    /// of the frame. Moving a boundary changes which items the layer's runs
    /// hold, so they are extracted again; a layer's runs share their stamp,
    /// so all of them are.
    fn record_run_end(&mut self, ordinal: u32, end: usize, index: usize) {
        let end = end as u32;
        let ordinal = ordinal as usize;
        self.order.run_indices.truncate(ordinal);
        self.order.run_indices.push(index as u32);
        if self.order.run_ends.get(ordinal) != Some(&end) {
            self.order.run_ends.truncate(ordinal);
            self.order.run_ends.push(end);
            self.changes.runs_moved();
        }
    }

    /// The layer has `count` runs this frame. Losing runs off the end moves no
    /// boundary worth noting: the last run always ends at the end of `items`,
    /// so the list got shorter, which already changed the layer's contents.
    fn finish_runs(&mut self, count: u32) {
        self.order.run_ends.truncate(count as usize);
        self.order.run_indices.truncate(count as usize);
    }
}

/// A layer the merge has not finished, and where it has got to.
#[derive(Debug, Clone, Copy)]
struct MergeHead {
    layer: LayerId,
    cursor: usize,
    ordinal: u32,
    key: (i32, u64),
}

/// The order of layers and of this frame's runs.
#[derive(Debug, Default)]
pub(super) struct DrawOrder {
    /// Live layers sorted by priority. Layers with equal priority are in no
    /// particular order: insertion order breaks every tie between their items.
    priorities: Vec<(i32, LayerId)>,
    /// This frame's runs, in draw order.
    pub(super) spans: Vec<RunSpan>,
    /// Reused by every merge.
    heads: Vec<MergeHead>,
    /// An item or layer was created, destroyed, or changed its `z`.
    dirty: bool,
    /// Moves on every rebuild of `spans`, so the run list knows to list
    /// every run again (`run_list.rs`).
    generation: u64,
}

impl DrawOrder {
    pub(super) fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn layer_created(&mut self, priority: i32, layer: LayerId) {
        let at = self.priorities.partition_point(|(p, _)| *p <= priority);
        self.priorities.insert(at, (priority, layer));
        self.dirty = true;
    }

    pub(super) fn layer_destroyed(&mut self, priority: i32, layer: LayerId) {
        let start = self.priorities.partition_point(|(p, _)| *p < priority);
        if let Some(found) = self.priorities[start..]
            .iter()
            .position(|(_, id)| *id == layer)
        {
            self.priorities.remove(start + found);
        }
        self.dirty = true;
    }
}

impl Renderer {
    /// Settle the layers that changed and list this frame's runs.
    pub(super) fn rebuild_draw_order_if_dirty(&mut self) {
        if !self.draw_order.dirty {
            return;
        }
        self.draw_order.dirty = false;
        self.draw_order.generation += 1;
        let Self {
            draw_order,
            layers,
            sprites,
            texts,
            meshes,
            ..
        } = self;
        let DrawOrder {
            priorities,
            spans,
            heads,
            ..
        } = draw_order;
        spans.clear();
        for group in priorities.chunk_by(|a, b| a.0 == b.0) {
            heads.clear();
            for (_, id) in group {
                let Some(layer) = layers.get_mut(id) else {
                    continue;
                };
                layer
                    .order
                    .settle(|item| current_z(sprites, texts, meshes, item));
                match layer.order.items.first() {
                    Some(first) => heads.push(MergeHead {
                        layer: *id,
                        cursor: 0,
                        ordinal: 0,
                        key: first.key(),
                    }),
                    None => layer.finish_runs(0),
                }
            }
            merge_group(heads, layers, spans);
        }
    }
}

fn current_z(
    sprites: &ItemStore<Sprite>,
    texts: &ItemStore<TextItem>,
    meshes: &ItemStore<Mesh>,
    entry: &OrderedItem,
) -> Option<i32> {
    match entry.kind {
        OrderedItemKind::Sprite(item) => sprites.at(entry.slot, item).map(|sprite| sprite.z),
        OrderedItemKind::Text(item) => texts.at(entry.slot, item).map(|text| text.z),
        OrderedItemKind::Mesh(item) => meshes.at(entry.slot, item).map(|mesh| mesh.z),
    }
}

/// Split layers of one priority into runs, in draw order. Each step takes the
/// layer whose next item draws first, up to the next item of any other layer.
///
/// Costs `runs * (layers + log items)`. The scan over heads could be a heap, but
/// layers sharing a priority are few in practice and it only runs when something
/// changed. It stays cheaper than drawing that many runs.
fn merge_group(
    heads: &mut Vec<MergeHead>,
    layers: &mut IdMap<LayerId, Layer>,
    spans: &mut Vec<RunSpan>,
) {
    while !heads.is_empty() {
        let mut first = 0;
        let mut next_key = None;
        for (index, head) in heads.iter().enumerate().skip(1) {
            if head.key < heads[first].key {
                next_key = Some(heads[first].key);
                first = index;
            } else if next_key.is_none_or(|key| head.key < key) {
                next_key = Some(head.key);
            }
        }
        let head = &mut heads[first];
        let Some(layer) = layers.get_mut(&head.layer) else {
            heads.swap_remove(first);
            continue;
        };
        let rest = &layer.order.items[head.cursor..];
        let end = head.cursor
            + next_key.map_or(rest.len(), |next| {
                rest.partition_point(|item| item.key() < next)
            });
        layer.record_run_end(head.ordinal, end, spans.len());
        spans.push(RunSpan {
            layer: head.layer,
            ordinal: head.ordinal,
            start: head.cursor,
            end,
        });
        head.ordinal += 1;
        head.cursor = end;
        match layer.order.items.get(end) {
            Some(item) => head.key = item.key(),
            None => {
                layer.finish_runs(head.ordinal);
                heads.swap_remove(first);
            }
        }
    }
}

#[cfg(test)]
impl Renderer {
    /// The items of each of this frame's runs, in draw order, in the same order
    /// as the list `begin_render_frame` returns.
    pub(crate) fn runs_for_tests(&mut self) -> Vec<(LayerId, Vec<ItemId>)> {
        self.rebuild_draw_order_if_dirty();
        let spans = &self.draw_order.spans;
        spans
            .iter()
            .map(|span| {
                let items = self.layers[&span.layer].order.items()[span.start..span.end]
                    .iter()
                    .map(|entry| {
                        let (OrderedItemKind::Sprite(item)
                        | OrderedItemKind::Text(item)
                        | OrderedItemKind::Mesh(item)) = entry.kind;
                        item
                    })
                    .collect();
                (span.layer, items)
            })
            .collect()
    }
}
