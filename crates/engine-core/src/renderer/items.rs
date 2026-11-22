//! Creating, changing, and destroying retained items: sprites, meshes, text.
//!
//! Every item lives on a layer. Changes are tracked per layer so hosts can
//! reuse what they extracted and uploaded for a layer that did not change
//! (`layer_runs.rs`, ADR 0044): creating or destroying an item, and any
//! mutation that sets a value different from the current one, marks its
//! layer changed. Mutations that resend the current values change nothing,
//! so games that send every field each frame still keep their layers cached.
//! A new depth (`z`) also re-sorts the draw order; hiding or showing an item
//! does not, so a hidden item keeps its place.

use crate::resources::OwnedId;
use crate::text::{TextInit, TextItem, TextMutation};
use crate::{HandleKind, Result, StaleHandle};

use super::draw_order::{OrderedItem, OrderedItemKind};
use super::mesh::Mesh;
use super::sprite::Sprite;
use super::{
    validate_mesh_source, validate_sprite_source, ItemId, LayerId, MeshInit, MeshMutation,
    MeshVertex, Renderer, SpriteInit, SpriteMutation, SpriteSource,
};

/// Assign `$value` to `$target` when it is set and differs, noting that
/// something changed.
macro_rules! assign_changed {
    ($changed:ident, $target:expr, $value:expr) => {
        if let Some(value) = $value {
            if $target != value {
                $target = value;
                $changed = true;
            }
        }
    };
}

impl Renderer {
    pub fn create_sprite(&mut self, source: SpriteSource, init: SpriteInit) -> Result<ItemId> {
        self.ensure_live_layer(init.layer)?;
        validate_sprite_source(self, &source)?;
        let (id, insertion_order) = self.next_item();
        let (layer, z) = (init.layer, init.z);
        self.source_uses.add((&source).into());
        let slot = self
            .sprites
            .insert(id, Sprite::from_init(source, init, insertion_order));
        self.item_created(layer, z, insertion_order, OrderedItemKind::Sprite(id), slot);
        Ok(id)
    }

    pub fn update_sprite(&mut self, item: ItemId, mutation: SpriteMutation) -> Result<()> {
        self.ensure_item_owner(item)?;
        if !self.sprites.contains_key(&item) {
            return Err(stale_item(item));
        }
        if let Some(source) = mutation.source.as_ref() {
            validate_sprite_source(self, source)?;
        }
        let sprite = self
            .sprites
            .get_mut(&item)
            .ok_or_else(|| stale_item(item))?;
        let mut changed = false;
        let previous = (&sprite.source).into();
        assign_changed!(changed, sprite.source, mutation.source);
        self.source_uses.replace(previous, (&sprite.source).into());
        assign_changed!(changed, sprite.position, mutation.position);
        assign_changed!(changed, sprite.scale, mutation.scale);
        assign_changed!(changed, sprite.rotation, mutation.rotation);
        assign_changed!(changed, sprite.origin, mutation.origin);
        assign_changed!(changed, sprite.local_transform, mutation.local_transform);
        assign_changed!(changed, sprite.flip_h, mutation.flip_h);
        assign_changed!(changed, sprite.flip_v, mutation.flip_v);
        assign_changed!(changed, sprite.color_mod, mutation.color_mod);
        assign_changed!(changed, sprite.color_transform, mutation.color_transform);
        assign_changed!(changed, sprite.blend, mutation.blend);
        assign_changed!(changed, sprite.clip, mutation.clip);
        assign_changed!(changed, sprite.visible, mutation.visible);
        let mut reordered = false;
        assign_changed!(reordered, sprite.z, mutation.z);
        let layer = sprite.layer;
        self.item_changed(layer, changed, reordered);
        Ok(())
    }

