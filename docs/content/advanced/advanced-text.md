+++
title = "Advanced Text"
+++

Current TTF text is intentionally simple and fast enough for HUD/example use.
Bitmap fonts enter through generic `BitmapFontData`, which lets helper-owned
formats such as M.U.G.E.N FNT v1 share the retained text path.

Advanced typography is future work: shaping, fallback fonts, locale-aware
wrapping, rich text, LCD/subpixel policies, MSDF text, and broad bitmap format
coverage should be planned as helper/framework slices with explicit examples.

Until then, keep examples honest: use TTF for ordinary HUD text, bitmap font
helpers for legacy pixel assets, and do not claim complex text layout support.
