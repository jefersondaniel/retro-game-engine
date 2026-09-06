# Audio Format Fixtures

Small committed audio files used to exercise example asset loading across file formats.

## Files

- `kenney-sfx-coin.wav` - WAV conversion of `../kenney-new-platformer-pack/sounds/sfx_coin.ogg`.

## Provenance

- Source pack: Kenney New Platformer Pack 1.1
- Source URL: https://kenney.nl/assets/new-platformer-pack
- Source file: `sounds/sfx_coin.ogg`
- Conversion: `ffmpeg -i sfx_coin.ogg -ac 2 -ar 44100 kenney-sfx-coin.wav`
- License: Creative Commons CC0 1.0 Universal, public domain dedication
- License URL: https://creativecommons.org/publicdomain/zero/1.0/

The converted WAV stays separate from the original Kenney pack so examples can reference a tiny license-clear WAV fixture without implying it came directly from the downloaded archive.
