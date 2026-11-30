#!/usr/bin/env python3
"""Zips the tutorial asset pack into the built docs site.

    python3 scripts/pack_tutorial_assets.py [SITE_DIR]

Writes SITE_DIR/downloads/rge-tutorial-assets.zip (default SITE_DIR:
docs/public) from docs/tutorial-assets/assets/, with `assets/` as the zip's
only top-level folder, so unzipping it in a game's folder gives the paths
the quick start and tutorials load. Run it after `zola build`, which
empties the site folder; check_docs.sh and build_wasm_gallery.sh do.

Entries are sorted and carry a fixed timestamp, so the same files always
make the same archive.
"""

import sys
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PACK = REPO / "docs/tutorial-assets"
ARCHIVE = Path("downloads/rge-tutorial-assets.zip")
# The earliest time a zip entry can carry; any fixed value would do.
TIMESTAMP = (1980, 1, 1, 0, 0, 0)


def main():
    site = Path(sys.argv[1]) if len(sys.argv) > 1 else REPO / "docs/public"
    if not (site / "index.html").is_file():
        raise SystemExit(f"{site} holds no built site; run zola build first")
    files = sorted(path for path in (PACK / "assets").rglob("*") if path.is_file())
    if not files:
        raise SystemExit(f"{PACK / 'assets'} holds no files")
    out = site / ARCHIVE
    out.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        for path in files:
            entry = zipfile.ZipInfo(path.relative_to(PACK).as_posix(), TIMESTAMP)
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.external_attr = 0o644 << 16
            archive.writestr(entry, path.read_bytes())
    print(f"wrote {out} ({len(files)} files)")


if __name__ == "__main__":
    main()
