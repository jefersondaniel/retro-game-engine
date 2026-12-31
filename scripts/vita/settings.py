#!/usr/bin/env python3
"""Print what a game's manifest says about its Vita package, checked.

    scripts/vita/settings.py icon examples/platform-scene/Cargo.toml
    scripts/vita/settings.py files examples/platform-scene/Cargo.toml

`icon` prints the icon's path, or nothing when the game names none:

    [package.metadata.rge.vita]
    icon = "vita-icon.png"      # relative to the manifest's folder

The console takes one kind of picture: 128x128, 8-bit palette, not interlaced,
without transparency. It is reported to refuse a package with any other near
the end of the installation, with 0x8010113D, and an emulator accepts them all,
so a wrong one is refused here (ADR 0106).

`files` prints `<path on disk>=<path in the package>` for every file of the
folders in the game's `assets` list, the one `cargo rge` packages from.
"""

import struct
import sys
import tomllib
from pathlib import Path

SIDE = 128
PALETTE = 3


def problem(png: bytes) -> str | None:
    if png[:8] != b"\x89PNG\r\n\x1a\n" or png[12:16] != b"IHDR" or len(png) < 33:
        return "is not a PNG"
    width, height, depth, color, _, _, interlaced = struct.unpack(">IIBBBBB", png[16:29])
    if (width, height) != (SIDE, SIDE):
        return f"is {width}x{height}"
    if (depth, color) != (8, PALETTE):
        return "does not have an 8-bit palette"
    if interlaced:
        return "is interlaced"
    at = 8
    while at + 8 <= len(png):
        size, kind = struct.unpack(">I4s", png[at : at + 8])
        if kind == b"tRNS":
            return "has transparency"
        if kind == b"IEND":
            return None
        at += 12 + size
    return "is cut short"


def print_icon(manifest: Path, settings: dict) -> None:
    icon = settings.get("vita", {}).get("icon")
    if icon is None:
        return
    path = manifest.parent / icon
    if not path.is_file():
        sys.exit(f"{manifest}: no icon at {path}")
    if wrong := problem(path.read_bytes()):
        sys.exit(
            f"{path} {wrong}: a Vita icon is a {SIDE}x{SIDE} PNG with an 8-bit palette, "
            "not interlaced, without transparency. ImageMagick makes one with\n"
            f"  magick in.png -resize {SIDE}x{SIDE} -background black -gravity center "
            f"-extent {SIDE}x{SIDE} -alpha remove -alpha off -colors 256 PNG8:icon.png"
        )
    print(path)


def print_files(manifest: Path, settings: dict) -> None:
    root = (manifest.parent / settings.get("content-root", ".")).resolve()
    for folder in settings.get("assets", []):
        if not (root / folder).is_dir():
            sys.exit(f"{manifest}: no asset folder at {root / folder}")
        for path in sorted((root / folder).rglob("*")):
            if path.is_file():
                print(f"{path}={path.relative_to(root).as_posix()}")


def main() -> None:
    commands = {"icon": print_icon, "files": print_files}
    if len(sys.argv) != 3 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    manifest = Path(sys.argv[2])
    package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
    commands[sys.argv[1]](manifest, package.get("metadata", {}).get("rge", {}))


main()
