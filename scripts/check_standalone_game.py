#!/usr/bin/env python3
"""Builds a game outside this workspace against the crates as they would be published.

    python3 scripts/check_standalone_game.py

Inside the workspace every crate builds with the workspace's Cargo.lock and
with features that other members turn on. A game made with `cargo new`
gets neither: Cargo resolves the newest compatible dependencies for it, and
only the features the published crates ask for themselves. A crate that
leans on the workspace for a feature then builds here and fails for every
game on crates.io.

This packages the publishable crates (`cargo package`, the files crates.io
would receive), unpacks them, and builds the quick start's game
(docs/snippets/minimal-game) as its own project. Each `rge-*` dependency is
patched to its unpacked package, and there is no lockfile, so dependencies
resolve fresh. It checks the desktop host, the browser (wasm32) and a
libretro core. Network access is needed to resolve dependencies.

CI runs it on every pull request, and the Release workflow before it
uploads anything (in a job without publishing rights, through
`publish_crates.py --check-only`).
"""

import json
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path

sys.dont_write_bytecode = True  # importing the publisher leaves no __pycache__
sys.path.insert(0, str(Path(__file__).resolve().parent))
from publish_crates import publishable_crates  # noqa: E402

REPO = Path(__file__).resolve().parent.parent
GAME_SOURCES = REPO / "docs/snippets/minimal-game/src"
# The snippet's own package name: its `main.rs` refers to the library by it.
GAME_PACKAGE = "minimal-game-snippet"
FACADE = "rge-engine"
# Publishable host tools: packaged with the rest, so their archives are
# checked too, but never a game's dependency, so never patched in.
HOST_TOOLS = {"rge-cli"}
# What a game builds, as the quick start and the libretro tutorial build it.
CHECKS = [
    ["check", "--features", "native"],
    ["check", "--target", "wasm32-unknown-unknown", "--lib"],
    ["check", "--features", "libretro", "--lib"],
]


def run(command, cwd):
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=cwd, check=True)


def target_directory():
    metadata = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"],
            cwd=REPO,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    )
    return Path(metadata["target_directory"])


def main():
    crates = publishable_crates()
    versions = dict(crates)
    target = target_directory()
    work = target / "standalone-game"
    shutil.rmtree(work, ignore_errors=True)
    unpacked = work / "crates"
    game = work / "game"
    unpacked.mkdir(parents=True)

    # --no-verify: verification builds with the workspace's lockfile, which
    # is what this check avoids. The game's build below is the verification.
    # --allow-dirty: check the sources as they are, committed or not.
    package = ["cargo", "package", "--locked", "--no-verify", "--allow-dirty"]
    for name, _ in crates:
        package += ["-p", name]
    run(package, REPO)
    for name, version in crates:
        with tarfile.open(target / "package" / f"{name}-{version}.crate") as archive:
            archive.extractall(unpacked, filter="data")

    shutil.copytree(GAME_SOURCES, game / "src")
    patches = "\n".join(
        f'{name} = {{ path = "{(unpacked / f"{name}-{version}").as_posix()}" }}'
        for name, version in crates
        if name not in HOST_TOOLS
    )
    (game / "Cargo.toml").write_text(
        f"""[package]
name = "{GAME_PACKAGE}"
edition = "2021"
publish = false

[features]
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
anyhow = "1"
engine = {{ package = "{FACADE}", version = "={versions[FACADE]}" }}

[patch.crates-io]
{patches}
""",
        encoding="utf-8",
    )
    # Its own workspace, so Cargo never takes it for a member of this one,
    # and its own target directory, so nothing built here is reused.
    with open(game / "Cargo.toml", "a", encoding="utf-8") as manifest:
        manifest.write("\n[workspace]\n")
    for check in CHECKS:
        run(["cargo", *check, "--target-dir", str(work / "target")], game)
    print("the published crates build a standalone game")
    return 0


if __name__ == "__main__":
    sys.exit(main())
