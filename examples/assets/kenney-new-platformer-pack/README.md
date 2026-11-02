# Kenney New Platformer Pack

- Source: Kenney New Platformer Pack 1.1
- URL: https://kenney.nl/assets/new-platformer-pack
- Download used: https://kenney.nl/media/pages/assets/new-platformer-pack/1896103897-1764756702/kenney_new-platformer-pack-1.1.zip
- License: Creative Commons CC0 1.0 Universal, public domain dedication
- License URL: https://creativecommons.org/publicdomain/zero/1.0/

Kenney assets are used here as shared example content for engine asset-loading, rendering, input, and future audio examples.

## Audio Fixture Notes

- `sounds/sfx_magic.ogg` is reused by `examples/platform-scene` as a tiny resident intro->loop fixture.
- Fixture budget: 0.278 seconds, 9,594 encoded bytes, 24,486 decoded i16-equivalent PCM bytes at 44.1 kHz mono.
- Headroom: below the plan `0023` demo budget of 10 seconds, 1 MiB encoded bytes, and 2 MiB decoded i16-equivalent PCM; also below the current wasm resident decoded cap.
- Provenance/license: Kenney New Platformer Pack 1.1, Creative Commons CC0 1.0 Universal.

## Layout

- `sprites/` - individual PNG sprites, with directory names normalized to lowercase from the downloaded pack.
- `spritesheets/` - PNG sprite sheets and XML atlas metadata from the downloaded pack.
- `sounds/` - OGG sound effects from the downloaded pack.
- `LICENSE.txt` - original Kenney license file.

The downloaded preview images, sample images, URL shortcuts, and vector source files are intentionally omitted because current examples consume runtime raster/audio assets directly.
