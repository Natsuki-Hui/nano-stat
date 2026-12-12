#!/usr/bin/env python3
"""Build the pinned NanoStat font baseline, offline and fail-closed.

This is a NEW derivative of the verified upstream VF, not a reconstruction of
our historical TTF. The production OSD still requests a Windows system font.
See docs/FONT-BASELINE.md for provenance, licensing and deliberate limitations.

  python native-prototype/scripts/build-osd-font.py --output fresh.ttf
  python native-prototype/scripts/build-osd-font.py --check

Existing outputs are never silently overwritten. Replacement requires their
current SHA-256 via --replace-sha256 (and a separately preserved backup).
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import platform
import sys
from pathlib import Path

import fontTools
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import OverlapMode, instantiateVariableFont

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "native-prototype/ui/fonts"
VERIFIED = ROOT / "fonts/verified/noto-cjk-Sans2.004"
SOURCE = VERIFIED / "NotoSansSC-VF.ttf"
LICENSE = VERIFIED / "LICENSE"
CHARSET = ASSETS / "charset.json"
FONT = ASSETS / "nanostat-sans-bold.ttf"
PYTHON_VERSION = "3.12.10"
FONTTOOLS_VERSION = "4.61.1"
SOURCE_SHA256 = "d68bafcb48a2707749396aa12bbbd833cb70401f3a9a689fd2902c7e0d295964"
LICENSE_SHA256 = "6a73f9541c2de74158c0e7cf6b0a58ef774f5a780bf191f2d7ec9cc53efe2bf2"
CHARSET_SHA256 = "4215fc5a486d4667ac57b2c04a56aa7982daa1ddc41717d3119b3112222c2f45"
ATTRIBUTION_SHA256 = "8aca4d3c1d1eac2ed98472f0ca4f1e19ef9fabc6d3af9837369251925bdfe220"
EXPECTED_OUTPUT_SHA256 = "a9ae1f7d5ebcc671ff11c7a9415449972d11961005f7a76453e3294b55954c07"
# UTC commit time 2022-01-27T06:59:44Z. Never use the wall clock.
SOURCE_DATE_EPOCH = 1643266784
OPENTYPE_EPOCH_OFFSET = 2082844800
FAMILY = "NanoStat Sans Native"
STYLE = "Bold"
VERSION = "Version 2.004; NanoStat baseline 1"
POSTSCRIPT = "NanoStatSansNative-Bold"
RECORDS = {
    1: FAMILY,
    2: STYLE,
    3: "NanoStat Sans Native Bold; 2.004; baseline 1",
    4: FAMILY + " " + STYLE,
    5: VERSION,
    6: POSTSCRIPT,
    16: FAMILY,
    17: STYLE,
}
# Retain original copyright, trademarks, manufacturer, designers, descriptions,
# URLs and license, verbatim in every original platform/encoding/language.
ATTRIBUTION_IDS = {0, 7, 8, 9, 10, 11, 12, 13, 14}
REQUIRED_SAMPLE = "CPU GPU FPS D3D11 1% Low 61°C 4177 MHz 30W 17.0G/31.8G 内存显存渲染模式帧生成类型集显功耗网络硬盘当前时间运行时长 ↑↓ ℃ × · − ⚠ — …　"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def read_verified(path: Path, expected: str, label: str) -> bytes:
    data = path.read_bytes()
    require(sha256(data) == expected, f"{label} SHA-256 mismatch: {path}")
    return data


def check_toolchain() -> None:
    require(platform.python_implementation() == "CPython", "CPython is required")
    require(platform.python_version() == PYTHON_VERSION,
            f"CPython {PYTHON_VERSION} required, got {platform.python_version()}")
    require(fontTools.__version__ == FONTTOOLS_VERSION,
            f"fontTools {FONTTOOLS_VERSION} required, got {fontTools.__version__}")


def load_inputs(source_path: Path, charset_path: Path) -> tuple[bytes, list[int]]:
    check_toolchain()
    source = read_verified(source_path, SOURCE_SHA256, "source font")
    read_verified(LICENSE, LICENSE_SHA256, "upstream OFL")
    read_verified(ASSETS / "OFL-1.1.txt", LICENSE_SHA256, "distribution OFL")
    read_verified(ASSETS / "ATTRIBUTION.txt", ATTRIBUTION_SHA256, "distribution attribution")
    data = read_verified(charset_path, CHARSET_SHA256, "charset")
    spec = json.loads(data)
    require(spec["schema"] == 1, "unknown charset schema")
    points = [int(value.removeprefix("U+"), 16) for value in spec["codepoints"]]
    require(points == sorted(set(points)) and len(points) == 911, "invalid charset")
    require(set(map(ord, REQUIRED_SAMPLE)) <= set(points), "required sample absent")
    return source, points


def attribution(font: TTFont) -> list[tuple[int, int, int, int, bytes]]:
    return sorted((r.nameID, r.platformID, r.platEncID, r.langID, r.string)
                  for r in font["name"].names if r.nameID in ATTRIBUTION_IDS)


def open_font(data: bytes) -> TTFont:
    return TTFont(io.BytesIO(data), recalcBBoxes=True, recalcTimestamp=False,
                  checkChecksums=2)


def build_bytes(source: bytes, points: list[int]) -> bytes:
    """Pure in-memory transformation. No source files are modified."""
    os.environ["SOURCE_DATE_EPOCH"] = str(SOURCE_DATE_EPOCH)
    with open_font(source) as font:
        # Optional installed uharfbuzz must not change serialized layout tables.
        font.cfg["fontTools.ttLib.tables.otBase:USE_HARFBUZZ_REPACKER"] = False
        original_attribution = attribution(font)
        require(set(points) <= set(font.getBestCmap()), "source missing requested Unicode")
        require([(a.axisTag, a.minValue, a.defaultValue, a.maxValue)
                 for a in font["fvar"].axes] == [("wght", 100.0, 100.0, 900.0)],
                "unexpected variable axes")
        # Subset before instancing to avoid interpolating 31,036 unrelated glyphs.
        options = subset.Options()
        options.set(name_IDs=["*"], name_legacy=True, name_languages=["*"],
                    layout_features=["*"], layout_scripts=["*"],
                    ignore_missing_unicodes=False, ignore_missing_glyphs=False,
                    notdef_glyph=True, notdef_outline=True, recommended_glyphs=True,
                    recalc_timestamp=False, canonical_order=True,
                    harfbuzz_repacker=False, bidi_closure=False)
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(unicodes=points)
        subsetter.subset(font)
        instantiateVariableFont(font, {"wght": 700}, inplace=True, optimize=True,
                                overlap=OverlapMode.KEEP_AND_SET_FLAGS,
                                updateFontNames=False, static=True)
        # STAT and variable instance names belong to the upstream family; a
        # single static face needs neither. No original attribution is removed.
        if "STAT" in font:
            del font["STAT"]
        names = font["name"]
        names.names = [r for r in names.names if r.nameID in ATTRIBUTION_IDS]
        for name_id, text in RECORDS.items():
            names.setName(text, name_id, 3, 1, 0x409)
            names.setName(text, name_id, 1, 0, 0)
        names.names.sort(key=lambda r: (r.platformID, r.platEncID, r.langID, r.nameID))
        font["OS/2"].usWeightClass = 700
        # Bold, not italic/regular; preserve other upstream flags.
        font["OS/2"].fsSelection = (font["OS/2"].fsSelection | (1 << 5)) & ~((1 << 0) | (1 << 6))
        font["head"].macStyle = (font["head"].macStyle | 1) & ~2
        font["head"].created = SOURCE_DATE_EPOCH + OPENTYPE_EPOCH_OFFSET
        font["head"].modified = SOURCE_DATE_EPOCH + OPENTYPE_EPOCH_OFFSET
        font.recalcTimestamp = False
        require(attribution(font) == original_attribution, "attribution changed during build")
        target = io.BytesIO()
        font.save(target, reorderTables=True)
        result = target.getvalue()
    validate_output(result, source, points)
    return result


def validate_output(data: bytes, source: bytes, points: list[int]) -> dict:
    with open_font(source) as upstream, open_font(data) as font:
        cmap = font.getBestCmap()
        require(set(cmap) == set(points), "output cmap differs from pinned charset")
        require(all(font.getGlyphID(glyph) != 0 for glyph in cmap.values()),
                "cmap maps a requested character to .notdef")
        require("glyf" in font and "loca" in font, "output is not a TrueType-outline font")
        require(not ({"fvar", "gvar", "avar", "HVAR", "MVAR", "VVAR"} & set(font.keys())),
                "output still contains variation tables")
        require(attribution(font) == attribution(upstream), "upstream attribution not preserved")
        for name_id, text in RECORDS.items():
            for ids in [(3, 1, 0x409), (1, 0, 0)]:
                record = font["name"].getName(name_id, *ids)
                require(record is not None and record.toUnicode() == text,
                        f"name {name_id}/{ids} is missing or incorrect")
        require(all(r.nameID in ATTRIBUTION_IDS or r.nameID in RECORDS
                    for r in font["name"].names), "unexpected upstream face names remain")
        require(all(not any(word in text.casefold() for word in ("source", "noto", "adobe", "google"))
                    for text in RECORDS.values()), "reserved/upstream name used as derivative identity")
        require(font["OS/2"].usWeightClass == 700, "weight is not Bold 700")
        require(font["head"].macStyle & 3 == 1, "head bold/italic flags incorrect")
        require(font["OS/2"].fsSelection & ((1 << 0) | (1 << 5) | (1 << 6)) == 1 << 5,
                "OS/2 style flags incorrect")
        require(font["head"].created == font["head"].modified == SOURCE_DATE_EPOCH + OPENTYPE_EPOCH_OFFSET,
                "timestamps are not deterministic")
        return {"sha256": sha256(data), "bytes": len(data),
                "glyphs": len(font.getGlyphOrder()), "cmap": len(cmap),
                "family": FAMILY, "style": STYLE, "version": VERSION,
                "weight": font["OS/2"].usWeightClass,
                "source_date_epoch": SOURCE_DATE_EPOCH,
                "head_created": font["head"].created,
                "head_modified": font["head"].modified,
                "attribution_records": len(attribution(font)),
                "required_sample": REQUIRED_SAMPLE, "missing_sample": [],
                "tables": sorted(font.keys()),
                "python": platform.python_version(), "fonttools": fontTools.__version__}


def write_output(path: Path, data: bytes, replace_sha256: str | None) -> None:
    # Never permit the output to alias a build input, even with a supplied hash.
    require(path.suffix.lower() == ".ttf", "output must have a .ttf extension")
    require(not path.is_symlink(), "symlink outputs are forbidden")
    resolved = path.resolve()
    require(not resolved.is_relative_to(VERIFIED.resolve()), "cannot overwrite verified source")
    if path.exists():
        require(path.is_file(), "output is not a regular file")
        require(not any(path.samefile(p) for p in (SOURCE, LICENSE, CHARSET)),
                "output is a hardlink to an input")
        require(replace_sha256 is not None, "output exists; preserve it and supply --replace-sha256")
        require(sha256(path.read_bytes()) == replace_sha256.lower(), "replacement preimage hash mismatch")
        # Explicit caller authorization plus exact preimage check, not an implicit
        # in-place mutation of a source. Backups are documented outside this tool.
        path.write_bytes(data)
    else:
        require(replace_sha256 is None, "replacement requested but output does not exist")
        with path.open("xb") as stream:
            stream.write(data)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="rebuild in memory and byte-compare; no writes")
    parser.add_argument("--source", type=Path, default=SOURCE, help="alternate path, same pinned SHA-256 required")
    parser.add_argument("--charset", type=Path, default=CHARSET, help="alternate path, same pinned SHA-256 required")
    parser.add_argument("--output", type=Path, default=FONT)
    parser.add_argument("--replace-sha256", help="authorize replacement of exactly this output preimage")
    args = parser.parse_args()
    try:
        require(not (args.check and args.replace_sha256), "--check cannot replace files")
        source, points = load_inputs(args.source, args.charset)
        result = build_bytes(source, points)
        require(sha256(result) == EXPECTED_OUTPUT_SHA256, "rebuilt output differs from pinned baseline SHA-256")
        report = validate_output(result, source, points)
        if args.check:
            require(args.output.read_bytes() == result, "on-disk output is not the reproducible baseline")
            report["action"] = "verified-byte-for-byte"
        else:
            require(args.output.resolve() not in {args.source.resolve(), args.charset.resolve()},
                    "output aliases an input")
            if args.output.exists():
                require(not any(args.output.samefile(p) for p in (args.source, args.charset)),
                        "output is a hardlink to an input")
            write_output(args.output, result, args.replace_sha256)
            report["action"] = "written"
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 0
    except (OSError, ValueError, KeyError, AssertionError) as error:
        print(f"font baseline: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
