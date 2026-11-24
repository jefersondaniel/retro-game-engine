# Audio Format Fixtures

Small committed audio files used to exercise example asset loading across file formats.

## Files

- `kenney-sfx-coin.wav` - WAV conversion of `../kenney-new-platformer-pack/sounds/sfx_coin.ogg`.
- `komiku-adventure-excerpt.ogg` - a 3 s mono OGG Vorbis excerpt of `../komiku-poupi-adventures/adventure.mp3`, long enough to span many Ogg pages, so streamed-OGG loop seeks can be tested.
- `komiku-adventure-excerpt-128k.mp3` - a 0.4 s stereo excerpt of the same track, MPEG-1 Layer III at 128 kbit/s joint stereo, with an Info frame whose LAME extension gives the encoder delay and padding.
- `komiku-adventure-excerpt-22050-mono.mp3` - a 0.6 s mono excerpt at 22,050 Hz (MPEG-2 Layer III, 64 kbit/s), after an ID3v2 tag, also with an Info frame.
- `komiku-adventure-excerpt-vbr-untagged.mp3` - a 0.4 s stereo excerpt followed by 0.5 s of silence, VBR MPEG-1 Layer III with no Xing, Info or LAME header: its opening frames are larger than its average, so a length estimated from them is short.
- `komiku-adventure-31s-8000-mono.ogg` - 31 s of the track, mono at 8 kHz and the lowest Vorbis quality: one link just over the 30 s resident budget, small enough to commit.
- `two-channel-tones-48000.ogg` - 1 s of a 100 Hz tone on the left and 200 Hz on the right at 48 kHz: a short stereo OGG.
- `six-channel-tones-48000.ogg` - 1 s of six sine tones at 48 kHz, one per channel (100 to 600 Hz in FFmpeg's 5.1 order, which its Vorbis encoder writes in Vorbis order), so a decode's channel order can be read from its output.
- `komiku-adventure-two-streams.ogg` - two 0.3 s mono Vorbis streams of the same track multiplexed in one Ogg file, which the engine refuses.
- `*.ffmpeg.wav` - FFmpeg's decode of each MP3 excerpt, the reference the engine's MP3 decoding is compared with.

## Provenance

- Source pack: Kenney New Platformer Pack 1.1
- Source URL: https://kenney.nl/assets/new-platformer-pack
- Source file: `sounds/sfx_coin.ogg`
- Conversion: `ffmpeg -i sfx_coin.ogg -ac 2 -ar 44100 kenney-sfx-coin.wav`
- License: Creative Commons CC0 1.0 Universal, public domain dedication
- License URL: https://creativecommons.org/publicdomain/zero/1.0/

The MP3 excerpts come from the same CC0 track, made with FFmpeg 7.1 and LAME 3.100:

- `ffmpeg -ss 30 -t 0.4 -i adventure.mp3 -vn -ac 2 -ar 44100 -c:a libmp3lame -b:a 128k -joint_stereo 1 -map_metadata -1 -id3v2_version 0 komiku-adventure-excerpt-128k.mp3`
- `ffmpeg -ss 30 -t 0.6 -i adventure.mp3 -vn -ac 1 -ar 22050 -c:a libmp3lame -b:a 64k -map_metadata -1 komiku-adventure-excerpt-22050-mono.mp3`
- `ffmpeg -ss 10 -t 0.4 -i adventure.mp3 -map 0:a -af apad=pad_dur=0.5 -ac 2 -ar 44100 -c:a libmp3lame -q:a 2 -map_metadata -1 -id3v2_version 0 -write_xing 0 komiku-adventure-excerpt-vbr-untagged.mp3`
- `ffmpeg -ss 5 -t 31 -i adventure.mp3 -map 0:a -ac 1 -ar 8000 -c:a libvorbis -q:a -1 -map_metadata -1 komiku-adventure-31s-8000-mono.ogg`
- `ffmpeg -ss 30 -t 0.3 -i adventure.mp3 -ss 40 -t 0.3 -i adventure.mp3 -map 0:a -map 1:a -ac 1 -ar 22050 -c:a libvorbis -q:a 0 -map_metadata -1 komiku-adventure-two-streams.ogg`
- `ffmpeg -f lavfi -i sine=f=100:d=1:sample_rate=48000 … -f lavfi -i sine=f=600:d=1:sample_rate=48000 -filter_complex "[0:a][1:a][2:a][3:a][4:a][5:a]amerge=inputs=6" -c:a libvorbis -q:a 0 -map_metadata -1 six-channel-tones-48000.ogg` (generated, no source track)
- `ffmpeg -f lavfi -i sine=f=100:d=1:sample_rate=48000 -f lavfi -i sine=f=200:d=1:sample_rate=48000 -filter_complex "[0:a][1:a]amerge=inputs=2" -c:a libvorbis -q:a 0 -map_metadata -1 two-channel-tones-48000.ogg` (generated, no source track)
- references: `ffmpeg -i <excerpt>.mp3 -map_metadata -1 -bitexact -acodec pcm_s16le <excerpt>.ffmpeg.wav`

`komiku-adventure-excerpt.ogg` comes from Komiku, "Poupi's Incredible Adventures" (CC0, see `../komiku-poupi-adventures/`), converted with `ffmpeg -ss 30 -t 3 -i adventure.mp3 -vn -ac 1 -ar 22050 -c:a libvorbis -q:a 0 -map_metadata -1 komiku-adventure-excerpt.ogg`.

The converted WAV stays separate from the original Kenney pack so examples can reference a tiny license-clear WAV fixture without implying it came directly from the downloaded archive.
