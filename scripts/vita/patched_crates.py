#!/usr/bin/env python3
"""Prepare the libraries that need a change to build for the Vita.

    scripts/vita/patched_crates.py target/vita-crates

Copies each crate that has a patch in scripts/vita/patches/ out of Cargo's
sources, applies the patch, and writes a lock file that takes the copies. Both
come from the workspace's Cargo.lock, so there are no versions to keep in step,
and no other build sees any of it. Prints the arguments that make Cargo use them.

A patch is named after the crate and the version it was made for. When the
workspace has moved on this stops, as the change has to be looked at again.
"""

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PATCHES = ROOT / "scripts/vita/patches"


def sources() -> dict[str, Path]:
    """The folder of every crate in Cargo.lock, by `name-version`."""
    command = ["cargo", "metadata", "--locked", "--format-version", "1"]
    listed = subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout
    return {
        f"{package['name']}-{package['version']}": Path(package["manifest_path"]).parent
        for package in json.loads(listed)["packages"]
    }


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
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    lock = (ROOT / "Cargo.lock").read_text()
    known = sources()
    arguments = []
    for patch in sorted(PATCHES.glob("*.patch")):
        crate = patch.stem
        name, version = crate.rsplit("-", 1)
        # A crate from a folder has no source and no checksum in a lock file.
        entry = f'name = "{name}"\nversion = "{version}"\n'
        lock, found = re.subn(
            re.escape(entry) + r'source = "registry[^\n]*\nchecksum = [^\n]*\n', entry, lock
        )
        if found != 1 or crate not in known:
            sys.exit(f"{patch}: the workspace does not use {crate}; make the patch for its version")
        folder = prepare(crate, patch, known[crate], out)
        arguments += ["--config", f"patch.crates-io.{name}.path={json.dumps(str(folder))}"]
    lock_file = out / "Cargo.lock"
    if not lock_file.is_file() or lock_file.read_text() != lock:
        lock_file.write_text(lock)
    arguments += ["--config", f"resolver.lockfile-path={json.dumps(str(lock_file))}"]
    print("\n".join(arguments))


main()
