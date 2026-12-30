#!/usr/bin/env python3
"""Print the notices that must go with a program built from this workspace.

    scripts/third_party_notices.py -p platform-scene --features native \
        --target x86_64-unknown-linux-gnu
    scripts/third_party_notices.py -p rge-vita -p platform-scene \
        --target armv7-sony-vita-newlibeabihf --vitasdk "$VITASDK" \
        -- $(scripts/vita/patched_crates.py target/vita-crates)

Lists every crate from outside the workspace the program links, with the licence
it declares, then the licence files those crates ship, each text once. The crates
must be downloaded already, as they are after a build. --vitasdk adds the C
libraries VitaSDK links into every program (ADR 0106). What follows `--` goes to
Cargo, so that a build with changed crates lists what it was built with.

Standard library only.
"""

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXTS = ROOT / "scripts/licences"
LICENCE_FILE = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.IGNORECASE)
REPOSITORY = "https://github.com/jefersondaniel/retro-game-engine"
RULE = "=" * 78


def cargo(*arguments):
    run = subprocess.run(["cargo", *arguments], cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8")
    if run.returncode:
        sys.exit(f"third_party_notices: cargo {arguments[0]} failed")
    return run.stdout


def linked_crates(args):
    """(name, version) of every crate in the program."""
    command = ["tree", "--locked", *args.cargo, "--edges", "normal"]
    command += ["--target", args.target, "--prefix", "none", "--format", "{p}"]
    for package in args.package:
        command += ["-p", package]
    if args.features:
        command += ["--features", args.features]
    # Between the packages asked for, Cargo leaves an empty line.
    lines = [line.split() for line in cargo(*command).splitlines() if line]
    return {(name, version.removeprefix("v")) for name, version, *_ in lines}


def section(title, text):
    return f"{RULE}\n{title}\n{RULE}\n\n{text.strip()}\n"


def changes(packages):
    """A crate from a folder is a copy that scripts/vita/patched_crates.py changed."""
    names = ", ".join(f"{p['name']} {p['version']}" for p in packages if not p["source"])
    if not names:
        return "unmodified"
    return f"unmodified except\n{names}, whose changes are in\n{program_source()}/scripts/vita/patches"


def crate_notices(args):
    linked = linked_crates(args)
    metadata = json.loads(cargo("metadata", "--locked", "--format-version", "1", *args.cargo))
    packages = [p for p in metadata["packages"] if (p["name"], p["version"]) in linked]
    if len(packages) != len(linked):
        sys.exit("third_party_notices: cargo tree and cargo metadata disagree")
    packages = [p for p in packages if p["id"] not in metadata["workspace_members"]]
    packages.sort(key=lambda package: package["name"])

    listing, texts = [], {}
    for package in packages:
        name = f"{package['name']} {package['version']}"
        source = package["repository"] or f"https://crates.io/crates/{package['name']}"
        licence = package["license"] or "see its licence file below"
        listing.append(f"- {name}: {licence}. {source}")
        for path in sorted(Path(package["manifest_path"]).parent.iterdir()):
            if path.is_file() and LICENCE_FILE.match(path.name):
                text = path.read_text(encoding="utf-8", errors="replace").strip()
                texts.setdefault("\n".join(line.rstrip() for line in text.splitlines()), []).append(name)
    if any("MPL-2.0" in (package["license"] or "") for package in packages):
        mpl = (TEXTS / "MPL-2.0.txt").read_text(encoding="utf-8")
        texts.setdefault(mpl.strip(), []).append("the crates above under MPL-2.0")
    yield section(
        "Rust crates",
        f"This program contains the crates below, {changes(packages)}. The exact source of each is\n"
        "at https://crates.io/crates/<name>/<version>, which is also where to get the\n"
        "source of those under MPL-2.0. It also contains Rust's standard library, under\n"
        "MIT or Apache-2.0: https://github.com/rust-lang/rust\n\n" + "\n".join(listing),
    )
    for text, names in texts.items():
        yield section("Licence of " + ", ".join(names), text)


def program_source():
    """Where the source this program is built from can be had."""
    commit = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8"
    )
    if commit.returncode:
        return REPOSITORY
    return f"{REPOSITORY}/tree/{commit.stdout.strip()}"


def vitasdk_notices(sdk):
    built = dict(
        line.split(None, 1)
        for line in (sdk / "version_info.txt").read_text(encoding="utf-8").splitlines()
        if len(line.split(None, 1)) == 2
    )
    threads, newlib = built["pthread-embedded"].strip(), built["newlib"].strip()
    yield section(
        "pthread-embedded",
        "This program contains the thread library pthread-embedded, unmodified, which is\n"
        "under the GNU Lesser General Public License, version 2 or later. You may\n"
        "modify it and use the program with your version of it, and take the program\n"
        "apart to debug that.\n\n"
        f"Its source: https://github.com/vitasdk/pthread-embedded/tree/{threads}\n"
        f"The program's source: {program_source()}\n\n"
        "To put your version in the program, on x86_64 Linux:\n\n"
        "1. In the program's source, run scripts/vita/install_sdk.sh ~/vitasdk, then\n"
        "   export VITASDK=~/vitasdk PATH=~/vitasdk/bin:$PATH\n"
        "2. In your source of pthread-embedded, run make -C platform/vita\n"
        "3. Copy the platform/vita/libpthread.a it makes over\n"
        "   ~/vitasdk/arm-vita-eabi/lib/libpthread.a\n"
        "4. In the program's source, delete target/armv7-sony-vita-newlibeabihf if it\n"
        "   exists, install the Rust toolchain that CONTRIBUTING.md names for the Vita,\n"
        "   and run scripts/vita/build.sh platform-scene, or the name of the game you\n"
        "   have.\n\n"
        + (TEXTS / "LGPL-2.1.txt").read_text(encoding="utf-8"),
    )
    yield section(
        "pthread-embedded, its part for the Vita",
        (TEXTS / "pthread-embedded-vita-MIT.txt").read_text(encoding="utf-8"),
    )
    yield section(
        "newlib, the C library",
        f"https://github.com/vitasdk/newlib/tree/{newlib}\n\n"
        + (TEXTS / "newlib.txt").read_text(encoding="utf-8", errors="replace"),
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("-p", "--package", action="append", required=True)
    parser.add_argument("--features")
    parser.add_argument("--target", required=True)
    parser.add_argument("--vitasdk", type=Path)
    parser.add_argument("cargo", nargs="*")
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    print("Notices for the software this program contains. The engine and the example\ngames are under MIT or Apache-2.0, at your choice.\n")
    if args.vitasdk:
        for text in vitasdk_notices(args.vitasdk):
            print(text)
    for text in crate_notices(args):
        print(text)


main()
