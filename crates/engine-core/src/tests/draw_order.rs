//! Draw order kept per layer (ADR 0053).
//!
//! The order must stay exactly `(layer.priority, item.z, insertion_order)`
//! whatever a game does, and hosts must be able to trust a run's stamp: the
//! randomized test checks both against a plain model after every frame. The
//! others pin down what a change costs, in terms of which runs it disturbs.

use std::collections::HashMap;

use super::bitmap_font_rendering::tiny_bitmap_font;
use super::*;
use crate::host::{begin_render_frame, RenderRun, RendererOutputContext};
use crate::renderer::{RunKey, RunStamp};

fn context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

fn stamps(renderer: &mut Renderer) -> Vec<RenderRun> {
    let mut runs = Vec::new();
    let context = context(renderer);
    begin_render_frame(renderer, context, &mut runs);
    runs
}

/// The items in draw order, across runs.
fn order(renderer: &mut Renderer) -> Vec<ItemId> {
    renderer
        .runs_for_tests()
        .into_iter()
        .flat_map(|(_, items)| items)
        .collect()
}

struct Scene {
    renderer: Renderer,
    image: Image,
}

impl Scene {
    fn new() -> Result<Self> {
        let mut renderer = test_renderer(RendererConfig::default())?;
        let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
        Ok(Self { renderer, image })
    }

    fn layer(&mut self, priority: i32) -> Result<LayerId> {
        self.renderer.create_layer(LayerConfig { priority })
    }

    fn sprite(&mut self, layer: LayerId, z: i32) -> Result<ItemId> {
        self.renderer
            .create_sprite(SpriteSource::Image(self.image), SpriteInit::new(layer).z(z))
    }

    fn set_z(&mut self, item: ItemId, z: i32) -> Result<()> {
        self.renderer
            .update_sprite(item, SpriteMutation::new().z(z))
    }
}

#[test]
fn items_sort_by_z_then_creation_within_a_layer() -> Result<()> {
    let mut scene = Scene::new()?;
    let layer = scene.layer(0)?;
    let a = scene.sprite(layer, 5)?;
    let b = scene.sprite(layer, -1)?;
    let c = scene.sprite(layer, 5)?;
    assert_eq!(order(&mut scene.renderer), [b, a, c]);

    // Lower than what has settled, so it cannot just go last.
    let d = scene.sprite(layer, 0)?;
    assert_eq!(order(&mut scene.renderer), [b, d, a, c]);
    Ok(())
}

#[test]
fn an_item_moved_away_and_back_in_one_frame_stays_once() -> Result<()> {
    let mut scene = Scene::new()?;
    let layer = scene.layer(0)?;
    let a = scene.sprite(layer, 0)?;
    let b = scene.sprite(layer, 1)?;
    assert_eq!(order(&mut scene.renderer), [a, b]);

    scene.set_z(a, 7)?;
    scene.set_z(a, 0)?;
    assert_eq!(order(&mut scene.renderer), [a, b]);

    scene.set_z(a, 7)?;
    scene.set_z(a, 3)?;
    assert_eq!(order(&mut scene.renderer), [b, a]);
    Ok(())
}

#[test]
fn an_item_changed_in_the_frame_it_was_created_uses_its_last_values() -> Result<()> {
    let mut scene = Scene::new()?;
    let layer = scene.layer(0)?;
    let a = scene.sprite(layer, 0)?;
    assert_eq!(order(&mut scene.renderer), [a]);

    let moved = scene.sprite(layer, 5)?;
    scene.set_z(moved, -5)?;
    let gone = scene.sprite(layer, 1)?;
    scene.renderer.destroy_item(gone)?;
    assert_eq!(order(&mut scene.renderer), [moved, a]);
    Ok(())
}

#[test]
fn destroying_a_layer_removes_its_items_even_if_they_have_not_settled() -> Result<()> {
    let mut scene = Scene::new()?;
    let layer = scene.layer(0)?;
    let other = scene.layer(0)?;
    let settled = scene.sprite(layer, 0)?;
    let kept = scene.sprite(other, 1)?;
    assert_eq!(order(&mut scene.renderer), [settled, kept]);

    let fresh = scene.sprite(layer, 2)?;
    scene.renderer.destroy_layer(layer)?;
    assert_eq!(order(&mut scene.renderer), [kept]);
    for item in [settled, fresh] {
        assert!(
            scene
                .renderer
                .update_sprite(item, SpriteMutation::new().z(9))
                .is_err(),
            "the item went with its layer"
        );
    }
    Ok(())
}

