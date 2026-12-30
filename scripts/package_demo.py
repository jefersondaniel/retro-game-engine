#!/usr/bin/env python3
"""Pack the platform demo for a computer, as releases offer it (ADR 0106).

    scripts/package_demo.py linux-x86_64 target/<triple>/release/platform-scene
    scripts/package_demo.py windows-x86_64 target/<triple>/release/platform-scene.exe

Writes target/demo/rge-platform-demo-v<version>-<platform>.tar.gz, or .zip for
Windows. Inside is one folder with the program, the files it loads at the paths
it loads them by, and the licences that go with every copy.

Standard library only; Python 3.11 for tomllib.
"""

import io
import subprocess
import sys
import tarfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = "examples/platform-scene/Cargo.toml"
TARGETS = {
    "linux-x86_64": "x86_64-unknown-linux-gnu",
    "windows-x86_64": "x86_64-pc-windows-msvc",
}
README = """Platform demo {version} of retro-game-engine

{start}

Arrow keys move, Space jumps, P pauses the music. On a gamepad, the
directional pad moves, the bottom button jumps and the right one pauses.

Made with retro-game-engine: https://jefersondaniel.com/retro-game-engine/
Pictures, sounds and font by Kenney and music by Komiku, all CC0; see the
licences beside them in examples/assets. THIRD-PARTY-NOTICES.txt covers the
libraries the program contains.
"""
# The program reads its files from the folder it is started in, which for a
# double-click on Linux is the user's home.
LAUNCHER = '#!/bin/sh\ncd "$(dirname "$(readlink -f "$0")")" && exec ./platform-scene "$@"\n'


def output(*command):
    run = subprocess.run([sys.executable, *command], cwd=ROOT, stdout=subprocess.PIPE)
    if run.returncode:
        sys.exit(f"package_demo: {command[0]} failed")
    return run.stdout


def contents(platform, program, version):
    """(name in the folder, bytes, whether it is a program)"""
    windows = platform.startswith("windows")
    start = "Start platform-scene.exe." if windows else "Start play.sh."
    readme = README.format(version=version, start=start)
    if windows:
        readme = readme.replace("\n", "\r\n")
    else:
        yield "play.sh", LAUNCHER.encode(), True
    yield program.name, program.read_bytes(), True
    yield "README.txt", readme.encode(), False
    for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
        yield licence, (ROOT / licence).read_bytes(), False
    notices = output(
        "scripts/third_party_notices.py", "-p", "platform-scene", "--features", "native",
        "--target", TARGETS[platform],
    )
    yield "THIRD-PARTY-NOTICES.txt", notices, False
    for line in output("scripts/vita/settings.py", "files", MANIFEST).decode().splitlines():
        source, _, name = line.rpartition("=")
        yield name, Path(source).read_bytes(), False


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in TARGETS:
        sys.exit(__doc__)
    platform, program = sys.argv[1], Path(sys.argv[2]).resolve()
    if not program.is_file():
        sys.exit(f"package_demo: no program at {program}")
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    version = workspace["workspace"]["package"]["version"]
    folder = f"rge-platform-demo-v{version}-{platform}"
    out = ROOT / "target/demo"
    out.mkdir(parents=True, exist_ok=True)

    if platform.startswith("windows"):
        archive = out / f"{folder}.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as pack:
            for name, data, _ in contents(platform, program, version):
                pack.writestr(f"{folder}/{name}", data)
    else:
        archive = out / f"{folder}.tar.gz"
        with tarfile.open(archive, "w:gz") as pack:
            for name, data, runs in contents(platform, program, version):
                entry = tarfile.TarInfo(f"{folder}/{name}")
                entry.size, entry.mode = len(data), 0o755 if runs else 0o644
                pack.addfile(entry, io.BytesIO(data))
    print(archive)


main()
