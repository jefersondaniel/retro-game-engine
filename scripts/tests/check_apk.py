#!/usr/bin/env python3
"""Check an APK that `cargo rge apk` wrote (ADR 0103).

    python3 scripts/tests/check_apk.py APK --lib lib/armeabi-v7a/libclear_color.so \
        --stored assets/ci-check.pak

Reads the final signed APK, as a device would install it:

- every `asset-index.txt` line names a file under the APK's `assets/` with
  that size, and each `--stored` path (relative to the game's content) is
  listed and stored uncompressed, so ranged reads and maps seek (ADR 0048);
- each `--lib` entry is present;
- with `--adaptive-icon`, the launcher has a PNG icon and an adaptive one,
  and the resource table is stored and aligned, or Android 11 refuses the
  APK;
- with ANDROID_HOME set, the newest build-tools' `apksigner verify` accepts
  the signature and `aapt2 dump badging` reads the manifest.

Standard library only, so it runs on any CI runner with Python 3.
"""

import argparse
import os
import re
import struct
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


def data_offset(apk, entry):
    """Where the entry's bytes start: after its local header, name and extra field."""
    apk.fp.seek(entry.header_offset + 26)
    name_length, extra_length = struct.unpack("<HH", apk.fp.read(4))
    return entry.header_offset + 30 + name_length + extra_length


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("apk")
    parser.add_argument("--lib", action="append", default=[], help="an entry such as lib/arm64-v8a/libgame.so")
    parser.add_argument("--stored", action="append", default=[], help="a content path that must be stored")
    parser.add_argument("--adaptive-icon", action="store_true", help="the app has a PNG and an adaptive icon")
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
        names = apk.namelist()
        if args.adaptive_icon:
            table = apk.getinfo("resources.arsc")
            if table.compress_type != zipfile.ZIP_STORED or data_offset(apk, table) % 4:
                failures.append("resources.arsc is compressed or not aligned to 4 bytes")
            # aapt2 adds the platform version to the folder's name.
            for picture in ("ic_launcher.png", "ic_launcher_foreground.png"):
                if not any(re.fullmatch(rf"res/mipmap-xxxhdpi(-v\d+)?/{picture}", name) for name in names):
                    failures.append(f"{picture} is not among the APK's resources")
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

        # `application-icon-<density>:'<file>'`, one line per density. Each names the icon of the
        # newest Android, so an adaptive one hides the PNG of the older versions.
        icons = set(re.findall(r"^application-icon-\d+:'(.*)'$", badging, re.MULTILINE))
        print(f"launcher icons: {sorted(icons)}")
        failures += [f"the icon {icon} is not in the APK" for icon in sorted(icons) if icon not in names]
        if args.adaptive_icon and not any(icon.endswith(".xml") for icon in icons):
            failures.append("the launcher icon is not adaptive")

    if failures:
        sys.exit("\n".join(failures))
    print("ok")


if __name__ == "__main__":
    main()
