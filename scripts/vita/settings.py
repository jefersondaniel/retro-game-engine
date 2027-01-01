#!/usr/bin/env python3
"""Print what a game's manifest says about its Vita package, checked.

    scripts/vita/settings.py icon examples/platform-scene/Cargo.toml
    scripts/vita/settings.py files examples/platform-scene/Cargo.toml
    scripts/vita/settings.py program ../my-game [my-game-vita]
    scripts/vita/settings.py folders ../my-game [option of Cargo ...]

`icon` prints the icon's path, or nothing when the game names none:

    [package.metadata.rge.vita]
    icon = "vita-icon.png"      # relative to the manifest's folder

The console takes one kind of picture: 128x128, 8-bit palette, not interlaced,
without transparency. It is reported to refuse a package with any other near
the end of the installation, with 0x8010113D, and an emulator accepts them all,
so a wrong one is refused here (ADR 0106).

`files` prints `<path on disk>=<path in the package>` for every file of the
folders in the game's `assets` list, the one `cargo rge` packages from: `assets`
when it names none and that folder exists. As there, an entry is below the content
root, hidden files stay out, and links are followed.

`program` finds the Vita program of a game outside this repository, by its package's
name or in the folder given. It prints, a line each: the package, its program, its
manifest, the target folder, and what the system is told:

    [package.metadata.rge.vita]
    title-id = "MYGM00001"      # there is no default
    label = "My Game"           # default: the package name

with the package's version as the two numbers the system has room for: 1.4.2 is
`01.04`.

`folders` prints the folder of every crate that the workspace takes from this computer
and not from a registry or a repository, such as the game beside its Vita program.
"""

import json
import re
import struct
import subprocess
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


def asset_path(manifest: Path, entry: str) -> str:
    """The entry as a path below the content root, as `cargo rge` reads it."""
    parts = [part for part in re.split(r"[/\\]", entry) if part not in ("", ".")]
    if entry.startswith(("/", "\\")) or re.match(r"[A-Za-z]:", entry) or ".." in parts:
        sys.exit(f"{manifest}: asset folder {entry!r} must be a relative path without `..`; see content-root")
    if not parts:
        sys.exit(f"{manifest}: asset folder {entry!r} must name a folder below the content root, not the root")
    return "/".join(parts)


def files_in(folder: Path, inside: str, above: list[Path]) -> dict[str, Path]:
    """The files by their path in the package. A link counts as what it points at."""
    real = folder.resolve()
    if real in above:
        sys.exit(f"{folder} links back to {real}, a folder it is inside; remove the link")
    files = {}
    for path in folder.iterdir():
        if path.name.startswith("."):
            continue
        name = f"{inside}/{path.name}"
        if path.is_dir():
            files |= files_in(path, name, [*above, real])
        elif path.is_file():
            files[name] = path
        elif path.is_symlink():
            sys.exit(f"{path} links to nothing")
    return files


def print_files(manifest: Path, settings: dict) -> None:
    root = (manifest.parent / settings.get("content-root", ".")).resolve()
    if not root.is_dir():
        sys.exit(f"{manifest}: no content root at {root}")
    default = ["assets"] if (root / "assets").is_dir() else []
    files = {}
    for entry in settings.get("assets", default):
        folder = asset_path(manifest, entry)
        if not (root / folder).is_dir():
            sys.exit(f"{manifest}: no asset folder at {root / folder}")
        files |= files_in(root / folder, folder, [])
    for name, path in sorted(files.items()):
        print(f"{path}={name}")


def print_program(folder: Path, name: str | None) -> None:
    command = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    listed = subprocess.run(command, cwd=folder, stdout=subprocess.PIPE)
    if listed.returncode:
        sys.exit(f"{folder}: cargo metadata failed")
    metadata = json.loads(listed.stdout)
    own = (folder / "Cargo.toml").resolve()
    package = next(
        (
            package
            for package in metadata["packages"]
            if (package["name"] == name if name else Path(package["manifest_path"]) == own)
        ),
        None,
    )
    if package is None:
        sys.exit(f"{folder}: no package {name or 'there'}; name the Vita program's with -p")
    manifest = package["manifest_path"]
    programs = [target["name"] for target in package["targets"] if "bin" in target["kind"]]
    if len(programs) != 1:
        sys.exit(f"{manifest}: a Vita package holds one program, and this makes {len(programs)}")

    vita = ((package["metadata"] or {}).get("rge") or {}).get("vita") or {}
    title_id = vita.get("title-id", "")
    if not re.fullmatch(r"[A-Z]{4}[0-9]{5}", title_id):
        sys.exit(
            f'{manifest}: `title-id` in [package.metadata.rge.vita] is "{title_id}". It must be '
            'four capital letters and five digits, such as "MYGM00001". Choose one no other '
            "program has, and keep it: the console takes another one for another program."
        )
    major, minor = (int(number) for number in package["version"].split(".")[:2])
    if max(major, minor) > 99:
        sys.exit(f"{manifest}: a Vita version has two digits for each number of {package['version']}")
    print(package["name"], programs[0], manifest, metadata["target_directory"], sep="\n")
    print(title_id, vita.get("label", package["name"]), f"{major:02}.{minor:02}", sep="\n")


def print_folders(workspace: Path, options: list[str]) -> None:
    command = ["cargo", "metadata", "--locked", "--format-version", "1", *options]
    listed = subprocess.run(command, cwd=workspace, stdout=subprocess.PIPE)
    if listed.returncode:
        sys.exit(f"{workspace}: cargo metadata failed")
    for package in json.loads(listed.stdout)["packages"]:
        if package["source"] is None:
            print(Path(package["manifest_path"]).parent)


def main() -> None:
    if sys.argv[1:2] == ["folders"] and len(sys.argv) >= 3:
        print_folders(Path(sys.argv[2]), sys.argv[3:])
        return
    if sys.argv[1:2] == ["program"] and len(sys.argv) in (3, 4):
        print_program(Path(sys.argv[2]), sys.argv[3] if len(sys.argv) == 4 else None)
        return
    commands = {"icon": print_icon, "files": print_files}
    if len(sys.argv) != 3 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    manifest = Path(sys.argv[2])
    package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
    commands[sys.argv[1]](manifest, package.get("metadata", {}).get("rge", {}))


main()
