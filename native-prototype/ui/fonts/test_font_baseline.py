#!/usr/bin/env python3
"""Pure font tests; no product process, window, Cargo, font installation or GUI.

Run with the pinned venv and a NEW directory under native-prototype/.runtime:
  python -B native-prototype/ui/fonts/test_font_baseline.py --work-dir <new-dir> --gdi
All temporary evidence is retained. --gdi uses only process-private memory GDI.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[3]
SPEC = importlib.util.spec_from_file_location("font_baseline", ROOT / "native-prototype/scripts/build-osd-font.py")
build = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build)
WORK: Path
RUN_GDI = False


class FontBaselineTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source, cls.points = build.load_inputs(build.SOURCE, build.CHARSET)
        cls.result = build.FONT.read_bytes()

    def cli(self, label, *args, expected=1, env=None):
        log = WORK / (label + ".log")
        # Direct-to-file handles, no pipe capture and no shell invocation.
        with log.open("xb") as stream:
            run = subprocess.run([sys.executable, "-B", str(build.__file__), *map(str, args)],
                                 stdout=stream, stderr=stream, env=env, check=False)
        self.assertEqual(run.returncode, expected, label)

    def test_01_pinned_output_metadata_and_coverage(self):
        report = build.validate_output(self.result, self.source, self.points)
        self.assertEqual(report["sha256"], build.EXPECTED_OUTPUT_SHA256)
        self.assertEqual(report["cmap"], 911)
        self.assertEqual(report["glyphs"], 1327)
        (WORK / "metadata.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    def test_02_independent_process_reproducibility(self):
        for label, seed, epoch in [("a", "1", "0"), ("b", "987654", "2000000000")]:
            env = dict(os.environ, PYTHONHASHSEED=seed, SOURCE_DATE_EPOCH=epoch, PYTHONDONTWRITEBYTECODE="1", PYTHONUTF8="1")
            self.cli("rebuild-" + label, "--output", WORK / (label + ".ttf"), expected=0, env=env)
        self.assertEqual((WORK / "a.ttf").read_bytes(), (WORK / "b.ttf").read_bytes())
        self.assertEqual((WORK / "a.ttf").read_bytes(), self.result)

    def test_03_check_is_readonly(self):
        before = build.FONT.read_bytes()
        self.cli("check", "--check", expected=0)
        self.assertEqual(build.FONT.read_bytes(), before)

    def test_04_corrupt_source_fails_before_output(self):
        path = WORK / "corrupt-source.ttf"
        path.write_bytes(self.source[:-1] + bytes([self.source[-1] ^ 1]))
        output = WORK / "must-not-exist-source.ttf"
        self.cli("corrupt-source", "--source", path, "--output", output)
        self.assertFalse(output.exists())

    def test_05_missing_source_fails_before_output(self):
        output = WORK / "must-not-exist-missing.ttf"
        self.cli("missing-source", "--source", WORK / "absent.ttf", "--output", output)
        self.assertFalse(output.exists())

    def test_06_changed_charset_fails_before_output(self):
        path = WORK / "changed-charset.json"
        path.write_bytes(build.CHARSET.read_bytes() + b" ")
        output = WORK / "must-not-exist-charset.ttf"
        self.cli("changed-charset", "--charset", path, "--output", output)
        self.assertFalse(output.exists())

    def test_07_corrupt_output_check_fails(self):
        path = WORK / "corrupt-output.ttf"
        bad = self.result[:-1] + bytes([self.result[-1] ^ 1])
        path.write_bytes(bad)
        self.cli("corrupt-output", "--check", "--output", path)
        self.assertEqual(path.read_bytes(), bad)

    def test_08_wrong_tools_fail_closed(self):
        with patch.object(build.fontTools, "__version__", "0.0.0"):
            with self.assertRaisesRegex(ValueError, "fontTools 4.61.1 required"):
                build.check_toolchain()
        with patch.object(build.platform, "python_version", return_value="3.13.0"):
            with self.assertRaisesRegex(ValueError, "CPython 3.12.10 required"):
                build.check_toolchain()

    def test_09_missing_codepoint_never_silently_dropped(self):
        with self.assertRaisesRegex(ValueError, "source missing requested Unicode"):
            build.build_bytes(self.source, self.points + [0x10FFFF])

    def test_10_existing_output_and_source_are_protected(self):
        path = WORK / "protected.ttf"
        sentinel = b"preserve me"
        path.write_bytes(sentinel)
        for permission in [None, "0" * 64]:
            with self.assertRaises(ValueError):
                build.write_output(path, self.result, permission)
            self.assertEqual(path.read_bytes(), sentinel)
        with self.assertRaisesRegex(ValueError, "cannot overwrite verified source"):
            build.write_output(build.SOURCE, self.result, build.SOURCE_SHA256)
        self.assertEqual(build.sha256(build.SOURCE.read_bytes()), build.SOURCE_SHA256)

    def test_11_license_and_attribution_not_discarded(self):
        self.assertEqual(build.sha256(build.LICENSE.read_bytes()), build.LICENSE_SHA256)
        self.assertEqual((build.ASSETS / "OFL-1.1.txt").read_bytes(), build.LICENSE.read_bytes())
        with build.open_font(self.source) as source, build.open_font(self.result) as result:
            self.assertEqual(build.attribution(source), build.attribution(result))
            self.assertIn("Reserved Font Name 'Source'", result["name"].getDebugName(0))
            self.assertEqual(result["name"].getDebugName(7), "Source is a trademark of Adobe in the United States and/or other countries.")

    def test_12_corrupt_license_fails_closed(self):
        path = WORK / "corrupt-license.txt"
        path.write_bytes(build.LICENSE.read_bytes() + b" ")
        with patch.object(build, "LICENSE", path):
            with self.assertRaisesRegex(ValueError, "upstream OFL SHA-256 mismatch"):
                build.load_inputs(build.SOURCE, build.CHARSET)

    def test_13_current_static_source_coverage(self):
        # Diagnostic drift guard, independent from the fixed build input. Include
        # Unicode Zs spaces (notably U+3000), which str.isprintable excludes.
        import unicodedata
        spec = json.loads(build.CHARSET.read_bytes())
        required = set()
        for entry in spec["snapshot_files"]:
            text = (ROOT / entry["path"]).read_text(encoding="utf-8")
            required.update(ord(char) for char in text
                            if char.isprintable() or unicodedata.category(char) == "Zs")
        self.assertFalse(required - set(self.points),
                         "UI/OSD source grew characters; explicitly revise the pinned baseline")

    def test_14_private_memory_gdi_contract(self):
        if not RUN_GDI:
            self.skipTest("pass --gdi on Windows for memory-only GDI verification")
        self.assertEqual(sys.platform, "win32")
        import ctypes as c
        from ctypes import wintypes as w
        gdi = c.WinDLL("gdi32", use_last_error=True)
        signatures = {
            "AddFontMemResourceEx": ([w.LPVOID, w.DWORD, w.LPVOID, c.POINTER(w.DWORD)], w.HANDLE),
            "RemoveFontMemResourceEx": ([w.HANDLE], w.BOOL),
            "CreateCompatibleDC": ([w.HDC], w.HDC),
            "DeleteDC": ([w.HDC], w.BOOL),
            "CreateFontW": ([c.c_int] * 5 + [w.DWORD] * 8 + [w.LPCWSTR], w.HFONT),
            "SelectObject": ([w.HDC, w.HGDIOBJ], w.HGDIOBJ),
            "DeleteObject": ([w.HGDIOBJ], w.BOOL),
            "GetTextFaceW": ([w.HDC, c.c_int, w.LPWSTR], c.c_int),
            "GetGlyphIndicesW": ([w.HDC, w.LPCWSTR, c.c_int, c.POINTER(w.WORD), w.DWORD], w.DWORD),
        }
        for name, (args, result) in signatures.items():
            function = getattr(gdi, name)
            function.argtypes, function.restype = args, result
        buffer = c.create_string_buffer(self.result)
        count = w.DWORD()
        resource = gdi.AddFontMemResourceEx(buffer, len(self.result), None, c.byref(count))
        self.assertTrue(resource)
        dc = font = previous = None
        report = {}
        try:
            self.assertGreater(count.value, 0)
            dc = gdi.CreateCompatibleDC(None)
            self.assertTrue(dc)
            # -15px, Bold, DEFAULT_CHARSET, OUT_TT_ONLY_PRECIS, ClearType.
            font = gdi.CreateFontW(-15, 0, 0, 0, 700, 0, 0, 0, 1, 7, 0, 5, 0, build.FAMILY)
            self.assertTrue(font)
            previous = gdi.SelectObject(dc, font)
            self.assertTrue(previous and previous != c.c_void_p(-1).value)
            face = c.create_unicode_buffer(128)
            self.assertGreater(gdi.GetTextFaceW(dc, len(face), face), 0)
            self.assertEqual(face.value, build.FAMILY)
            text = build.REQUIRED_SAMPLE
            glyphs = (w.WORD * len(text))()
            self.assertNotEqual(gdi.GetGlyphIndicesW(dc, text, len(text), glyphs, 1), 0xFFFFFFFF)
            self.assertFalse(any(index == 0xFFFF for index in glyphs))
            report = {"resource_added": True, "font_count": count.value, "selected_face": face.value,
                      "sample": text, "missing_glyphs": [], "window_created": False,
                      "global_font_installed": False, "scope": "process-private memory DC only"}
        finally:
            if previous and dc:
                self.assertTrue(gdi.SelectObject(dc, previous))
            if font:
                self.assertTrue(gdi.DeleteObject(font))
            if dc:
                self.assertTrue(gdi.DeleteDC(dc))
            self.assertTrue(gdi.RemoveFontMemResourceEx(resource))
        report["resource_removed"] = True
        (WORK / "gdi.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--gdi", action="store_true")
    args = parser.parse_args()
    WORK = args.work_dir.resolve()
    if not WORK.is_relative_to((ROOT / "native-prototype/.runtime").resolve()) or WORK.exists():
        parser.error("--work-dir must be a new path under native-prototype/.runtime")
    WORK.mkdir(parents=True)
    RUN_GDI = args.gdi
    unittest.main(argv=[sys.argv[0]], verbosity=2)
