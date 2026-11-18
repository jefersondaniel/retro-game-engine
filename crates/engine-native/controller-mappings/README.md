# Controller mappings

The native desktop host reads pads through gilrs and gives it these tables
instead of gilrs's own bundled database
([ADR 0077](../../../spec/adr/0077-desktop-controller-mapping-tables.md),
`src/app/input/gilrs_mappings.rs`). Each table holds SDL-format mappings for
one desktop platform. Only the target's table is compiled in.

| File | Platform |
|---|---|
| `linux.txt` | Linux and the BSDs gilrs treats as Linux |
| `macos.txt` | macOS |
| `windows.txt` | Windows |

## Sources

| Source | Commit | Licence |
|---|---|---|
| [SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB), `gamecontrollerdb.txt` | `c0f11d40b91f57853ce9714c703e119d8243f91c` | zlib, [`LICENSE-SDL_GameControllerDB.txt`](LICENSE-SDL_GameControllerDB.txt) |
| [SDL](https://github.com/libsdl-org/SDL), `src/joystick/SDL_gamepad_db.h` | `224951bff060f5d0fb163169d1445877fc272b36` | zlib, [`LICENSE-SDL.txt`](LICENSE-SDL.txt) |

The tables are altered copies, not the upstream files. They keep only this
platform's entries that gilrs 0.11 can parse, and give SDL's built-in entries
the `platform:` field of their section. When both sources map a GUID, the
SDL_GameControllerDB entry is kept.

Entries are also fitted to what gilrs applies. gilrs gives each of a pad's
axes and buttons one target and drops axis ranges, so a D-pad that a pad
reports on two axes is written as the left stick (`leftx`, `lefty`), and a
binding gilrs would apply with another meaning is left out: a button on a
negative half axis, an inverted axis, or half of an axis target. The script's
docstring has the details.

## Updating

Don't edit the tables by hand. A pad that is missing or mapped wrong should
be fixed upstream, then picked up here:

```sh
python3 -I scripts/update_controller_mappings.py --community <sha> --sdl <sha>
```

Run it from the repository root. It also rewrites the web host's tables of
known pads, built from the same sources
([`crates/engine-wasm/src/input/known_layouts/`](../../engine-wasm/src/input/known_layouts/README.md),
ADR 0078). Then check the diff, and update the commits in the script, in this
README and the web tables' README, and the licence files in both places if
they changed. Without arguments, the script refetches the pinned commits and
must leave every table unchanged.

Players can override any entry without a new build with the
`SDL_GAMECONTROLLERCONFIG` environment variable: gilrs loads it last, and it
replaces the table's entry for the same GUID.
