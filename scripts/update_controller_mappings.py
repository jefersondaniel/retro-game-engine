#!/usr/bin/env python3
"""Regenerate the controller mapping tables of the desktop and web hosts.

The native desktop host reads pads through gilrs, which takes SDL-format
mappings keyed by a pad's GUID. This script builds the tables it ships, one
per desktop platform, under crates/engine-native/controller-mappings/, and
the web host's tables of known pads (see "Web tables" below), from two
upstream sources pinned to a commit:

- SDL_GameControllerDB (the community database most engines bundle);
- SDL's own built-in list (src/joystick/SDL_gamepad_db.h), which has pads
  the community database lacks.

Merge rule: an entry from the community database wins over a built-in one for
the same GUID, and within one source the last entry wins, as when the lines
are loaded in order.

gilrs 0.11 reads only part of the SDL format, so each entry is fitted to it:

- Entries gilrs can't parse are left out, so a parseable entry from the other
  source can stand in. SDL-only fields such as `crc:` and `hint:` fail its
  parser, as do hat directions other than 0, 1, 2, 4 and 8 and indices past
  a u16. GUIDs that aren't 32 hex digits (SDL's `xinput` placeholder) never
  match a pad.
- gilrs gives each of a pad's axes and buttons one target and keeps no axis
  ranges: it drops `+`/`-` halves and the `~` inversion, and presses a button
  bound to an axis at the axis's positive end. So a D-pad that a pad reports
  on two axes (`dpleft:-a0,dpright:+a0,dpup:-a1,dpdown:+a1`) would keep two
  directions, one of them pressed by the opposite one. Such a pair is written
  as the stick axis with the same sign convention (`leftx:a0`, `lefty:a1`),
  as older SDL_GameControllerDB entries for these pads do, when the entry
  gives that stick nothing else and the axis to nothing else.
- Bindings gilrs would still apply with another meaning are left out of the
  entry, which keeps the rest of it: a button on a negative half axis, an
  inverted axis, and a half of an axis target (`+lefty:+a2`). A binding that
  is missing does nothing; one applied wrong presses something else.

Web tables: a browser reads a pad it has no standard mapping for in the
device's own element order, which is what SDL's mappings describe. The web
host keys its tables by vendor and product only, because a browser's
`Gamepad.id` gives no bus or version, and keeps one table per desktop system,
all compiled in, because which one applies is only known at run time. They
are generated Rust source under crates/engine-wasm/src/input/known_layouts/:
one pool of layouts shared by the three systems, and per system the pads,
sorted by vendor then product, each naming its layout by index. They are
built from the source entries as upstream wrote them, not from the gilrs
tables above, which fold D-pads onto the left stick for gilrs's sake.

- Entries are merged per GUID as above: the community database wins over
  SDL's list, the last entry wins within one source. Entries whose GUID holds
  no vendor and product (SDL's other GUID forms) are left out, and so are
  entries with `crc:`, `hint:` or `sdk` fields, which apply only to some pads
  with that GUID or under an SDL setting.
- Several GUIDs, differing in bus or version, can share a vendor and product.
  Their entries are compared by the layout the web host would read; when
  they disagree, USB entries (bus 0003) are preferred over the others, then
  the layout most of the remaining entries agree on, then the first entry in
  source order (the community database in file order, then SDL's list).
- A layout gives each of the engine's 16 buttons and the two halves of each
  of its four stick axes one source: a button, a full, inverted or half
  axis, or a direction of hat 0. A full stick binding (`leftx:a0`) becomes
  its two halves (`-a0` and `+a0`, swapped by `~`). Bindings the engine has
  no element for (guide, misc, paddles, touchpad), hats other than hat 0,
  and forms it cannot express (a half axis that is also inverted, a button
  or hat on a whole stick axis, a half axis on a whole stick axis) are left
  out. How a source becomes a browser element on each system is the web
  host's business (crates/engine-wasm/src/input/known_gamepad.rs).

Usage, from the repository root:

    python3 -I scripts/update_controller_mappings.py [--community SHA] [--sdl SHA]

Without arguments it refetches the pinned commits below, so running it again
must leave every table, native and web, unchanged. To update, pass the new
commits, check the diff, and update the pins here and in both tables'
READMEs.
"""

import argparse
import re
import sys
import urllib.request
from pathlib import Path

COMMUNITY_COMMIT = "c0f11d40b91f57853ce9714c703e119d8243f91c"
SDL_COMMIT = "224951bff060f5d0fb163169d1445877fc272b36"