#[test]
fn a_new_item_leaves_a_layer_sharing_its_priority_alone() -> Result<()> {
    let mut scene = Scene::new()?;
    let level = scene.layer(0)?;
    let bullets = scene.layer(0)?;
    for _ in 0..100 {
        scene.sprite(level, 0)?;
    }
    scene.sprite(bullets, 0)?;
    let before = stamps(&mut scene.renderer);
    assert_eq!(before.len(), 2);

    let bullet = scene.sprite(bullets, 0)?;
    let after = stamps(&mut scene.renderer);
    assert_eq!(after[0].stamp, before[0].stamp, "the level did not change");
    assert_ne!(after[1].stamp, before[1].stamp);

    scene.renderer.destroy_item(bullet)?;
    let after = stamps(&mut scene.renderer);
    assert_eq!(after[0].stamp, before[0].stamp, "the level did not change");
    Ok(())
}

#[test]
fn an_item_landing_between_another_layers_items_splits_it_and_changes_its_stamp() -> Result<()> {
    let mut scene = Scene::new()?;
    let level = scene.layer(0)?;
    let bullets = scene.layer(0)?;
    let low = scene.sprite(level, 0)?;
    let high = scene.sprite(level, 10)?;
    let before = stamps(&mut scene.renderer);
    assert_eq!(before.len(), 1);

    let between = scene.sprite(bullets, 5)?;
    let after = stamps(&mut scene.renderer);
    assert_eq!(after.len(), 3);
    assert_ne!(after[0].stamp, before[0].stamp, "the run lost an item");
    assert_eq!(order(&mut scene.renderer), [low, between, high]);

    // And the layer's runs join again when it leaves.
    scene.renderer.destroy_item(between)?;
    let joined = stamps(&mut scene.renderer);
    assert_eq!(joined.len(), 1);
    assert_ne!(joined[0].stamp, after[0].stamp, "the run gained an item");
    assert_eq!(order(&mut scene.renderer), [low, high]);
    Ok(())
}

#[test]
fn a_layer_leaving_a_shared_priority_rejoins_the_runs_of_the_other() -> Result<()> {
    let mut scene = Scene::new()?;
    let kept = scene.layer(0)?;
    let leaving = scene.layer(0)?;
    let low = scene.sprite(kept, 0)?;
    scene.sprite(leaving, 1)?;
    let high = scene.sprite(kept, 2)?;
    let before = stamps(&mut scene.renderer);
    assert_eq!(before.len(), 3);

    scene.renderer.destroy_layer(leaving)?;
    let after = stamps(&mut scene.renderer);
    assert_eq!(after.len(), 1);
    assert_ne!(after[0].stamp, before[0].stamp, "the run holds more now");
    assert_eq!(order(&mut scene.renderer), [low, high]);
    Ok(())
}

#[test]
fn a_change_on_one_layer_keeps_the_stamps_of_layers_with_other_priorities() -> Result<()> {
    let mut scene = Scene::new()?;
    let level = scene.layer(0)?;
    let top = scene.layer(10)?;
    scene.sprite(level, 0)?;
    let moved = scene.sprite(top, 0)?;
    let before = stamps(&mut scene.renderer);

    scene.sprite(top, 3)?;
    scene.set_z(moved, 9)?;
    let after = stamps(&mut scene.renderer);
    assert_eq!(after[0].stamp, before[0].stamp);
    assert_ne!(after[1].stamp, before[1].stamp);
    Ok(())
}

#[test]
fn layer_order_ignores_the_order_layers_were_created() -> Result<()> {
    let mut scene = Scene::new()?;
    let top = scene.layer(5)?;
    let bottom = scene.layer(-5)?;
    let middle = scene.layer(0)?;
    let a = scene.sprite(top, 0)?;
    let b = scene.sprite(bottom, 0)?;
    let c = scene.sprite(middle, 0)?;
    assert_eq!(order(&mut scene.renderer), [b, c, a]);
    Ok(())
}

/// A small deterministic generator, so a failure names a seed and repeats.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Sprite,
    Mesh,
    Text,
}

#[derive(Clone, Copy)]
struct ModelItem {
    item: ItemId,
    kind: Kind,
    layer: LayerId,
    z: i32,
    created: u64,
}

/// What the renderer must draw, kept the simplest way there is.
#[derive(Default)]
struct Model {
    layers: Vec<(LayerId, i32)>,
    items: Vec<ModelItem>,
    next_created: u64,
}

impl Model {
    fn order(&self) -> Vec<ItemId> {
        let mut items: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                let priority = self
                    .layers
                    .iter()
                    .find(|(layer, _)| *layer == item.layer)
                    .expect("items only exist on live layers")
                    .1;
                ((priority, item.z, item.created), item.item)
            })
            .collect();
        items.sort_by_key(|(key, _)| *key);
        items.into_iter().map(|(_, item)| item).collect()
    }
}

