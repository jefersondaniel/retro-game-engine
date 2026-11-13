#!/usr/bin/env python3
"""Regenerate the desktop host's controller mapping tables.

The native desktop host reads pads through gilrs, which takes SDL-format
mappings keyed by a pad's GUID. This script builds the tables it ships, one
per desktop platform, under crates/engine-native/controller-mappings/, from
two upstream sources pinned to a commit:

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

Usage, from the repository root:

    python3 -I scripts/update_controller_mappings.py [--community SHA] [--sdl SHA]

Without arguments it refetches the pinned commits below, so running it again
must leave the tables unchanged. To update, pass the new commits, check the
diff, and update the pins here and in the tables' README.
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
    return 0


if __name__ == "__main__":
    sys.exit(main())