COMMUNITY_URL = "https://raw.githubusercontent.com/mdqinc/SDL_GameControllerDB/{}/gamecontrollerdb.txt"
SDL_URL = "https://raw.githubusercontent.com/libsdl-org/SDL/{}/src/joystick/SDL_gamepad_db.h"

OUT_DIR = Path("crates/engine-native/controller-mappings")

# Output file per SDL platform name, as gilrs names the platform it runs on.
PLATFORMS = {
    "Linux": "linux.txt",
    "Mac OS X": "macos.txt",
    "Windows": "windows.txt",
}

# Which SDL platform each section of SDL_gamepad_db.h belongs to, by the
# macro its #if tests. Sections for hosts gilrs doesn't run on are skipped.
SDL_SECTION_PLATFORMS = [
    ("SDL_JOYSTICK_DINPUT", "Windows"),
    ("SDL_PLATFORM_MACOS", "Mac OS X"),
    ("SDL_JOYSTICK_LINUX", "Linux"),
]

# The element names gilrs 0.11's SDL parser knows (mapping/parser.rs), split
# by what gilrs makes of them: an axis, or a button.
GILRS_AXES = {"leftx", "lefty", "leftz", "rightx", "righty", "rightz", "z"}
GILRS_BUTTONS = {
    "a", "b", "back", "c", "dpdown", "dpleft", "dpright", "dpup", "guide",
    "leftshoulder", "leftstick", "lefttrigger",
    "misc1", "misc2", "misc3", "misc4", "misc5",
    "paddle1", "paddle2", "paddle3", "paddle4",
    "rightshoulder", "rightstick", "righttrigger", "start", "touchpad", "x", "y",
}
U16_MAX = 65535
HAT_DIRECTIONS = {"0", "1", "2", "4", "8"}
GUID = re.compile(r"[0-9a-f]{32}")
KEY = re.compile(r"([+-]?)([a-z0-9]+)")
BUTTON = re.compile(r"b(\d+)")
HAT = re.compile(r"h(\d+)\.(\d+)")
AXIS = re.compile(r"([+-]?)a(\d+)(~?)")
STRING_LITERAL = re.compile(r'"([^"]*)"')

# D-pad directions a pad may report as the two halves of one axis, and the
# stick axis with the same sign convention: negative is left or up in SDL.
DPAD_AXIS_PAIRS = [("dpleft", "dpright", "leftx"), ("dpup", "dpdown", "lefty")]

WEB_OUT_DIR = Path("crates/engine-wasm/src/input/known_layouts")
WEB_LAYOUTS_FILE = "layouts.rs"

# Output file and the system's name in comments, per SDL platform name.
WEB_TABLES = {
    "Linux": ("linux.rs", "Linux"),
    "Mac OS X": ("macos.rs", "macOS"),
    "Windows": ("windows.rs", "Windows"),
}

# SDL's names for the engine's buttons, in `ControllerButton::ALL` order, and
# for its stick axes, in `ControllerAxis::ALL` order.
WEB_BUTTONS = [
    "a", "b", "x", "y", "leftshoulder", "rightshoulder", "lefttrigger", "righttrigger",
    "back", "start", "leftstick", "rightstick", "dpup", "dpdown", "dpleft", "dpright",
]
WEB_STICK_AXES = ["leftx", "lefty", "rightx", "righty"]

# Entry fields that make an entry apply only to some pads with its GUID, or
# only under an SDL setting.
WEB_CONDITION_FIELDS = {"crc", "hint", "sdk>=", "sdk<="}

# The bus SDL writes in a GUID for USB devices.
USB_BUS = 0x0003
# SDL's GUIDs hold a vendor and product when the bus is below this or
# virtual (SDL_GetJoystickGUIDInfo).
GUID_BUS_LIMIT = 0x20
VIRTUAL_BUS = 0xFF
# The tables store element numbers in a byte (`ElementSource`).
U8_MAX = 255

# SDL's hat bits, as `HatDirections` names them.
WEB_HAT_DIRECTIONS = {"1": "HatDirections::UP", "2": "HatDirections::RIGHT",
                      "4": "HatDirections::DOWN", "8": "HatDirections::LEFT"}
WEB_INPUT = re.compile(r"([+-]?)(?:([ab])(\d+)|h(\d+)\.(\d+))(~?)")
UNBOUND = "Unbound"


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as response:
        return response.read().decode("utf-8")


