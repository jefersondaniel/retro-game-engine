#!/usr/bin/env python3
"""Prepare the libraries that need a change to build for the Vita.

    scripts/vita/patched_crates.py --out target/vita-crates -p rge-vita --dev
    scripts/vita/patched_crates.py --out out --workspace ../my-game -p my-game

Copies each crate that has a patch in scripts/vita/patches/, and that the packages
link, out of Cargo's sources and applies the patch. The versions are those of the
workspace's Cargo.lock, so there are none to keep in step, and no other build sees any
of it. Prints the arguments that make Cargo use the copies: nothing for a game that
links none of these crates.

The arguments are Cargo's path overrides, which leave the lock file as it is. `[patch]`
needs another lock file, and `-Z build-std` then takes the standard library's crates
from that one too, in versions the library does not build with. Cargo warns that a
changed copy has another list of dependencies: rtc-shared's leaves out one that does not
exist for the Vita.

A patch is named after the crate and the version it was made for. When the
workspace has another version this stops and says how to choose that one, as the
change has to be looked at again for any other. The game names it as an exact
dependency: rtc's crates each want the others in at least their own version, so
`cargo update --precise` cannot take one of them back alone.
What follows `--` goes to Cargo.
"""

import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PATCHES = ROOT / "scripts/vita/patches"
TARGET = "armv7-sony-vita-newlibeabihf"


def cargo(args: argparse.Namespace, *command: str) -> str:
    run = subprocess.run(
        ["cargo", *command, "--locked", *args.cargo],
        cwd=args.workspace,
        stdout=subprocess.PIPE,
        encoding="utf-8",
    )
    if run.returncode:
        sys.exit(f"patched_crates: cargo {command[0]} failed")
    return run.stdout


def linked(args: argparse.Namespace) -> set[tuple[str, str]]:
    """(name, version) of every crate the packages link."""
    edges = "normal,dev" if args.dev else "normal"
    packages = [argument for name in args.package for argument in ("-p", name)]
    options = ["--target", TARGET, "--edges", edges, "--prefix", "none", "--format", "{p}"]
    lines = [line.split() for line in cargo(args, "tree", *packages, *options).splitlines() if line]
    return {(name, version.removeprefix("v")) for name, version, *_ in lines}


def prepare(crate: str, patch: Path, source: Path, out: Path) -> Path:
    folder = out / crate
    applied = out / f"{crate}.patch"
    # Copied again only for another patch: Cargo rebuilds what has changed.
    if applied.is_file() and applied.read_bytes() == patch.read_bytes():
        return folder
    applied.unlink(missing_ok=True)
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(source, folder)
    # No fuzz: a patch that only nearly fits was made for something else.
    subprocess.run(
        ["patch", "--strip=0", "--fuzz=0", "--no-backup-if-mismatch", f"--input={patch}"],
        cwd=folder,
        check=True,
        stdout=sys.stderr,
    )
    shutil.copy(patch, applied)
    return folder


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--workspace", type=Path, default=ROOT)
    parser.add_argument("-p", "--package", action="append", required=True)
    parser.add_argument("--dev", action="store_true", help="their examples are built too")
    parser.add_argument("cargo", nargs="*")
    args = parser.parse_args()

    crates = linked(args)
    patches, others = [], []
    for patch in sorted(PATCHES.glob("*.patch")):
        name, version = patch.stem.rsplit("-", 1)
        versions = [linked for crate, linked in crates if crate == name]
        if versions:
            patches.append((name, version, patch))
        if versions and versions != [version]:
            others.append(f"{name} {', '.join(versions)}")
    if others:
        exact = "\n".join(f'    {name} = "={version}"' for name, version, _ in patches)
        sys.exit(
            f"The game links {' and '.join(others)}. Building it for the Vita needs a changed copy, and "
            "the engine has that change for another version. In the Cargo.toml of the Vita program, "
            f"write under [dependencies]\n{exact}\n"
            f"and run `cargo update` in {args.workspace}: Cargo then chooses the crates that go with them."
        )
    if not patches:
        return

    metadata = json.loads(cargo(args, "metadata", "--format-version", "1"))
    packages = {(package["name"], package["version"]): package for package in metadata["packages"]}
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    folders = []
    for name, version, patch in patches:
        package = packages[name, version]
        if not (package["source"] or "").startswith("registry"):
            sys.exit(f"{patch}: {name} {version} is not from crates.io")
        folders.append(str(prepare(patch.stem, patch, Path(package["manifest_path"]).parent, out)))
    # No spaces, so that a shell can pass it on without quotes.
    print(f"--config\npaths={json.dumps(folders, separators=(',', ':'))}")


main()
