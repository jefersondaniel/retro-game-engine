# 0078. The web host reads pads SDL knows with their SDL layout

- Status: Accepted
- Date: 2026-11-18
- Amends: [0065](0065-ios-controllers-and-generic-browser-pads.md) (browser pads without the standard mapping are no longer all read with the generic layout)

## Context

A browser reads a pad it has no standard mapping for in the device's own
element order, and the web host read every such pad with one generic guess
(ADR 0065). A Sega 6-button USB pad (`0ca3:0024`; Chromium on Linux names it
`6B controller (Vendor: 0ca3 Product: 0024)`) read its A as East and its B
as South. The desktop host already maps it, from tables generated out of SDL
and SDL_GameControllerDB ([ADR 0077](0077-desktop-controller-mapping-tables.md)).
Those describe the same element orders a browser hands over, keyed by a GUID
of bus, vendor, product and version; a browser's `Gamepad.id` gives only the
vendor and product. Godot ships 25 `platform:Web` lines, all but its
standard one keyed by system, vendor and product, such as `Linux045e028e`
for the Xbox 360 pad, whose hat it reads as axes 6 and 7, right after the
six stick and trigger axes (`core/input/godotcontrollerdb.txt` at
`b070e63`). gilrs's wasm backend applies no mapping. A pad that reads
correctly today must not read worse, so wherever the tables can't be sure,
the generic layout stays the answer.

## Decision

- `scripts/update_controller_mappings.py` also writes the web host's tables,
  from the same pinned sources, as Rust constants under
  `crates/engine-wasm/src/input/known_layouts/`: one table per desktop
  system (Linux, Windows, macOS), all compiled in, sorted by vendor then
  product for a binary search, naming layouts in a shared pool. They are
  built from the upstream entries, not from the gilrs-fitted desktop tables,
  and regenerating them from the pins leaves them unchanged.
- The key is vendor and product. Every entry of both sources for it on one
  system is compared, with no precedence between them (unlike the desktop
  tables), even entries for the same GUID: Windows GUIDs carry no version,
  so one GUID can stand for different devices. When they don't all give the
  same layout, the pair is left out of that system's table, and the pad
  keeps the generic layout: a browser can't tell which of those devices it
  has. Entries with `crc:`, `hint:` or `sdk` conditions are left out, as on
  desktop.
- The system comes from `navigator.userAgent` (Android and iOS first, then
  Windows, Macintosh, Linux or CrOS); others have no table. The vendor and
  product come from `Gamepad.id` in Chromium's `(Vendor: xxxx Product: xxxx)`
  form or Firefox's and WebKit's `xxxx-xxxx-` prefix. Both are read once,
  when a pad connects; the slot keeps the result until the pad leaves. A
  `gamepaddisconnected` for the slot ends its connection at the next poll,
  even when the pad now there reports the same id and mapping; a lone
  `gamepadconnected` ends it only when the id or mapping differs. The host
  then hears a disconnection and a new connection, so a pad replaced
  between two polls never inherits the previous one's reading or held
  buttons.
- A pad is read with the standard mapping when the browser gives one, else
  with its table layout, else with the generic layout as before. The console
  says which, once per connected pad.
- SDL elements become browser elements by rules kept in
  `crates/engine-wasm/src/input/known_gamepad.rs`: buttons by number
  everywhere; axes by number on Linux, where joydev and SDL agree, and only
  `a0` and `a1` on Windows and macOS, where browsers index axes by HID usage
  (if that leaves no axis bound, axes 0 and 1 are the left stick, as in the
  generic layout); hat 0 as the generic layout's hat axis on Windows and
  macOS, and on Linux as the two axes after the highest bound one, only when
  the pad has exactly those two more, and only while they read -1, 0 or 1.
  Other hats and unreadable bindings read released. Each browser axis is
  read at most once a frame.

## Consequences

- The tables hold 1,586 pads (Linux 513, Windows 842, macOS 231) in 507
  distinct layouts. 114 vendor and product pairs are left out because their
  entries disagree (Linux 56, Windows 28, macOS 30). Many are pads browsers
  map to the standard layout anyway (Xbox, PlayStation, Switch Pro); others
  are adapters and clones that share ids, among them `0ca3:0024` on Windows
  and macOS, where the two sources describe different devices. It stays in
  the Linux table, which has one entry for it.
- The change adds 47,305 bytes to the `clear-color` example's wasm (release,
  after `wasm-bindgen`: 2,193,961 to 2,241,266), 19,471 bytes gzipped; the
  tables are about 33.9 KB of it.
- Not yet checked on hardware, on any system. Windows, macOS, Firefox and
  Safari follow from the browsers' sources; macOS is assumed to behave as
  Windows. On Windows and macOS, bindings on SDL axes past `a1` (right
  sticks, analog triggers) are dropped. A Linux pad with more axes than its
  layout explains, such as a second hat, reads no hat.
- A player whose pad is still read wrong has the raw slot, as before.
- Rejected: fetching a table at run time through `app://` (an asynchronous
  path and a failure mode, to save about 40 KB), and Godot's 25 web lines
  (too few pads). The tables follow upstream only when the script is rerun;
  the backlog's controller profiles item tracks it.