def split_entry(entry):
    """GUID, name and the (key, value) bindings of an entry, or None when gilrs
    0.11 would fail to parse it."""
    fields = entry[:-1].split(",") if entry.endswith(",") else entry.split(",")
    if len(fields) < 2 or not GUID.fullmatch(fields[0]):
        return None
    bindings = []
    for field in fields[2:]:
        parts = field.split(":")
        if len(parts) != 2:
            return None
        key, value = parts
        if key == "platform" or value == "":
            bindings.append((key, value))
            continue
        key_match = KEY.fullmatch(key)
        if not key_match or key_match.group(2) not in GILRS_AXES | GILRS_BUTTONS:
            return None
        button, hat, axis = BUTTON.fullmatch(value), HAT.fullmatch(value), AXIS.fullmatch(value)
        if button:
            index = int(button.group(1))
        elif hat:
            if hat.group(2) not in HAT_DIRECTIONS:
                return None
            index = max(int(hat.group(1)), int(hat.group(2)))
        elif axis:
            index = int(axis.group(2))
        else:
            return None
        if index > U16_MAX:
            return None
        bindings.append((key, value))
    return fields[0], fields[1], bindings


def join_entry(guid, name, bindings):
    return ",".join([guid, name] + [key + ":" + value for key, value in bindings]) + ","


def axis_of(value):
    match = AXIS.fullmatch(value)
    return match and match.group(2)


def fit_to_gilrs(bindings):
    """The bindings of one entry, as gilrs 0.11 can apply them (see the module
    docstring)."""
    keys = {key for key, _ in bindings}
    axis_uses = {}
    for _, value in bindings:
        axis = axis_of(value)
        if axis is not None:
            axis_uses[axis] = axis_uses.get(axis, 0) + 1
    values = dict(bindings)
    replaced = {}
    for negative, positive, stick in DPAD_AXIS_PAIRS:
        low, high = AXIS.fullmatch(values.get(negative, "")), AXIS.fullmatch(values.get(positive, ""))
        if (
            low and high
            and (low.group(1), high.group(1)) == ("-", "+")
            and low.group(2) == high.group(2)
            and not low.group(3) and not high.group(3)
            and axis_uses[low.group(2)] == 2
            and stick not in keys
        ):
            replaced[negative] = (stick, "a" + low.group(2))
            replaced[positive] = None
    fitted = []
    for key, value in bindings:
        if key in replaced:
            if replaced[key] is not None:
                fitted.append(replaced[key])
            continue
        axis = AXIS.fullmatch(value)
        if axis and key != "platform":
            sign, _, inverted = axis.groups()
            target_sign, target = KEY.fullmatch(key).groups()
            if inverted or (target in GILRS_BUTTONS and sign == "-"):
                continue
            if target in GILRS_AXES and target_sign:
                continue
        fitted.append((key, value))
    return fitted


def platform_of(entry):
    match = re.search(r"(?:^|,)platform:([^,]*)", entry)
    return match.group(1) if match else None


def community_entries(text):
    for line in text.splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            # A few upstream lines lack the trailing comma the rest have.
            if not line.endswith(","):
                line += ","
            yield platform_of(line), line


def sdl_entries(text):
    """Entries of SDL_gamepad_db.h, with the platform of their section added."""
    platform = None
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("#if"):
            platform = next(
                (name for macro, name in SDL_SECTION_PLATFORMS if macro in stripped),
                None,
            )
        elif stripped.startswith("#endif"):
            platform = None
        elif platform and stripped.startswith('"'):
            # One string literal per line, maybe followed by a C comment.
            entry = STRING_LITERAL.match(stripped).group(1)
            if not entry.endswith(","):
                entry += ","
            yield platform, entry + "platform:" + platform + ","


def winners(entries, platform):
    """GUID -> fitted entry for one platform, the last parseable entry winning,
    and how many entries were dropped and how many changed."""
    table = {}
    dropped = changed = 0
    for entry_platform, entry in entries:
        if entry_platform != platform:
            continue
        parts = split_entry(entry)
        if parts is None:
            dropped += 1
            continue
        guid, name, bindings = parts
        fitted = fit_to_gilrs(bindings)
        changed += fitted != bindings
        table.pop(guid, None)
        table[guid] = join_entry(guid, name, fitted)
    return table, dropped, changed


