#!/usr/bin/env python3
"""Reproducibly complete the OSD font's name table.

Why this exists
---------------
`ui/fonts/nanostat-sans-bold.ttf` is the merged, renamed subset used by the
native Win32 OSD (`AddFontMemResourceEx`) and by the Slint preview.

The merge that produced it preserved only the legacy family/subfamily records
(name ID 1/2) plus the typographic weight records (257/272). Windows GDI
rejects such a file from the process-private memory-font path: the call
returns a NULL handle with `GetLastError() == ERROR_SUCCESS`, i.e. no error at
all, so the failure looks like a silent no-op.

`.runtime/ui-parity/font-gdi-probe-20261125-r2.json` records the discrimination
that isolates the cause:

    original                        -> handle 0,  count 0   (rejected)
    name ID 3/4/6 added             -> handle != 0, count 1   (accepted)
    name ID 6 alone                 -> handle 0,  count 0   (rejected)
    name ID 3/4 alone               -> handle != 0, count 1   (accepted)

So a complete standard name table is what GDI needs. After the fix, a
`CreateFontW` + `GetTextFaceW` probe resolves the requested family
"`NanoStat Sans Native`", which is the name the OSD source asks for.

This script rewrites *only* the `name` table. Glyph outlines, metrics, cmap and
subsets are untouched: every other table keeps its original bytes.

Usage
-----
    python scripts/build-osd-font.py            # rewrite in place
    python scripts/build-osd-font.py --check    # verify, change nothing
"""

from __future__ import annotations

import argparse
import hashlib
import io
import sys
from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[1]
FONT = ROOT / "ui" / "fonts" / "nanostat-sans-bold.ttf"

FAMILY = "NanoStat Sans Native"
STYLE = "Bold"
VERSION = "Version 2.004"
UNIQUE = f"{FAMILY} {STYLE}; 2.004"
FULL = f"{FAMILY} {STYLE}"
POSTSCRIPT = "NanoStatSansNative-Bold"

# Windows Unicode BMP, en-US. ID 1/2/3/4/5/6 are the classic set GDI reads;
# 16/17 are the typographic family/subfamily names modern engines prefer.
RECORDS_WIN = {
    1: FAMILY,
    2: STYLE,
    3: UNIQUE,
    4: FULL,
    5: VERSION,
    6: POSTSCRIPT,
    16: FAMILY,
    17: STYLE,
}
# Macintosh Roman, en. Same names, so the file is valid for both platforms.
RECORDS_MAC = {
    1: FAMILY,
    2: STYLE,
    3: UNIQUE,
    4: FULL,
    5: VERSION,
    6: POSTSCRIPT,
}


def is_complete(font: TTFont) -> bool:
    names = font["name"]
    for name_id, text in RECORDS_WIN.items():
        if names.getDebugName(name_id) != text:
            return False
    return True


def rebuild(source: bytes) -> bytes:
    font = TTFont(io.BytesIO(source), recalcBBoxes=False, recalcTimestamp=False)
    names = font["name"]
    # Drop stale typographic/legacy variants that disagree with the final names,
    # then write one authoritative record per ID for each encoding.
    names.names = [
        rec
        for rec in names.names
        if rec.nameID not in set(RECORDS_WIN) | set(RECORDS_MAC)
    ]
    for name_id, text in RECORDS_WIN.items():
        names.setName(text, name_id, 3, 1, 0x409)
    for name_id, text in RECORDS_MAC.items():
        names.setName(text, name_id, 1, 0, 0)
    names.names.sort(key=lambda rec: (rec.platformID, rec.platEncID, rec.langID, rec.nameID))

    target = io.BytesIO()
    font.save(target, reorderTables=True)
    font.close()
    return target.getvalue()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--check",
        action="store_true",
        help="report whether the on-disk font already carries every standard name",
    )
    args = parser.parse_args()

    original = FONT.read_bytes()
    before = hashlib.sha256(original).hexdigest().upper()

    with TTFont(io.BytesIO(original), recalcBBoxes=False, recalcTimestamp=False) as font:
        glyphs = len(font.getGlyphOrder())
        cmap = len(font.getBestCmap())
        complete = is_complete(font)

    if args.check:
        print(
            f"{FONT.name}: glyphs={glyphs} cmap={cmap} "
            f"standard_names={'complete' if complete else 'INCOMPLETE'} "
            f"sha256={before}"
        )
        return 0 if complete else 1

    if complete:
        print(f"already complete; nothing written (sha256={before})")
        return 0

    updated = rebuild(original)
    after = hashlib.sha256(updated).hexdigest().upper()

    # Verify the rewrite kept the rendering-relevant tables intact before saving.
    with TTFont(io.BytesIO(updated), recalcBBoxes=False, recalcTimestamp=False) as font:
        if len(font.getGlyphOrder()) != glyphs:
            raise SystemExit("refusing to write: glyph count changed")
        if len(font.getBestCmap()) != cmap:
            raise SystemExit("refusing to write: cmap coverage changed")
        if not is_complete(font):
            raise SystemExit("refusing to write: standard names still incomplete")

    FONT.write_bytes(updated)
    print(f"rewrote name table: {len(original)} -> {len(updated)} bytes")
    print(f"  before sha256={before}")
    print(f"  after  sha256={after}")
    print(f"  glyphs={glyphs} cmap={cmap} (unchanged)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