    pub fn create_mesh(&mut self, init: MeshInit) -> Result<ItemId> {
        self.ensure_live_layer(init.layer)?;
        validate_mesh_source(self, init.source, &init.geometry, init.wrap)?;
        let (id, insertion_order) = self.next_item();
        let (layer, z) = (init.layer, init.z);
        self.source_uses.add(init.source.into());
        let slot = self.meshes.insert(id, Mesh::from_init(init));
        self.item_created(layer, z, insertion_order, OrderedItemKind::Mesh(id), slot);
        Ok(id)
    }

    pub fn update_mesh(&mut self, item: ItemId, mutation: MeshMutation) -> Result<()> {
        self.ensure_item_owner(item)?;
        let existing = self.meshes.get(&item).ok_or_else(|| stale_item(item))?;
        let next_source = mutation.source.unwrap_or(existing.source);
        let next_wrap = mutation.wrap.unwrap_or(existing.wrap);
        let next_geometry = mutation.geometry.as_ref().unwrap_or(&existing.geometry);
        super::validate_mesh_source(self, next_source, next_geometry, next_wrap)?;

        let mesh = self.meshes.get_mut(&item).ok_or_else(|| stale_item(item))?;
        let mut changed = false;
        if let Some(source) = mutation.source.filter(|source| *source != mesh.source) {
            self.source_uses.replace(mesh.source.into(), source.into());
            mesh.source = source;
            mesh.warned_oversized = false;
            changed = true;
        }
        // Geometry is compared by identity: comparing every vertex would cost
        // as much as extracting the mesh again.
        if let Some(geometry) = mutation
            .geometry
            .filter(|geometry| !geometry.same_as(&mesh.geometry))
        {
            mesh.geometry = geometry;
            mesh.spare_vertices = None;
            changed = true;
        }
        assign_changed!(changed, mesh.wrap, mutation.wrap);
        assign_changed!(changed, mesh.position, mutation.position);
        assign_changed!(changed, mesh.scale, mutation.scale);
        assign_changed!(changed, mesh.rotation, mutation.rotation);
        assign_changed!(changed, mesh.origin, mutation.origin);
        assign_changed!(changed, mesh.local_transform, mutation.local_transform);
        assign_changed!(changed, mesh.color_mod, mutation.color_mod);
        assign_changed!(changed, mesh.color_transform, mutation.color_transform);
        assign_changed!(changed, mesh.blend, mutation.blend);
        assign_changed!(changed, mesh.clip, mutation.clip);
        assign_changed!(changed, mesh.visible, mutation.visible);
        let mut reordered = false;
        assign_changed!(reordered, mesh.z, mutation.z);
        let layer = mesh.layer;
        self.item_changed(layer, changed, reordered);
        Ok(())
    }

    /// Rewrite a mesh's vertices in place, keeping its triangles: `edit`
    /// receives the current vertices to change. The result is checked like
    /// new geometry, and an invalid one leaves the mesh unchanged. After the
    /// first call this allocates nothing; send new geometry through
    /// `MeshMutation::geometry` to change the vertex count or the triangles.
    pub fn update_mesh_vertices(
        &mut self,
        item: ItemId,
        edit: impl FnOnce(&mut [MeshVertex]),
    ) -> Result<()> {
        self.ensure_item_owner(item)?;
        let mesh = self.meshes.get_mut(&item).ok_or_else(|| stale_item(item))?;
        let changed = mesh.edit_vertices(edit)?;
        let layer = mesh.layer;
        self.item_changed(layer, changed, false);
        Ok(())
    }

    pub fn create_text(&mut self, init: TextInit) -> Result<ItemId> {
        if init.font_size == 0 {
            anyhow::bail!("text font size must be non-zero");
        }
        self.ensure_live_layer(init.layer)?;
        self.ensure_font_owner(init.font)?;
        if self
            .owner
            .with_store(|stores| stores.font(init.font).is_none())
        {
            return Err(StaleHandle {
                kind: HandleKind::Font,
                id: init.font.debug_id(),
            }
            .into());
        }
        let palette_row = self.palette_fonts.acquire_text_row(
            init.font,
            init.palette.as_ref(),
            &mut self.palette_rows,
            &self.gpu_uses,
        )?;
        let (id, insertion_order) = self.next_item();
        let (layer, z) = (init.layer, init.z);
        let mut text = TextItem::from_init(init);
        text.palette_row = palette_row;
        let slot = self.texts.insert(id, text);
        self.item_created(layer, z, insertion_order, OrderedItemKind::Text(id), slot);
        Ok(id)
    }