def guid_ids(guid):
    """Bus, vendor and product of an SDL GUID, or None when it holds no vendor
    and product."""
    if not GUID.fullmatch(guid):
        return None
    data = bytes.fromhex(guid)
    bus = int.from_bytes(data[0:2], "little")
    if not (bus < GUID_BUS_LIMIT or bus == VIRTUAL_BUS) or data[6:8] != b"\0\0" or data[10:12] != b"\0\0":
        return None
    vendor, product = int.from_bytes(data[4:6], "little"), int.from_bytes(data[8:10], "little")
    if vendor == 0 and product == 0:
        return None
    return bus, vendor, product


def web_source(value):
    """The `ElementSource` a binding's value names, as Rust, with whether it is
    a whole axis (`aN`, `aN~`), or None when the web host can't read it."""
    match = WEB_INPUT.fullmatch(value)
    if not match:
        return None
    sign, kind, index, hat, hat_bit, inverted = match.groups()
    if kind == "b":
        return (f"Button({index})", False) if not sign and not inverted and int(index) <= U8_MAX else None
    if kind == "a":
        if int(index) > U8_MAX or (sign and inverted):
            return None
        if sign:
            return (("PositiveHalf" if sign == "+" else "NegativeHalf") + f"({index})", False)
        return (("InvertedAxis" if inverted else "Axis") + f"({index})", True)
    if sign or inverted or hat != "0" or hat_bit not in WEB_HAT_DIRECTIONS:
        return None
    return f"Hat({WEB_HAT_DIRECTIONS[hat_bit]})", False


def web_layout(fields):
    """The layout the web host reads for an entry's binding fields: sources
    for the 16 buttons, then the negative and positive half of each stick
    axis (see the module docstring)."""
    buttons = [UNBOUND] * len(WEB_BUTTONS)
    halves = [UNBOUND] * (2 * len(WEB_STICK_AXES))
    for field in fields:
        key, _, value = field.partition(":")
        key_match = KEY.fullmatch(key)
        if not key_match or not value:
            continue
        output_sign, target = key_match.groups()
        source = web_source(value)
        if source is None:
            continue
        source, whole_axis = source
        if target in WEB_BUTTONS and not output_sign:
            buttons[WEB_BUTTONS.index(target)] = source
        elif target in WEB_STICK_AXES:
            negative = 2 * WEB_STICK_AXES.index(target)
            if output_sign:
                halves[negative + (output_sign == "+")] = source
            elif whole_axis:
                index = AXIS.fullmatch(value).group(2)
                low, high = f"NegativeHalf({index})", f"PositiveHalf({index})"
                halves[negative], halves[negative + 1] = (high, low) if value.endswith("~") else (low, high)
    return tuple(buttons), tuple(halves)


def web_candidates(entries, platform):
    """GUID -> (bus, vendor, product, layout, name) for one platform, the last
    usable entry of a GUID winning."""
    table = {}
    for entry_platform, entry in entries:
        if entry_platform != platform:
            continue
        fields = entry.rstrip(",").split(",")
        ids = guid_ids(fields[0])
        if ids is None or any(field.partition(":")[0] in WEB_CONDITION_FIELDS for field in fields[2:]):
            continue
        table.pop(fields[0], None)
        table[fields[0]] = (*ids, web_layout(fields[2:]), fields[1])
    return table


def web_pads(community, sdl, platform):
    """(vendor, product) -> (layout, name) for one platform, and how many
    pairs had disagreeing entries, by the rule that settled them."""
    candidates = web_candidates(community, platform)
    for guid, candidate in web_candidates(sdl, platform).items():
        candidates.setdefault(guid, candidate)
    by_ids = {}
    for bus, vendor, product, layout, name in candidates.values():
        by_ids.setdefault((vendor, product), []).append((bus, layout, name))
    pads = {}
    decided = {"bus": 0, "majority": 0, "order": 0}
    for ids, entries in sorted(by_ids.items()):
        usb = [entry for entry in entries if entry[0] == USB_BUS] or entries
        counts = {}
        for _, layout, _ in usb:
            counts[layout] = counts.get(layout, 0) + 1
        most = max(counts.values())
        chosen = next(entry for entry in usb if counts[entry[1]] == most)
        pads[ids] = chosen[1], chosen[2]
        if len({layout for _, layout, _ in entries}) > 1:
            if len(counts) == 1:
                decided["bus"] += 1
            elif list(counts.values()).count(most) == 1:
                decided["majority"] += 1
            else:
                decided["order"] += 1
    return pads, decided


def rust_layout(layout):
    buttons, halves = layout
    return (
        "KnownLayout { buttons: [" + ", ".join(buttons) + "], "
        "stick_halves: [" + ", ".join(halves) + "] }"
    )


