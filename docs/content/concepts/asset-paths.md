+++
title = "Find the right file"
weight = 112
+++

If a picture loads from your editor but goes missing when you launch
the game elsewhere, first find the folder the game starts looking in.
That folder is called the **root**. A path names the rest of the way
from there to the file.

## Check one picture

Use the [Quick Start](@/quick-start/_index.md) project with its asset
pack unpacked. From the folder containing `Cargo.toml`, run both commands.

```sh
cargo run --features native -- --content assets
cargo run --features native -- --content .
```

Close the game between runs. Its request is always
`assets/characters/beige_idle.png`. The first command makes the game
look under `assets/assets/`. Check the terminal for the missing picture.
The second starts one folder higher. Use that layout for the
[loading screen](@/concepts/loading-screens.md) too.

## Where Files Come From

The prefix selects a root for loads, probes and listings.
A plain path reads the content you ship. Here is where to look for
the very first `assets` in the picture path.

| Host | Root for a plain path |
| --- | --- |
| Desktop | `--content`, then `RGE_CONTENT_DIR`, then the working directory, in that order |
| Android | The APK's `assets/` directory. The example needs `assets/assets/characters/beige_idle.png` inside the package |
| iOS | The app bundle |
| Browser | The base named by `rge-asset-base`, or the site root if absent |
| Libretro | The folder holding the `.rge` marker. For a launch without content, see the [system folder layout](@/advanced/libretro.md#packaging-and-game-files) |

The page made by `cargo rge web` sets
`<meta name="rge-asset-base" content="./">`. For a page under
`play/`, look for a request under `play/assets/`. If you supply your
own page and omit the tag, the same request starts at the site root.
Check both the request address and the response body in the browser.

For files supplied by players, use [`user://`](@/concepts/assets-loading.md#where-players-put-the-files).
For a source your game has [mounted](@/concepts/assets-loading.md#your-own-archives-mounting-a-source)
as `castle`, use `castle://tiles.png`. Neither path searches the
ordinary content folder if the file is absent.

### Program files: `app://`

Use `app://fonts/ui.ttf` when the program supplies the font regardless
of which content folder the player opens. Ship the folder separately.

| Host | Root for `app://` |
| --- | --- |
| Desktop | `--app-dir`, then `RGE_APP_DIR`, then the executable's folder |
| Android | `assets/app/` in the APK |
| iOS | `app/` in the bundle |
| Browser | The exported page sets `rge-app-base` to `./app/`. Without that tag the root is the page’s folder |
| Libretro and Vita | Unavailable |

For binary and generic loads, [AssetSourceUnavailable](@/reference/asset-source-unavailable.md)
lets you distinguish a host without this source from a supported host
where you forgot to include the file. Browser listings and case-insensitive
lookups for program files use that root's own `asset-index.txt`.

## Writing Paths

Use `/` between names. Avoid absolute paths, backslashes, empty
components and web addresses. A loader asking for a dependency resolves
a plain name beside the parent file. For example, from
`user://levels/castle/level.pak`, asking for `tiles.png` finds
`user://levels/castle/tiles.png`. Asking for `../shared/sky.png` goes
up one folder to `user://levels/shared/sky.png`. Going above the root
fails. An explicit prefix starts at that source's root.

Match spelling and case exactly for portable content. If you must read
files that mix upper and lower case, set `asset_path_case` to
`AssetPathCase::Insensitive` in the `GameConfig` returned by
`Game::config`. An exact match wins during lookup. Several other
matches differing only in case are ambiguous. The cache can also
share a handle across spellings, so never rely on two names differing
only by case to select different pictures.

If an exact name works but a listing misses it, check the
[file index](@/concepts/assets-loading.md#finding-files-before-loading-them)
in the exported game. Rebuild after adding files.
