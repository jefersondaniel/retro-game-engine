use super::*;

#[test]
fn standard_layout_matches_vertex_stream_contract() {
    assert_eq!(crate::STANDARD_VERTEX_LAYOUT.stride_bytes(), 17 * 4);
    let attrs = crate::STANDARD_VERTEX_LAYOUT.attributes();
    assert_eq!(attrs.len(), 6);
    assert_eq!(attrs[0].semantic, VertexSemantic::Position);
    assert_eq!(attrs[0].name, "a_position");
    assert_eq!(attrs[0].components, 3);
    assert_eq!(attrs[0].byte_offset(), 0);
    assert_eq!(attrs[1].name, "a_tex_coord");
    assert_eq!(attrs[1].byte_offset(), 12);
    assert_eq!(attrs[2].name, "a_color");
    assert_eq!(attrs[2].byte_offset(), 20);
    assert_eq!(attrs[3].name, "a_color_add");
    assert_eq!(attrs[3].byte_offset(), 36);
    assert_eq!(attrs[4].name, "a_color_fx");
    assert_eq!(attrs[4].byte_offset(), 48);
    assert_eq!(attrs[5].semantic, VertexSemantic::Palette);
    assert_eq!(attrs[5].name, "a_palette");
    assert_eq!(attrs[5].byte_offset(), 64);
    crate::STANDARD_VERTEX_LAYOUT
        .validate_standard()
        .expect("standard layout validates");
}

#[test]
fn semantic_lookup_and_base_vertex_offsets_work() {
    let attr = crate::STANDARD_VERTEX_LAYOUT
        .attribute(VertexSemantic::ColorFx)
        .expect("color fx");
    assert_eq!(
        attr.byte_offset_for_base_vertex(2, crate::STANDARD_VERTEX_LAYOUT.stride_bytes()),
        2 * 17 * 4 + 48
    );
}
