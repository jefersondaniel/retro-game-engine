# 0058. A mesh vertex carries a homogeneous weight for perspective

- Status: Accepted
- Date: 2026-11-07

## Context

A game needs to draw a sprite turned in depth, about its horizontal or
vertical axis, and seen in perspective: a card flipping, a banner swinging
towards the camera. Its corners can already be placed as a mesh (ADR 0009's
retained meshes, `MeshVertex { position, uv, color }`), but each triangle maps
its texture linearly in screen space. A quad whose near edge is larger than its
far one shows the texture bent along the diagonal its two triangles share,
which no choice of 2D positions and UVs can avoid.

GPUs already interpolate everything a vertex hands the fragment stage weighted
by `1 / w`, the clip-space w: GLSL ES 1.00 §4.3.5 requires perspective-correct
interpolation, and the OpenGL ES 2.0 spec (§3.5.1, eq. 3.5) defines it with
the clip w. The engine's vertex shader always outputs w = 1, so that work is
done and thrown away.

Precedent:
- **LÖVE** (def24510) declares `VertexPosition` as a `vec4`, and its default
  `position()` multiplies it by an orthographic matrix that keeps w
  (`Shader.cpp:239`, `Matrix.cpp:444`). A mesh whose vertices carry
  `(x·w, y·w, 0, w)` is drawn in perspective with the default shader.
- **Godot 4** (c51ff06e) has `vec2` canvas vertices and writes w = 1
  (`canvas.glsl:280`); users write a canvas shader that divides a projective
  coordinate in the fragment stage.
- **Bevy** (3cc7161f) has 3D positions in 2D meshes, but its 2D camera is
  orthographic and the shader extends them with w = 1 (`mesh2d.wgsl:45`).
- **macroquad** (8d602d3f) has `Vec3` positions and gets perspective only from
  a `Camera3D`.

None has a separate projective texture coordinate (q). A divide in the
fragment shader would add a second program, a dependent texture read, and a
`mediump` divide of large UVs on the low-end GPUs this engine targets.

## Decision

- `MeshVertex` gains `pub w: f32`, the vertex's homogeneous weight, with
  `MeshVertex::new(position, uv, color)` (w = 1) and the builder `.w(w)`.
  `position` stays the projected 2D position: `w` changes how a triangle is
  filled, never where it is drawn.
- `MeshGeometry::indexed_triangles` and vertex edits reject a `w` that isn't
  finite and greater than 0, as the GPU may clip away anything with w ≤ 0.
- `RenderVertex` carries `w`. The OpenGL-family vertex stream's `a_position`
  becomes `vec3` (x, y, w), so a vertex is 17 floats (68 bytes) instead of 16.
  Quads and flat meshes send 1.
- The vertex shader outputs `gl_Position = vec4(clip * w, 0.0, w)`: the
  position after the GPU's divide is unchanged, and texture coordinates and
  colors are interpolated perspective-correct.

## Consequences

- A game draws a surface in perspective by projecting its corners itself and
  giving each a `w` for its depth (the guide's §3.9 shows the formula). The
  engine has no camera or 3D transform, and this doesn't add one.
- Every vertex is 4 bytes larger, about 6% more vertex data uploaded, for
  quads too. Per pixel nothing changes: the GPU divides by w whether it is 1
  or not.
- Existing struct literals of `MeshVertex` stop compiling; callers use
  `MeshVertex::new`, which the examples, docs and tests now do.
- Hosts need no change: they bind attributes from `STANDARD_VERTEX_LAYOUT`.
