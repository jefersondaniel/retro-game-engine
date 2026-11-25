# 0096. An indexed image takes its palette where it is drawn

- Status: Accepted
- Date: 2026-11-25
- Amends: [0030](0030-gpu-palettes-atlases-and-large-images.md) (the lookup is where the image is drawn, which may be the CPU; the rest stands)

## Context

[ADR 0030](0030-gpu-palettes-atlases-and-large-images.md) stopped hosts
from converting every palette variant of an indexed image to RGBA: on low-end
devices that cost 100 MiB a palette and seconds of conversion. Its rule, and
the principle taken from it, say the lookup happens "on the GPU", because a
GPU was then the only thing that drew. With
[ADR 0095](0095-the-cpu-renderer-draws-desktop-and-libretro-games.md) two
of the five hosts can draw on the CPU, as the stick host
([ADR 0092](0092-a-cpu-renderer-and-a-host-for-gpu-less-sticks.md)) always
does. That renderer never converts a stored
image either: it reads an index and the palette's row for each pixel as it
draws it. It keeps what 0030 was for and breaks its wording.

## Decision

The rule is about when, not where: **an indexed image is stored as indices
and given its colours as it is drawn, from 8-bit indices and renderer-owned
palette rows; no host keeps an RGBA copy of an indexed image.** The GL
renderer does the lookup in a shader, the CPU renderer in its pixel loops.
`spec/principles.md` says so.

What a renderer may make is a palette in another form, since that is the
size of a palette and not of an image: the CPU renderer takes a palette's
256 colours through a draw's colour stage once a frame, where every pixel
would otherwise go through it.

## Consequences

Swapping or animating a palette leaves every indexed image's bytes as they
are stored, on either renderer; at most a palette row is written. What a
changed palette costs a frame differs. On the CPU the bands that show it are
drawn again, and a palette taken through a colour stage is made in each
frame it is used, which some runs of draws can share (`draw.rs`,
`Palettes`). A future renderer is held to the same rule. The principle no longer names a processor, so a reader must
not take "the GPU" for granted when a rule is about memory or load time.
