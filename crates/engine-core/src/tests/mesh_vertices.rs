//! `Renderer::update_mesh_vertices`: in-place vertex edits.
//!
//! Edits keep the triangles, are checked like new geometry, leave the mesh
//! unchanged when invalid, and allocate nothing once warm, also while a host
//! still holds the geometry it extracted last.

use super::*;
use crate::allocation_counter::count_allocations;
use crate::host::{extract_render_primitives_into, RenderPrimitiveScratch, RendererOutputContext};

fn output_context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

fn mesh_on_white_image(renderer: &mut Renderer) -> Result<ItemId> {
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))
}

fn extracted_geometry(renderer: &mut Renderer) -> MeshGeometry {
    let primitives = renderer.render_primitives();
    let [RenderPrimitive::Mesh(mesh)] = &primitives[..] else {
        panic!("expected one mesh, got {primitives:?}");
    };
    mesh.geometry.clone()
}

fn shift_uvs(vertices: &mut [MeshVertex], by: f32) {
    for vertex in vertices {
        vertex.uv.x += by;
    }
}

#[test]
fn edits_change_the_drawn_vertices_and_keep_the_triangles() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let mesh = mesh_on_white_image(&mut renderer)?;
    renderer.update_mesh_vertices(mesh, |vertices| {
        vertices[3].position = vec2(4.0, 2.0);
        vertices[0].color = Color::BLACK;
    })?;
    let geometry = extracted_geometry(&mut renderer);
    assert_eq!(geometry.vertices()[3].position, vec2(4.0, 2.0));
    assert_eq!(geometry.vertices()[0].color, Color::BLACK);
    assert_eq!(geometry.vertices()[1], unit_quad_geometry()?.vertices()[1]);
    assert_eq!(geometry.indices(), [0, 1, 2, 2, 1, 3]);

    // Edits build on the previous edit, not on the created geometry.
    renderer.update_mesh_vertices(mesh, |vertices| vertices[3].position.x += 1.0)?;
    assert_eq!(
        extracted_geometry(&mut renderer).vertices()[3].position,
        vec2(5.0, 2.0)
    );
    Ok(())
}

#[test]
fn invalid_edits_leave_the_mesh_unchanged() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let mesh = mesh_on_white_image(&mut renderer)?;
    let before = extracted_geometry(&mut renderer);
    let error = renderer
        .update_mesh_vertices(mesh, |vertices| vertices[1].position.x = f32::NAN)
        .expect_err("a NaN position is rejected");
    assert!(error.to_string().contains("finite"));
    assert_eq!(extracted_geometry(&mut renderer), before);

    // A sprite region's mesh must keep its UVs inside the region.
    let image = renderer.create_image(ImageData::rgba8(8, 8, vec![255; 8 * 8 * 4])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 4, 4)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let framed = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::SpriteRegion(region),
        unit_quad_geometry()?,
    ))?;
    let error = renderer
        .update_mesh_vertices(framed, |vertices| shift_uvs(vertices, 0.5))
        .expect_err("UVs past the region are rejected");
    assert!(error.to_string().contains("0.0..=1.0"));
    renderer.update_mesh_vertices(framed, |vertices| vertices[0].uv.x = 0.25)?;
    Ok(())
}

#[test]
fn steady_edits_allocate_nothing_even_while_last_frame_is_held() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let mesh = mesh_on_white_image(&mut renderer)?;
    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    // Warm up: the first edit makes the second vertex buffer.
    for step in 0..2 {
        renderer.update_mesh_vertices(mesh, |vertices| shift_uvs(vertices, step as f32))?;
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
        scratch.clear();
    }

    let allocations = count_allocations(|| {
        for step in 0..8 {
            renderer
                .update_mesh_vertices(mesh, |vertices| shift_uvs(vertices, step as f32 * 0.1))
                .unwrap();
            // The host keeps this frame's geometry while the game edits the
            // next one, then clears its scratch.
            extract_render_primitives_into(&mut renderer, context, &mut scratch);
            renderer
                .update_mesh_vertices(mesh, |vertices| shift_uvs(vertices, 0.05))
                .unwrap();
            scratch.clear();
        }
    });
    assert_eq!(allocations, 0);
    Ok(())
}

