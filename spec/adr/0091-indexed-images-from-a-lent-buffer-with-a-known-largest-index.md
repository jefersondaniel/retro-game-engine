# 0091. Indexed images from a lent buffer, with a largest index the caller knows

- Status: Accepted
- Date: 2026-11-24
- Amends: [0030](0030-gpu-palettes-atlases-and-large-images.md) (where the largest index palettes are checked against comes from)

## Context

A game that decodes its own indexed format makes thousands of images while it
loads. Measured with such a decoder on ARMv7 phones and in a low-end browser,
creating the engine image cost two to four times the decoding, and two parts
of that repeat what the caller already has:

- **The largest-index scan.** `create_indexed_image` and
  `create_indexed_image_in` read every pixel for the largest index, which
  `palette_variant` and `update_palette_variant` check palettes against (ADR
  0030). Per pixel: 5 ns on a Cortex-A7 without NEON and under 1 ns with it,
  8 to 16 ns in WebAssembly without SIMD and 1.2 to 5.5 ns with it. A decoder
  knows every index it writes.
- **A buffer per image.** `IndexedImageData` owns a `Vec<u8>`, which the
  renderer copies (into an atlas page, or into the image's own `Arc<[u8]>`,
  which keeps its counts before its bytes) and drops. On those devices the
  first write to memory the allocator just took from the system cost three
  times a write to memory in use (2.35 against 0.74 ns a byte on the A7), and
  their allocators give freed buffers of 64 KiB, or 4 KiB, back to it.

Precedent: miniquad (39c928f) creates a texture from borrowed bytes
(`new_texture_from_rgba8(width, height, bytes: &[u8])`, `src/graphics.rs`).
Bevy (ae61521) packs a borrowed image into a page
(`DynamicTextureAtlasBuilder::add_texture(.., texture: &Image, atlas_texture: &mut Image)`).
LÖVE (ef388d4) copies the caller's bytes into an `ImageData` unless told to
take them (`ImageData(width, height, format, data, own)`). None of them checks
palette indices, so none has a bound to be given.

## Decision

- `IndexedImageView<'a>` is an indexed image's size and indices in a buffer the
  caller keeps, checked as `IndexedImageData::new` checks its own.
  `Renderer::create_indexed_image_from_view`,
  `create_indexed_image_in_from_view` and
  `try_create_indexed_image_in_from_view` take one and copy the indices before
  they return; the image is the one the `IndexedImageData` forms make. When the
  atlas would go over its limit the view comes back in
  `AtlasAdmission::Full`, with nothing copied. The `IndexedImageData` forms
  now go through these, and behave as before.
- `IndexedImageView::with_largest_index(u8)` and
  `IndexedImageData::with_largest_index(u8)` give the largest index, which is
  then trusted and not found by a scan. It is what palettes are checked
  against, and nothing else reads it. Too high, a palette with a color for
  every index may be refused. Too low, a palette too short for some pixels may
  be accepted, and those pixels draw as transparent black: palette rows are
  256 entries, written whole, with transparent black past the palette, and
  the shader can only index within a row. The value is trusted in every
  build: no build scans or panics, so debug and release builds draw alike.
  This follows ADR 0004 (library code does not panic on data that comes from
  games or assets, and a largest index read from a corrupt asset is such
  data) and the precedent of `ImageData::premultiplied_rgba8` (ADR 0062),
  whose texels are trusted in every build with the shader keeping them safe.

## Consequences

- A loader decodes every image into one buffer it keeps, and gives the
  largest index it saw, so creation is the copy into the image's storage.
  The borrow ends with the call; only an `AtlasAdmission::Full`, which hands
  the view back, holds it longer.
- Too low a largest index costs a wrong color, never a read past a palette
  row, in every build; too high costs only palettes refused. A caller that
  wants its values checked compares them with the pixels in its own tests.
- A refused admission (`AtlasAdmission::Full`) finds no largest index: the
  renderer looks for it only once the atlas has taken the image.
- Left for later, and found by the same measurement: writing a page cell
  makes two one-texel gutter copies per row (6 to 18% of the write, 69% for
  images with short rows); pages are zero-filled and then copied by
  `Arc::from` when made or grown (2.5 to 10 ns a pixel); and a page a host
  still holds is copied on write. All three are inside `atlas_pages.rs` and
  read the indices from a slice, so lending them does not stand in their
  way, nor in the way of a later call that lets a decoder write into its cell.
