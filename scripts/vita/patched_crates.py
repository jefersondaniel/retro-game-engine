#!/usr/bin/env python3
"""Prepare the libraries that need a change to build for the Vita.

    scripts/vita/patched_crates.py --out target/vita-crates -p rge-vita --dev
    scripts/vita/patched_crates.py --out out --workspace ../my-game -p my-game

Copies each crate that has a patch in scripts/vita/patches/, and that the packages
link, out of Cargo's sources, applies the patch, and writes a lock file that takes
the copies. Both come from the workspace's Cargo.lock, so there are no versions to
keep in step, and no other build sees any of it. Prints the arguments that make
Cargo use them: nothing for a game that links none of these crates.

A patch is named after the crate and the version it was made for. When the
workspace has another version this stops and says how to choose that one, as the
change has to be looked at again for any other.
What follows `--` goes to Cargo.
"""

import argparse
import json
import re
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
    patches = []
    for patch in sorted(PATCHES.glob("*.patch")):
        name, version = patch.stem.rsplit("-", 1)
        versions = [linked for crate, linked in crates if crate == name]
        if versions and versions != [version]:
            sys.exit(
                f"The game links {name} {', '.join(versions)}. Building it for the Vita needs a changed copy, "
                f"and the engine has that change for {version} only. In {args.workspace}, run\n"
                f"    cargo update -p {name} --precise {version}"
            )
        if versions:
            patches.append((name, version, patch))
    if not patches:
        return

    metadata = json.loads(cargo(args, "metadata", "--format-version", "1"))
    sources = {
        (package["name"], package["version"]): Path(package["manifest_path"]).parent
        for package in metadata["packages"]
    }
    lock = (Path(metadata["workspace_root"]) / "Cargo.lock").read_text()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    arguments = []
    for name, version, patch in patches:
        # A crate from a folder has no source and no checksum in a lock file.
        entry = f'name = "{name}"\nversion = "{version}"\n'
        lock, found = re.subn(
            re.escape(entry) + r'source = "registry[^\n]*\nchecksum = [^\n]*\n', entry, lock
        )
        if found != 1:
            sys.exit(f"{patch}: {name} {version} is not from crates.io")
        folder = prepare(patch.stem, patch, sources[name, version], out)
        arguments += ["--config", f"patch.crates-io.{name}.path={json.dumps(str(folder))}"]
    lock_file = out / "Cargo.lock"
    if not lock_file.is_file() or lock_file.read_text() != lock:
        lock_file.write_text(lock)
    arguments += ["--config", f"resolver.lockfile-path={json.dumps(str(lock_file))}"]
    print("\n".join(arguments))


main()
