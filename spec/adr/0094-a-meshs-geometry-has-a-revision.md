# 0094. A mesh's geometry has a revision

- Status: Accepted
- Date: 2026-11-24

## Context

A host that keeps something made from a mesh from one frame to the next has
to know whether the mesh is the one it saw. The CPU renderer
([ADR 0092](0092-an-experimental-cpu-renderer-and-a-host-for-gpu-less-sticks.md))
keeps whole bands of a frame and must not redraw them for a mesh that did
not change. The extracted primitive carried the geometry, vertices and
indices, and no token of change that a host could keep apart from the
geometry itself: where the vertices are stored says nothing once the host
has let go of them, since a mesh edited in place swaps between two buffers.
A host had to keep a clone of the geometry to compare with, or read every
vertex and index, up to 16,384 vertices a mesh a frame. Textures answer the
same question with a revision
([ADR 0045](0045-region-texture-uploads.md)). Other engines mark the change
where it is made and never compare contents: LÖVE keeps the range of
modified vertex data (`Mesh::setVertexDataModified`, `Mesh.cpp`, ef388d4),
Bevy sends `AssetEvent::Modified` to its render world (`bevy_asset`
`event.rs`, ae61521), and Godot's mesh storage raises a skeleton's `version`
when it changes, which each mesh instance compares with the one it last saw
(`mesh_storage.cpp`, b251066).

## Decision

`MeshGeometry::revision() -> u64` is a number from one process-wide sequence.
A new geometry takes the next number; an edit through
`Renderer::update_mesh_vertices` that changes the vertices takes another; an edit that changes nothing, or is
refused, keeps it; a clone keeps it. Two geometries with the same revision
hold the same vertices and indices. `PartialEq` for `MeshGeometry` still
compares what is held and not the revision.

## Consequences

A host compares one number where it compared every vertex. The number says
nothing about how two geometries differ, only that they may, and two equal
geometries made apart have different revisions: a host that keys on it
redraws in that case, which is the safe side. The GL hosts do not use it
yet; the CPU renderer's per-triangle setup could be kept by it and is not
(`spec/backlog.md`, "Software Renderer Mesh Follow-ups").