    pub fn update_text(&mut self, item: ItemId, mutation: TextMutation) -> Result<()> {
        self.ensure_item_owner(item)?;
        if !self.texts.contains_key(&item) {
            return Err(stale_item(item));
        }
        if let Some(font) = mutation.font {
            self.ensure_font_owner(font)?;
            if self.owner.with_store(|stores| stores.font(font).is_none()) {
                return Err(StaleHandle {
                    kind: HandleKind::Font,
                    id: font.debug_id(),
                }
                .into());
            }
        }
        if mutation.font_size == Some(0) {
            anyhow::bail!("text font size must be non-zero");
        }
        let text = self.texts.get(&item).ok_or_else(|| stale_item(item))?;
        let new_font = mutation.font.unwrap_or(text.font);
        let new_palette = match &mutation.palette {
            Some(palette) => palette.as_ref(),
            None => text.palette.as_ref(),
        };
        // The palette's row follows the palette and the font's mask; take
        // the new one before letting go of the old, so a shared row survives.
        let palette_changed = new_font != text.font || new_palette != text.palette.as_ref();
        let new_row = if palette_changed {
            Some(self.palette_fonts.acquire_text_row(
                new_font,
                new_palette,
                &mut self.palette_rows,
                &self.gpu_uses,
            )?)
        } else {
            None
        };
        let text = self.texts.get_mut(&item).ok_or_else(|| stale_item(item))?;
        if let Some(new_row) = new_row {
            if let Some(old_row) = std::mem::replace(&mut text.palette_row, new_row) {
                self.palette_rows.release(old_row);
            }
        }
        let mut relayout = false;
        assign_changed!(relayout, text.text, mutation.text);
        assign_changed!(relayout, text.font, mutation.font);
        assign_changed!(relayout, text.font_size, mutation.font_size);
        assign_changed!(relayout, text.options, mutation.options);
        if relayout {
            text.mark_layout_dirty();
        }
        let mut changed = relayout;
        assign_changed!(changed, text.palette, mutation.palette);
        assign_changed!(changed, text.position, mutation.position);
        assign_changed!(changed, text.scale, mutation.scale);
        assign_changed!(changed, text.color, mutation.color);
        assign_changed!(changed, text.color_transform, mutation.color_transform);
        assign_changed!(changed, text.blend, mutation.blend);
        assign_changed!(changed, text.clip, mutation.clip);
        assign_changed!(changed, text.visible, mutation.visible);
        let mut reordered = false;
        assign_changed!(reordered, text.z, mutation.z);
        let layer = text.layer;
        self.item_changed(layer, changed, reordered);
        Ok(())
    }

    /// Write `text` in a text item by copying it into the item's own string,
    /// the way a Bevy `Text` is changed in place. Once that string has grown
    /// to a text's length, changing it allocates nothing, which suits a timer
    /// or a score that changes every second. The item is laid out again only
    /// when the text differs. `update_text` with `TextMutation::text` takes an
    /// owned `String` instead.
    pub fn set_text(&mut self, item: ItemId, text: &str) -> Result<()> {
        self.ensure_item_owner(item)?;
        let written = self.texts.get_mut(&item).ok_or_else(|| stale_item(item))?;
        if written.text == text {
            return Ok(());
        }
        written.text.clear();
        written.text.push_str(text);
        written.mark_layout_dirty();
        let layer = written.layer;
        self.item_changed(layer, true, false);
        Ok(())
    }

