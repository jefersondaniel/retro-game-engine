#!/usr/bin/env python3
"""Builds a game outside this workspace against the crates as they would be published.

    python3 scripts/check_standalone_game.py
    RUSTUP_TOOLCHAIN=nightly-… python3 scripts/check_standalone_game.py --vita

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
resolve fresh. It depends on `rge-net` too, which no other published crate
brings in. It checks the desktop host, the browser (wasm32) and a
libretro core. Then it installs the packaged `rge-cli` the way
`cargo install rge-cli --locked` would (a debug build, to keep CI short) and
runs it once. Network access is needed to resolve dependencies.

--vita checks the game with `rge-vita` for the console instead, where alone that crate
is not empty. It needs a nightly Rust with `rust-src`, and no VitaSDK as nothing is
linked. `rge-net` stays out: it needs the Vita build's changed libraries.

CI runs it on every pull request, and the Release workflow before it
uploads anything (in a job without publishing rights, through
`publish_crates.py --check-only`).
"""

import json
import os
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
# The flag is explained in scripts/vita/build.sh.
VITA = "armv7-sony-vita-newlibeabihf"
VITA_FLAG = "-Zcrate-attr=feature(stdarch_arm_neon_intrinsics)"
VITA_CHECK = ["check", "--lib", "--target", VITA, "-Zbuild-std=std,panic_abort",
              "--config", f'target.{VITA}.rustflags=["{VITA_FLAG}"]']  # fmt: skip


def run(command, cwd):
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=cwd, check=True)


def check_cli(unpacked, work, version):
    """Installs the packaged rge-cli from its archive and runs it once."""
    source = unpacked / f"rge-cli-{version}"
    # Cargo packages a lockfile with every crate that has a binary; users'
    # `cargo install --locked` builds with it, so this does too.
    if not (source / "Cargo.lock").is_file():
        raise SystemExit(f"{source} has no Cargo.lock; `cargo install --locked` would not use one")
    # Unpacked here it sits inside this repository's workspace, which
    # crates.io's copy never does; an empty [workspace] keeps it alone, as
    # for the game.
    with open(source / "Cargo.toml", "a", encoding="utf-8") as manifest:
        manifest.write("\n[workspace]\n")
    root = work / "cli"
    run(
        ["cargo", "install", "--locked", "--debug", "--path", str(source),
         "--root", str(root), "--target-dir", str(work / "target")],
        work,
    )
    executable = root / "bin" / ("cargo-rge.exe" if os.name == "nt" else "cargo-rge")
    run([str(executable), "--version"], work)
    content = work / "index-check"
    (content / "assets").mkdir(parents=True)
    (content / "assets" / "hello.txt").write_text("hello", encoding="utf-8")
    # As Cargo runs it for `cargo rge asset-index`: with `rge` first.
    run([str(executable), "rge", "asset-index", str(content)], work)
    lines = (content / "asset-index.txt").read_text(encoding="utf-8").splitlines()
    if lines[1:] != ["5 assets/hello.txt"]:
        raise SystemExit(f"unexpected asset-index.txt from the installed rge-cli: {lines}")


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

[target.'cfg(not(target_os = "vita"))'.dependencies]
rge-net = "={versions["rge-net"]}"

[target.'cfg(target_os = "vita")'.dependencies]
rge-vita = "={versions["rge-vita"]}"

[patch.crates-io]
{patches}
""",
        encoding="utf-8",
    )
    # Its own workspace, so Cargo never takes it for a member of this one,
    # and its own target directory, so nothing built here is reused.
    with open(game / "Cargo.toml", "a", encoding="utf-8") as manifest:
        manifest.write("\n[workspace]\n")
    vita = sys.argv[1:] == ["--vita"]
    for check in [VITA_CHECK] if vita else CHECKS:
        run(["cargo", *check, "--target-dir", str(work / "target")], game)
    print("the published crates build a standalone game")
    if vita:
        return 0
    check_cli(unpacked, work, versions["rge-cli"])
    print("the packaged rge-cli installs and runs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