def web_header(lines, sources):
    return [
        *("//! " + line if line else "//!" for line in lines),
        "//!",
        "//! Generated by `scripts/update_controller_mappings.py`; do not edit by",
        "//! hand. Sources (zlib licence, see `README.md` and the LICENSE files",
        "//! beside this file):",
        *("//! - " + source for source in sources),
        "",
    ]


def write_web_tables(community, sdl, sources):
    tables = {}
    pool = {}
    for platform, (file_name, system) in WEB_TABLES.items():
        pads, decided = web_pads(community, sdl, platform)
        tables[platform] = pads
        for layout, _ in pads.values():
            pool.setdefault(layout, len(pool))
        print(
            f"web {file_name}: {len(pads)} pads, "
            f"{len({layout for layout, _ in pads.values()})} distinct layouts, "
            f"{sum(decided.values())} vendor:product pairs with disagreeing entries "
            f"(settled by bus {decided['bus']}, majority {decided['majority']}, "
            f"source order {decided['order']})"
        )
    WEB_OUT_DIR.mkdir(parents=True, exist_ok=True)
    used = sorted({
        source.split("(")[0]
        for layout in pool
        for source in layout[0] + layout[1]
    })
    lines = web_header(
        [
            "The layouts of the web host's known pads, shared by the three",
            "systems' tables, which name them by index.",
        ],
        sources,
    ) + [
        "use super::ElementSource::{" + ", ".join(used) + "};",
        "use super::KnownLayout;",
        *(["use crate::input::hat_directions::HatDirections;"] if "Hat" in used else []),
        "",
        f"pub(super) static LAYOUTS: [KnownLayout; {len(pool)}] = [",
        *(f"    /* {index} */ {rust_layout(layout)}," for layout, index in pool.items()),
        "];",
        "",
    ]
    (WEB_OUT_DIR / WEB_LAYOUTS_FILE).write_text("\n".join(lines), encoding="utf-8")
    for platform, (file_name, system) in WEB_TABLES.items():
        pads = tables[platform]
        lines = web_header(
            [
                f"The pads the web host knows on {system}, sorted by vendor then",
                "product, with the index of their layout in `layouts.rs`.",
            ],
            sources,
        ) + [
            "use super::KnownPad;",
            "",
            f"pub(super) static PADS: [KnownPad; {len(pads)}] = [",
            *(
                f"    KnownPad {{ vendor: 0x{vendor:04x}, product: 0x{product:04x}, "
                f"layout: {pool[layout]} }}, // {name}"
                for (vendor, product), (layout, name) in pads.items()
            ),
            "];",
            "",
        ]
        (WEB_OUT_DIR / file_name).write_text("\n".join(lines), encoding="utf-8")
    print(f"web {WEB_LAYOUTS_FILE}: {len(pool)} layouts")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--community", default=COMMUNITY_COMMIT)
    parser.add_argument("--sdl", default=SDL_COMMIT)
    args = parser.parse_args()

    community = list(community_entries(fetch(COMMUNITY_URL.format(args.community))))
    sdl = list(sdl_entries(fetch(SDL_URL.format(args.sdl))))

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for platform, file_name in PLATFORMS.items():
        from_community, community_dropped, community_changed = winners(community, platform)
        from_sdl, sdl_dropped, _ = winners(sdl, platform)
        added = {guid: entry for guid, entry in from_sdl.items() if guid not in from_community}
        lines = [
            "# Controller mappings for the native desktop host on " + platform + ".",
            "# Generated by scripts/update_controller_mappings.py; do not edit by hand.",
            "# Entries are fitted to what gilrs 0.11 applies; the script says how.",
            "# Sources (zlib licence, see README.md and the LICENSE files here):",
            "#   SDL_GameControllerDB " + args.community,
            "#   SDL src/joystick/SDL_gamepad_db.h " + args.sdl,
            "",
            "# From SDL_GameControllerDB.",
            *from_community.values(),
            "",
            "# From SDL's built-in list, for pads SDL_GameControllerDB lacks.",
            *added.values(),
            "",
        ]
        (OUT_DIR / file_name).write_text("\n".join(lines), encoding="utf-8")
        print(
            f"{file_name}: {len(from_community)} community + {len(added)} SDL-only entries, "
            f"{community_changed} community entries fitted "
            f"(dropped as unparseable: {community_dropped} community, {sdl_dropped} SDL)"
        )
    write_web_tables(
        community,
        sdl,
        [
            "SDL_GameControllerDB " + args.community,
            "SDL src/joystick/SDL_gamepad_db.h " + args.sdl,
        ],
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