#[test]
fn a_geometry_the_game_still_holds_is_copied_not_changed() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let kept = unit_quad_geometry()?;
    let mesh =
        renderer.create_mesh(MeshInit::new(layer, MeshSource::Image(image), kept.clone()))?;
    for step in 1..=3 {
        renderer.update_mesh_vertices(mesh, |vertices| vertices[0].position.x = step as f32)?;
        assert_eq!(
            extracted_geometry(&mut renderer).vertices()[0].position.x,
            step as f32
        );
    }
    assert_eq!(kept, unit_quad_geometry()?, "the game's copy is untouched");
    Ok(())
}

#[test]
fn new_geometry_with_another_vertex_count_can_be_edited_too() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let mesh = mesh_on_white_image(&mut renderer)?;
    renderer.update_mesh_vertices(mesh, |vertices| shift_uvs(vertices, 0.5))?;
    let triangle = MeshGeometry::indexed_triangles(
        unit_quad_geometry()?.vertices()[..3].to_vec(),
        vec![0, 1, 2],
    )?;
    renderer.update_mesh(mesh, MeshMutation::new().geometry(triangle))?;
    renderer.update_mesh_vertices(mesh, |vertices| {
        assert_eq!(vertices.len(), 3);
        vertices[2].position.y = 7.0;
    })?;
    let geometry = extracted_geometry(&mut renderer);
    assert_eq!(geometry.vertices()[2].position.y, 7.0);
    assert_eq!(geometry.indices(), [0, 1, 2]);
    Ok(())
}

#[test]
fn edits_that_change_nothing_keep_the_layer_cached_and_stale_items_fail() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let mesh = mesh_on_white_image(&mut renderer)?;
    let context = output_context(&renderer);
    let mut runs = crate::host::RunList::new();
    crate::host::begin_render_frame(&mut renderer, context, &mut runs);
    let before = runs.runs()[0].stamp;
    renderer.update_mesh_vertices(mesh, |_| {})?;
    crate::host::begin_render_frame(&mut renderer, context, &mut runs);
    assert_eq!(runs.runs()[0].stamp, before);

    renderer.destroy_item(mesh)?;
    let mut called = false;
    assert!(renderer
        .update_mesh_vertices(mesh, |_| called = true)
        .is_err());
    assert!(!called);
    Ok(())
}

/// A host that keeps something made from a mesh tells one frame's geometry
/// from the next's by its revision, without reading the vertices.
#[test]
fn a_geometrys_revision_changes_when_its_vertices_do() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let mesh = mesh_on_white_image(&mut renderer)?;
    let created = extracted_geometry(&mut renderer);
    assert_eq!(
        extracted_geometry(&mut renderer).revision(),
        created.revision()
    );
    assert_eq!(created.clone().revision(), created.revision());

    // An edit that changes nothing, and one that is refused, leave it.
    renderer.update_mesh_vertices(mesh, |_| {})?;
    assert!(renderer
        .update_mesh_vertices(mesh, |vertices| vertices[0].w = 0.0)
        .is_err());
    assert_eq!(
        extracted_geometry(&mut renderer).revision(),
        created.revision()
    );

    renderer.update_mesh_vertices(mesh, |vertices| shift_uvs(vertices, 0.25))?;
    let edited = extracted_geometry(&mut renderer);
    assert_ne!(edited.revision(), created.revision());
    // Back to the first vertices, in the buffer they were first in: the
    // contents are the same and the revision is still a new one.
    renderer.update_mesh_vertices(mesh, |vertices| shift_uvs(vertices, -0.25))?;
    let restored = extracted_geometry(&mut renderer);
    assert_eq!(restored, created);
    assert!(![created.revision(), edited.revision()].contains(&restored.revision()));

    // Two geometries made alike are equal, and are not the same one.
    let (one, other) = (unit_quad_geometry()?, unit_quad_geometry()?);
    assert_eq!(one, other);
    assert_ne!(one.revision(), other.revision());
    Ok(())
}
