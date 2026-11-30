#!/usr/bin/env python3
"""Check an APK that `cargo rge apk` wrote (ADR 0103).

    python3 scripts/tests/check_apk.py APK --lib lib/armeabi-v7a/libclear_color.so \
        --stored assets/ci-check.pak

Reads the final signed APK, as a device would install it:

- every `asset-index.txt` line names a file under the APK's `assets/` with
  that size, and each `--stored` path (relative to the game's content) is
  listed and stored uncompressed, so ranged reads and maps seek (ADR 0048);
- each `--lib` entry is present;
- with ANDROID_HOME set, the newest build-tools' `apksigner verify` accepts
  the signature and `aapt2 dump badging` reads the manifest.

Standard library only, so it runs on any CI runner with Python 3.
"""

import argparse
import os
import re
import subprocess
import sys
import zipfile


def newest_build_tools(sdk):
    folder = os.path.join(sdk, "build-tools")
    names = [name for name in os.listdir(folder) if os.path.isdir(os.path.join(folder, name))]
    if not names:
        sys.exit(f"no build-tools under {folder}")
    key = lambda name: [int(run) for run in re.findall(r"\d+", name)]
    return os.path.join(folder, max(names, key=key))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("apk")
    parser.add_argument("--lib", action="append", default=[], help="an entry such as lib/arm64-v8a/libgame.so")
    parser.add_argument("--stored", action="append", default=[], help="a content path that must be stored")
    args = parser.parse_args()

    failures = []
    with zipfile.ZipFile(args.apk) as apk:
        index = apk.read("assets/asset-index.txt").decode("utf-8")
        listed = {}
        for line in index.splitlines():
            if not line or line.startswith("#"):
                continue
            size, path = line.split(" ", 1)
            listed[path] = int(size)
        for path, size in listed.items():
            try:
                info = apk.getinfo(f"assets/{path}")
            except KeyError:
                failures.append(f"assets/{path} is indexed but not in the APK")
                continue
            if info.file_size != size:
                failures.append(f"assets/{path} is {info.file_size} bytes, indexed as {size}")
        for path in args.stored:
            if path not in listed:
                failures.append(f"{path} is not in asset-index.txt")
                continue
            info = apk.getinfo(f"assets/{path}")
            if info.compress_type != zipfile.ZIP_STORED:
                failures.append(f"assets/{path} is compressed (method {info.compress_type}), not stored")
        for lib in args.lib:
            if lib not in apk.namelist():
                failures.append(f"{lib} is missing")
    print(f"{args.apk}: {len(listed)} indexed assets, stored: {args.stored}, libraries: {args.lib}", flush=True)

    sdk = os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    if sdk:
        tools = newest_build_tools(sdk)
        windows = os.name == "nt"
        apksigner = os.path.join(tools, "apksigner.bat" if windows else "apksigner")
        aapt2 = os.path.join(tools, "aapt2.exe" if windows else "aapt2")
        subprocess.run([apksigner, "verify", "--print-certs", args.apk], check=True)
        badging = subprocess.run(
            [aapt2, "dump", "badging", args.apk], check=True, capture_output=True, text=True
        ).stdout
        print("\n".join(badging.splitlines()[:3]))
        if "minSdkVersion:'22'" not in badging:
            failures.append("the manifest's minSdkVersion is not 22")
        if "launchable-activity: name='android.app.NativeActivity'" not in badging:
            failures.append("the launcher activity is not android.app.NativeActivity")

    if failures:
        sys.exit("\n".join(failures))
    print("ok")


if __name__ == "__main__":
    main()
