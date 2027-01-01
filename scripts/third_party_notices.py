#!/usr/bin/env python3
"""Print the notices that must go with a program made with the engine.

    scripts/third_party_notices.py -p platform-scene --features native \
        --target x86_64-unknown-linux-gnu
    scripts/third_party_notices.py -p rge-vita -p platform-scene \
        --target armv7-sony-vita-newlibeabihf --vitasdk "$VITASDK" \
        -- $(scripts/vita/patched_crates.py --out target/vita-crates -p rge-vita --dev)
    scripts/third_party_notices.py --workspace ../my-game -p my-game \
        --target armv7-sony-vita-newlibeabihf --vitasdk "$VITASDK"

Lists every crate from outside the workspace the program links, with the licence
it declares, then the licence files those crates ship, each text once. The crates
must be downloaded already, as they are after a build. --vitasdk adds the C
libraries VitaSDK links into every program (ADR 0106). What follows `--` goes to
Cargo, so that a build with changed crates lists what it was built with.

--workspace is the workspace of a game that is not in this repository. Its own
packages, there or in a folder beside it, are left out: what their licence is, and
that it goes with the program, is the game's to say. The LGPL text for VitaSDK's
thread library must tell players where the program's source is, and how to build it
again. The source is `repository` in the Cargo.toml of the first package named. Of
what Cargo was given, only the choice of features is written there: players read it, and
the rest can hold a path or a password.

Standard library only.
"""

import argparse
import json
import re
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEXTS = ROOT / "scripts/licences"
LICENCE_FILE = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.IGNORECASE)
REPOSITORY = "https://github.com/jefersondaniel/retro-game-engine"
RULE = "=" * 78


def cargo(args, *arguments):
    run = subprocess.run(["cargo", *arguments], cwd=args.workspace, stdout=subprocess.PIPE, encoding="utf-8")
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
    lines = [line.split() for line in cargo(args, *command).splitlines() if line]
    return {(name, version.removeprefix("v")) for name, version, *_ in lines}


def section(title, text):
    return f"{RULE}\n{title}\n{RULE}\n\n{text.strip()}\n"


def is_patched(package):
    """scripts/vita/patched_crates.py keeps the patch beside the copy it changed."""
    folder = Path(package["manifest_path"]).parent
    return folder.with_name(folder.name + ".patch").is_file()


def is_the_games(package, metadata):
    """Whether it is the program's own: of its workspace, or a folder it names by path."""
    from_folder = package["source"] is None and ROOT not in Path(package["manifest_path"]).parents
    return package["id"] in metadata["workspace_members"] or (from_folder and not is_patched(package))


def changes(packages):
    names = ", ".join(f"{p['name']} {p['version']}" for p in packages if is_patched(p))
    if not names:
        return "unmodified"
    return f"unmodified except\n{names}, whose changes are in\n{source(REPOSITORY, ROOT)}/scripts/vita/patches"


def crate_notices(args, metadata):
    linked = linked_crates(args)
    packages = [p for p in metadata["packages"] if (p["name"], p["version"]) in linked]
    if len(packages) != len(linked):
        sys.exit("third_party_notices: cargo tree and cargo metadata disagree")
    packages = [p for p in packages if not is_the_games(p, metadata)]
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
        "source of those under MPL-2.0; the engine's own, rge-*, are in its repository. The\n"
        "program also contains Rust's standard library, under MIT or Apache-2.0:\n"
        "https://github.com/rust-lang/rust\n\n" + "\n".join(listing),
    )
    for text, names in texts.items():
        yield section("Licence of " + ", ".join(names), text)


def git(folder, *arguments):
    """What git answers in `folder`, or nothing where there is no repository."""
    run = subprocess.run(
        ["git", *arguments], cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, encoding="utf-8"
    )
    return None if run.returncode else run.stdout.strip()


