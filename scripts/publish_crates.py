#!/usr/bin/env python3
"""Publishes the workspace's crates to crates.io, or checks that they would publish.

    python3 scripts/publish_crates.py            # publish (CARGO_REGISTRY_TOKEN set)
    python3 scripts/publish_crates.py --dry-run  # package and verify, upload nothing

The crates are the workspace members without `publish = false`: the engine's
`rge-*` crates and the `rge-cli` tool (ADR 0103). Examples, docs snippets and
the other tools are never published.

Trusted publishing works only for a crate that exists, so a name that crates.io does not
have yet would stop a release between two batches of uploads. This looks first, uploads
nothing then, and says how to publish by hand. The Release workflow looks before it makes
the tag too (`--names-only`).

A crate whose version is already on crates.io is left out, so running this
again after a release that stopped halfway publishes only what is missing,
and a release with nothing new to publish does nothing. The remaining crates
go to one `cargo publish -p … -p …`, which publishes them in dependency order
and verifies each one built against the others.

Before uploading anything it runs check_standalone_game.py, so crates that
build inside the workspace but not for a game made with `cargo new` are
never published. That check builds freshly resolved third-party code, so the
Release workflow runs it in a job without publishing rights
(`--check-only`), and the publishing job sets RGE_STANDALONE_CHECKED=1 to
skip it. An environment variable rather than a flag: a by-hand rerun of an
older tag runs that tag's publisher, which ignores it.

The Release workflow runs it with a short-lived token from crates.io trusted
publishing (ADR 0102); the first publish of a new crate needs an API token.
"""

import argparse
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

INDEX = "https://index.crates.io"
# Set by the Release workflow's publishing job: the check ran in a job
# without publishing rights.
CHECKED_ENV = "RGE_STANDALONE_CHECKED"
# crates.io asks automated clients to name themselves.
USER_AGENT = "retro-game-engine-release (https://github.com/jefersondaniel/retro-game-engine)"


def publishable_crates():
    """(name, version) of every workspace member that may be published."""
    metadata = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    )
    members = set(metadata["workspace_members"])
    return sorted(
        (package["name"], package["version"])
        for package in metadata["packages"]
        if package["id"] in members and package["publish"] != []
    )


def index_path(name):
    """A crate's file in the crates.io sparse index."""
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def published_versions(name):
    """The versions of `name` on crates.io; empty for a crate not published yet."""
    request = urllib.request.Request(
        f"{INDEX}/{index_path(name)}", headers={"User-Agent": USER_AGENT}
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            lines = response.read().decode().splitlines()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return set()
        raise
    return {json.loads(line)["vers"] for line in lines if line.strip()}


def without_tokens(environment):
    """`environment` without registry tokens, for the standalone check.

    The check builds freshly resolved third-party code, so it gets no token
    from this process. On a workstation that is only part of the answer: any
    build script can read a token `cargo login` saved in Cargo's credentials
    file. The Release workflow runs the check in a job that has no token at
    all.
    """
    return {
        key: value
        for key, value in environment.items()
        if key != "CARGO_REGISTRY_TOKEN"
        and not (key.startswith("CARGO_REGISTRIES_") and key.endswith("_TOKEN"))
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--dry-run", action="store_true", help="package and verify without uploading"
    )
    parser.add_argument(
        "--check-only",
        action="store_true",
        help="when something is pending, only build a standalone game against it",
    )
    parser.add_argument(
        "--names-only", action="store_true", help="only check that crates.io has every name"
    )
    args = parser.parse_args()

    pending, new = [], []
    for name, version in publishable_crates():
        published = published_versions(name)
        if version in published:
            print(f"{name} {version}: already on crates.io")
            continue
        pending.append(name)
        if not published:
            new.append(name)
    if new and new == pending:
        # As the others are there, this version is released, and its commit doesn't publish these.
        print(
            f"Not on crates.io yet: {', '.join(new)}. Nothing is published.\n"
            "The release of this version didn't have them. Don't upload them from here under its\n"
            "number: what they need of the other crates may be newer. Publish them from a branch of\n"
            "that release's tag, or by hand with the next release."
        )
        return 1
    if new:
        # The release's own commit, which gets the tag, and not what was merged after it.
        commit = subprocess.run(
            ["git", "log", "-1", "--format=%H", "--", ".release-please-manifest.json"],
            stdout=subprocess.PIPE,
            text=True,
            check=True,
        ).stdout.strip()
        print(
            f"Not on crates.io yet: {', '.join(new)}. Nothing is published.\n"
            "Trusted publishing needs a crate that exists. By hand, at the release's commit, with a\n"
            "token that may publish new crates and update the others, and only if the check passes:\n"
            f"    git checkout {commit}\n"
            "    python3 scripts/check_standalone_game.py\n"
            f"    cargo publish --locked {' '.join(f'-p {name}' for name in pending)}\n"
            "Then add this repository and release.yml as the trusted publisher of each new\n"
            "crate on crates.io, and run this again."
        )
        return 1
    if args.names_only:
        return 0
    if not pending:
        print("nothing to publish")
        return 0

    # A game outside the workspace must build against these crates first.
    if os.environ.get(CHECKED_ENV) == "1" and not args.check_only:
        print(f"{CHECKED_ENV}=1: the standalone check already ran")
    else:
        check = Path(__file__).resolve().parent / "check_standalone_game.py"
        print("+", "python3", check.name, flush=True)
        checked = subprocess.run([sys.executable, str(check)], env=without_tokens(os.environ))
        if checked.returncode != 0:
            print("a standalone game does not build against these crates; nothing published")
            return 1
    if args.check_only:
        return 0

    command = ["cargo", "publish", "--locked"]
    if args.dry_run:
        command.append("--dry-run")
    for name in pending:
        command += ["-p", name]
    print("+", " ".join(command), flush=True)
    return subprocess.run(command).returncode


if __name__ == "__main__":
    sys.exit(main())
