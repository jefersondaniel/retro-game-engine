+++
title = "Custom Asset Pipelines"
+++

Custom loaders parse bytes into pure Rust data. They can request dependent loads
through `LoadDeps`, but they cannot touch `Renderer`, `Audio`, host filesystems,
or backend-native handles.

The common pattern is a composite asset plus helper-owned resource construction:
load metadata or archive data through `Assets`, wait for that pure data to be
ready on the game thread, copy out the data you need, then create renderer or
audio resources once.

`custom-loader-atlas` parses TextureAtlas XML and stores an image handle. After
the XML is ready, game code creates atlas regions that can tolerate the image
still being pending. `bitmap-font-mugen` parses FNT/PCX data and builds generic
bitmap font data before creating a framework `Font`.