def source(repository, folder):
    """Where the source in `folder` can be had, at the commit that is checked out."""
    commit = git(folder, "rev-parse", "HEAD")
    if commit is None or not repository.startswith("https://github.com/"):
        return repository
    return f"{repository.removesuffix('.git')}/tree/{commit}"


def features(options):
    """Those of Cargo's options that choose features."""
    parser = argparse.ArgumentParser(add_help=False, allow_abbrev=False)
    parser.add_argument("-F", "--features", action="append", default=[])
    parser.add_argument("--all-features", action="store_true")
    parser.add_argument("--no-default-features", action="store_true")
    chosen, _ = parser.parse_known_args(options)
    listed = ["--features", " ".join(chosen.features)] if chosen.features else []
    return [
        *(["--all-features"] if chosen.all_features else []),
        *(["--no-default-features"] if chosen.no_default_features else []),
        *listed,
    ]


def relinking(args, metadata):
    """The program's source, and the command there that builds it again."""
    if args.workspace.resolve() == ROOT:
        return source(REPOSITORY, ROOT), "scripts/vita/build.sh platform-scene\n   (or the name of the game you have)"
    package = next(p for p in metadata["packages"] if p["name"] == args.package[0])
    # The program can be in a folder of its repository.
    inside = git(args.workspace, "rev-parse", "--show-prefix") or ""
    folder = f"<the program's source>/{inside}".rstrip("/")
    command = f"scripts/vita/build.sh --game {folder} -p {package['name']}"
    if chosen := features(args.cargo):
        command += f" -- {shlex.join(chosen)}"
    if git(args.workspace, "status", "--porcelain"):
        print(
            "The game's repository has changes that are not committed. The notices of this program send "
            "players to the last commit for its source: commit first if you give it to anyone.",
            file=sys.stderr,
        )
    if not package["repository"]:
        print(
            f"{package['name']} names no `repository` in its Cargo.toml. A Vita program contains a "
            "library under the LGPL: whoever you give it to must be able to link it again with "
            "another version of that library.",
            file=sys.stderr,
        )
        return "ask whoever gave you the program", command
    return source(package["repository"], args.workspace), command


def vitasdk_notices(args, metadata):
    sdk = args.vitasdk
    program, build = relinking(args, metadata)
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
        f"The program's source: {program}\n"
        f"The engine's source: {source(REPOSITORY, ROOT)}\n\n"
        "To put your version in the program, on x86_64 Linux:\n\n"
        "1. In the engine's source, run scripts/vita/install_sdk.sh ~/vitasdk, then\n"
        "   export VITASDK=~/vitasdk PATH=~/vitasdk/bin:$PATH\n"
        "2. In your source of pthread-embedded, run make -C platform/vita\n"
        "3. Copy the platform/vita/libpthread.a it makes over\n"
        "   ~/vitasdk/arm-vita-eabi/lib/libpthread.a\n"
        "4. In the program's source, delete target/armv7-sony-vita-newlibeabihf if it\n"
        "   exists. In the engine's, install the Rust toolchain that CONTRIBUTING.md names\n"
        f"   for the Vita, and run\n   {build}\n\n"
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
    parser.add_argument("--workspace", type=Path, default=ROOT)
    parser.add_argument("-p", "--package", action="append", required=True)
    parser.add_argument("--features")
    parser.add_argument("--target", required=True)
    parser.add_argument("--vitasdk", type=Path)
    parser.add_argument("cargo", nargs="*")
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    metadata = json.loads(cargo(args, "metadata", "--locked", "--format-version", "1", *args.cargo))
    ours = args.workspace.resolve() == ROOT
    engine = "The engine and the example\ngames are" if ours else f"Its engine,\n{REPOSITORY}, is"
    print(f"Notices for the software this program contains. {engine} under MIT or Apache-2.0, at your choice.\n")
    if args.vitasdk:
        for text in vitasdk_notices(args, metadata):
            print(text)
    for text in crate_notices(args, metadata):
        print(text)


main()
