+++
title = "Assets And Loading"
+++

`Assets` owns file loading and loader dispatch. Calls such as
`ctx.assets.load_image(path)`, `load_audio(path)`, `load_ttf(path)`,
`load_binary(path)`, and `load::<T>(path)` return typed handles immediately.
The host runner fetches bytes and runs loaders through its load pump; handles
become ready later without blocking the game thread.

Loads are deduplicated by path and asset type. Repeating the same load call
returns another handle to the same store entry rather than decoding twice.

Custom loaders are pure parsers. A `Loader` receives a seekable stream and
`LoadDeps`; it returns pure Rust data and never receives `Renderer` or `Audio`.
If parsed data needs renderer or audio resources, build those resources later on
the game thread after the custom asset is ready.

`custom-loader-atlas` demonstrates a metadata loader that parses Kenney atlas XML
and stores dependent image handles without waiting for the image to finish.