/// Apply one random change to the renderer and to the model.
fn random_change(
    random: &mut Random,
    renderer: &mut Renderer,
    model: &mut Model,
    image: Image,
    font: Font,
) -> Result<()> {
    let z = random.below(7) as i32 - 3;
    match random.below(100) {
        // Few priorities, so layers often share one.
        0..=4 => {
            let priority = [0, 0, 10, 20][random.below(4)];
            let layer = renderer.create_layer(LayerConfig { priority })?;
            model.layers.push((layer, priority));
        }
        5..=7 if model.layers.len() > 1 => {
            let (layer, _) = model.layers.swap_remove(random.below(model.layers.len()));
            renderer.destroy_layer(layer)?;
            model.items.retain(|item| item.layer != layer);
        }
        8..=54 if !model.layers.is_empty() => {
            let layer = model.layers[random.below(model.layers.len())].0;
            let (item, kind) = match random.below(5) {
                0 => {
                    let vertex = MeshVertex {
                        position: vec2(0.0, 0.0),
                        uv: vec2(0.0, 0.0),
                        color: Color::rgb(1.0, 1.0, 1.0),
                    };
                    let geometry = MeshGeometry::indexed_triangles(vec![vertex; 3], vec![0, 1, 2])?;
                    let init = MeshInit::new(layer, MeshSource::Image(image), geometry).z(z);
                    (renderer.create_mesh(init)?, Kind::Mesh)
                }
                1 => {
                    let init = TextInit::new(font, layer).text("A").z(z);
                    (renderer.create_text(init)?, Kind::Text)
                }
                _ => {
                    let init = SpriteInit::new(layer).z(z);
                    (
                        renderer.create_sprite(SpriteSource::Image(image), init)?,
                        Kind::Sprite,
                    )
                }
            };
            model.items.push(ModelItem {
                item,
                kind,
                layer,
                z,
                created: model.next_created,
            });
            model.next_created += 1;
        }
        55..=74 if !model.items.is_empty() => {
            let gone = model.items.swap_remove(random.below(model.items.len()));
            renderer.destroy_item(gone.item)?;
        }
        75..=99 if !model.items.is_empty() => {
            let index = random.below(model.items.len());
            let target = &mut model.items[index];
            target.z = z;
            match target.kind {
                Kind::Sprite => renderer.update_sprite(target.item, SpriteMutation::new().z(z))?,
                Kind::Mesh => renderer.update_mesh(target.item, MeshMutation::new().z(z))?,
                Kind::Text => renderer.update_text(target.item, TextMutation::new().z(z))?,
            }
        }
        _ => {}
    }
    Ok(())
}

#[test]
fn random_changes_keep_the_model_order_and_stamps_hosts_can_trust() -> Result<()> {
    for seed in 1..=40_u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut renderer = test_renderer(RendererConfig::default())?;
        let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
        let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
        let mut model = Model::default();
        // What each run held the last time, as a host's cache would remember it.
        let mut cached: HashMap<RunKey, (RunStamp, Vec<ItemId>)> = HashMap::new();
        for frame in 0..200 {
            // Mostly small changes, sometimes many in one frame.
            let changes = if frame % 17 == 0 { 40 } else { random.below(4) };
            for _ in 0..changes {
                random_change(&mut random, &mut renderer, &mut model, image, font)?;
            }

            let runs = stamps(&mut renderer);
            let held = renderer.runs_for_tests();
            assert_eq!(runs.len(), held.len());
            let drawn: Vec<ItemId> = held.iter().flat_map(|(_, items)| items.clone()).collect();
            assert_eq!(drawn, model.order(), "seed {seed} frame {frame}");

            let mut next = HashMap::new();
            for (index, (run, (layer, items))) in runs.iter().zip(&held).enumerate() {
                assert!(!items.is_empty(), "seed {seed} frame {frame}: empty run");
                if index > 0 {
                    assert_ne!(
                        held[index - 1].0,
                        *layer,
                        "seed {seed} frame {frame}: a run was split for no reason"
                    );
                }
                // The promise hosts rely on to reuse geometry.
                if let Some((stamp, was)) = cached.get(&run.key) {
                    if *stamp == run.stamp {
                        assert_eq!(items, was, "seed {seed} frame {frame}: a stale reuse");
                    }
                }
                next.insert(run.key, (run.stamp, items.clone()));
            }
            cached = next;

            // A layer's runs are extracted together, which extraction relies on
            // to reset what the layer reports.
            let mut by_layer: HashMap<LayerId, RunStamp> = HashMap::new();
            for (run, (layer, _)) in runs.iter().zip(&held) {
                let first = *by_layer.entry(*layer).or_insert(run.stamp);
                assert_eq!(first, run.stamp, "seed {seed} frame {frame}");
            }
        }
    }
    Ok(())
}
