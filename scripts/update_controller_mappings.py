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
are loaded in order. Entries that gilrs 0.11 can't parse are left out, so a
parseable entry from the other source can stand in: SDL-only fields such as
`crc:` and `hint:` fail gilrs's parser, and GUIDs that aren't 32 hex digits
(SDL's `xinput` placeholder) never match a pad.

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

# The element names gilrs 0.11's SDL parser knows (mapping/parser.rs).
GILRS_KEYS = {
    "a", "b", "back", "c", "dpdown", "dpleft", "dpright", "dpup", "guide",
    "leftshoulder", "leftstick", "lefttrigger", "leftx", "lefty", "leftz",
    "misc1", "misc2", "misc3", "misc4", "misc5",
    "paddle1", "paddle2", "paddle3", "paddle4",
    "rightshoulder", "rightstick", "righttrigger", "rightx", "righty", "rightz",
    "start", "touchpad", "x", "y", "z",
}
GUID = re.compile(r"[0-9a-f]{32}")
KEY = re.compile(r"[+-]?([a-z0-9]+)")
VALUE = re.compile(r"b\d+|h\d+\.\d+|[+-]?a\d+~?")
STRING_LITERAL = re.compile(r'"([^"]*)"')


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as response:
        return response.read().decode("utf-8")


def gilrs_parses(entry):
    """Whether gilrs 0.11 parses this mapping line without error."""
    fields = entry.rstrip(",").split(",")
    if len(fields) < 2 or not GUID.fullmatch(fields[0]):
        return False
    for field in fields[2:]:
        parts = field.split(":")
        if len(parts) != 2:
            return False
        key, value = parts
        if key == "platform" or value == "":
            continue
        match = KEY.fullmatch(key)
        if not match or match.group(1) not in GILRS_KEYS or not VALUE.fullmatch(value):
            return False
    return True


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
    """GUID -> entry for one platform, the last parseable entry winning."""
    table = {}
    dropped = 0
    for entry_platform, entry in entries:
        if entry_platform != platform:
            continue
        if not gilrs_parses(entry):
            dropped += 1
            continue
        table.pop(entry[:32], None)
        table[entry[:32]] = entry
    return table, dropped


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--community", default=COMMUNITY_COMMIT)
    parser.add_argument("--sdl", default=SDL_COMMIT)
    args = parser.parse_args()

    community = list(community_entries(fetch(COMMUNITY_URL.format(args.community))))
    sdl = list(sdl_entries(fetch(SDL_URL.format(args.sdl))))

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for platform, file_name in PLATFORMS.items():
        from_community, community_dropped = winners(community, platform)
        from_sdl, sdl_dropped = winners(sdl, platform)
        added = {guid: entry for guid, entry in from_sdl.items() if guid not in from_community}
        lines = [
            "# Controller mappings for the native desktop host on " + platform + ".",
            "# Generated by scripts/update_controller_mappings.py; do not edit by hand.",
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
            f"{file_name}: {len(from_community)} community + {len(added)} SDL-only entries "
            f"(dropped as unparseable: {community_dropped} community, {sdl_dropped} SDL)"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