    pub fn destroy_item(&mut self, item: ItemId) -> Result<()> {
        if item.owner() != self.owner.id() {
            return Ok(());
        }
        let layer = if let Some(sprite) = self.sprites.remove(&item) {
            self.source_uses.remove((&sprite.source).into());
            Some(sprite.layer)
        } else if let Some(text) = self.texts.remove(&item) {
            if let Some(row) = text.palette_row {
                self.palette_rows.release(row);
            }
            Some(text.layer)
        } else {
            self.meshes.remove(&item).map(|mesh| {
                self.source_uses.remove(mesh.source.into());
                mesh.layer
            })
        };
        if let Some(layer) = layer {
            self.item_left_its_place(layer);
        }
        Ok(())
    }

    /// Remove every sprite, mesh and text the predicates select (a freed
    /// image, variant, region or font took them along), and mark their
    /// layers changed. Only those layers are extracted again.
    pub(super) fn remove_items_where(
        &mut self,
        mut sprite: impl FnMut(&Sprite) -> bool,
        mut mesh: impl FnMut(&Mesh) -> bool,
        mut text: impl FnMut(&TextItem) -> bool,
    ) {
        let mut layers = Vec::new();
        let uses = &mut self.source_uses;
        self.sprites.retain(|item| {
            let remove = sprite(item);
            if remove {
                layers.push(item.layer);
                uses.remove((&item.source).into());
            }
            !remove
        });
        self.meshes.retain(|item| {
            let remove = mesh(item);
            if remove {
                layers.push(item.layer);
                uses.remove(item.source.into());
            }
            !remove
        });
        let palette_rows = &mut self.palette_rows;
        self.texts.retain(|item| {
            let remove = text(item);
            if remove {
                layers.push(item.layer);
                if let Some(row) = item.palette_row {
                    palette_rows.release(row);
                }
            }
            !remove
        });
        for layer in layers {
            self.item_left_its_place(layer);
        }
    }

    fn next_item(&mut self) -> (ItemId, u64) {
        let id = ItemId(OwnedId::new(self.owner.id(), self.next_item_id));
        self.next_item_id += 1;
        let insertion_order = self.next_insertion_order;
        self.next_insertion_order += 1;
        (id, insertion_order)
    }

    fn ensure_live_layer(&self, layer: LayerId) -> Result<()> {
        self.ensure_layer_owner(layer)?;
        if !self.layers.contains_key(&layer) {
            return Err(StaleHandle {
                kind: HandleKind::Layer,
                id: layer.raw(),
            }
            .into());
        }
        Ok(())
    }

    /// An item was created on `layer`: its contents and the draw order changed.
    fn item_created(
        &mut self,
        layer: LayerId,
        z: i32,
        insertion_order: u64,
        kind: OrderedItemKind,
        slot: u32,
    ) {
        if let Some(state) = self.layers.get_mut(&layer) {
            state.order.item_created(OrderedItem {
                z,
                insertion_order,
                kind,
                slot,
            });
            state.changes.content_changed(&mut self.runs.changed_layers);
        }
        self.draw_order.mark_dirty();
    }

    fn item_changed(&mut self, layer: LayerId, changed: bool, reordered: bool) {
        if reordered {
            self.item_left_its_place(layer);
        } else if changed {
            self.mark_layer_changed(layer);
        }
    }

    /// An item was removed from `layer` or moved within it: an entry in the
    /// layer's order no longer matches, and its contents changed.
    fn item_left_its_place(&mut self, layer: LayerId) {
        if let Some(state) = self.layers.get_mut(&layer) {
            state.order.mark_stale();
            state.changes.content_changed(&mut self.runs.changed_layers);
        }
        self.draw_order.mark_dirty();
    }
}

fn stale_item(item: ItemId) -> anyhow::Error {
    StaleHandle {
        kind: HandleKind::Item,
        id: item.raw(),
    }
    .into()
}
