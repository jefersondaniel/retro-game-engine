# Known pad layouts for the web host

The web host reads a browser pad that has no standard mapping with its
layout from these tables, when its vendor and product are in the table of
the browser's desktop system
([ADR 0078](../../../../../spec/adr/0078-web-host-known-pad-layouts.md),
`../known_layouts.rs`, `../known_gamepad.rs`). All four files are compiled
in.

| File | Holds |
|---|---|
| `layouts.rs` | The layouts, shared by the three tables |
| `linux.rs` | Pads on Linux and ChromeOS |
| `macos.rs` | Pads on macOS |
| `windows.rs` | Pads on Windows |

## Sources

The same pinned sources as the desktop host's tables
([`crates/engine-native/controller-mappings/`](../../../../engine-native/controller-mappings/README.md)):

| Source | Commit | Licence |
|---|---|---|
| [SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB), `gamecontrollerdb.txt` | `c0f11d40b91f57853ce9714c703e119d8243f91c` | zlib, [`LICENSE-SDL_GameControllerDB.txt`](LICENSE-SDL_GameControllerDB.txt) |
| [SDL](https://github.com/libsdl-org/SDL), `src/joystick/SDL_gamepad_db.h` | `224951bff060f5d0fb163169d1445877fc272b36` | zlib, [`LICENSE-SDL.txt`](LICENSE-SDL.txt) |

The tables are altered versions of those sources, not the upstream files.
They keep each platform's entries whose GUID holds a vendor and product,
one per vendor and product, rewritten as Rust constants with only the
bindings the engine has elements for. Unlike the desktop tables, neither
source takes precedence: when any two entries of either source for a vendor
and product disagree, it is left out, and the pad keeps the generic layout.
The rules are in the docstring of `scripts/update_controller_mappings.py`.

## Updating

Don't edit the tables by hand. The same command that updates the desktop
tables rewrites these:

```sh
python3 -I scripts/update_controller_mappings.py --community <sha> --sdl <sha>
```

Run it from the repository root, check the diff, and update the commits in
the script and in both READMEs. Without arguments it refetches the pinned
commits and must leave every table unchanged.
