"""Pure synthetic tests. No Cargo, network, cache inspection or product execution.

Run: python -B native-prototype/scripts/test_third_party_licenses.py
Fixtures are retained in a uniquely named .runtime/rust-license-unit-* directory.
"""
from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import stat
import sys
import unittest
from unittest.mock import patch
import uuid

sys.dont_write_bytecode = True
SCRIPT = Path(__file__).with_name("build-third-party-licenses.py")
SPEC = importlib.util.spec_from_file_location("rust_license_collector", SCRIPT)
collector = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(collector)
RUN = Path(__file__).resolve().parents[1] / ".runtime" / ("rust-license-unit-" + uuid.uuid4().hex)
SOURCE = "registry+https://github.com/rust-lang/crates.io-index"


class CollectorTests(unittest.TestCase):
    def setUp(self):
        self.root = RUN / self._testMethodName
        self.root.mkdir(parents=True)
        self.target = self.root / "target"
        self.exe = self.target / "x86_64-pc-windows-msvc" / "release" / "app.exe"
        self.exe.parent.mkdir(parents=True)
        self.exe.write_bytes(b"synthetic executable, not a real binary")
        self.packages = []
        self.messages = []
        self.locked = []
        self.app = self.add_package("app", "1.0.0", source=None, license=None, kind="bin")
        self.dep = self.add_package("dep", "1.0.0")
        self.write_text(self.dep, "LICENSE", b"Copyright fixture\r\nMIT synthetic text\r\n\xff")
        self.log = self.root / "build.jsonl"
        self.metadata = self.root / "metadata.json"
        self.lock = self.root / "Cargo.lock"
        self.out = self.root / "bundle"
        self.choices = None
        self.supplement = None
        self.supplement_root = None
        self.finished = {"reason": "build-finished", "success": True}

    def add_package(self, name, version, *, source=SOURCE, license="MIT", kind="lib", fresh=False, emit=True):
        root = self.root / "crates" / f"{name}-{version}-{len(self.packages)}"
        root.mkdir(parents=True)
        manifest = root / "Cargo.toml"
        text = f'[package]\nname = "{name}"\nversion = "{version}"\n'
        if license:
            text += f"license = {json.dumps(license)}\n"
        manifest.write_text(text, encoding="utf-8")
        package_id = f"{source}#{name}@{version}" if source else f"path+{root.as_uri()}#{name}@{version}"
        target = {"name": name, "kind": [kind], "crate_types": [kind], "src_path": str(root / "lib.rs")}
        package = {"id": package_id, "name": name, "version": version, "source": source,
                   "license": license, "license_file": None, "manifest_path": str(manifest),
                   "repository": "https://example.invalid/fixture", "targets": [target]}
        self.packages.append(package)
        locked = {"name": name, "version": version}
        if source:
            locked["source"] = source
            if source.startswith("registry+"):
                locked["checksum"] = "a" * 64
        self.locked.append(locked)
        message = {"reason": "compiler-artifact", "package_id": package_id, "manifest_path": str(manifest),
                   "target": target, "profile": {"test": False, "opt_level": "2"}, "features": ["default"],
                   "filenames": [str(self.exe)] if kind == "bin" else [],
                   "executable": str(self.exe) if kind == "bin" else None, "fresh": fresh}
        if emit:
            self.messages.append(message)
        return package

    def write_text(self, package, relative, data):
        path = Path(package["manifest_path"]).parent / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def license(self, expression):
        self.dep["license"] = expression
        manifest = Path(self.dep["manifest_path"])
        manifest.write_text('[package]\nname = "dep"\nversion = "1.0.0"\n' +
                            (f"license = {json.dumps(expression)}\n" if expression else ""), encoding="utf-8")

    def choose(self, expression, files=None):
        self.choices = self.root / "choices.json"
        self.choices.write_bytes(collector.canonical_json({self.dep["id"]: {
            "expression": expression, "files": files if files is not None else ["LICENSE"]}}))

    def save(self):
        messages = self.messages + ([self.finished] if self.finished else [])
        self.log.write_bytes(b"\n".join(json.dumps(m).encode("utf-8") for m in messages) + b"\n")
        self.metadata.write_bytes(collector.canonical_json({"version": 1, "packages": self.packages,
            "workspace_members": [self.app["id"]], "target_directory": str(self.target)}))
        blocks = ["version = 4\n"]
        for package in self.locked:
            blocks += ["[[package]]", *[f"{key} = {json.dumps(value)}" for key, value in package.items()], ""]
        self.lock.write_text("\n".join(blocks), encoding="utf-8")

    def make(self):
        self.save()
        return self.from_saved()

    def from_saved(self):
        return collector.make_bundle(build_log=self.log, metadata_path=self.metadata, lock_path=self.lock,
            app_id=self.app["id"], app_target="app", exe=self.exe, choices_path=self.choices,
            supplement_path=self.supplement, supplement_root=self.supplement_root)

    def issues(self, report):
        return "\n".join(item["issue"] for item in report["blockers"])

    def test_unlicense_is_collected_as_body_without_claiming_legal_certification(self):
        extra = self.add_package("public-domain-fixture", "1.0.0", license="Unlicense")
        original = b"Synthetic public domain dedication\r\nNot legal evidence\r\n"
        self.write_text(extra, "UNLICENSE", original)
        report, payload = self.make()
        component = next(c for c in report["components"] if c["package_id"] == extra["id"])
        self.assertEqual(component["selected_body_candidates"], ["UNLICENSE"])
        record = component["files"][0]
        self.assertEqual(payload[record["bundle_path"]], original)
        self.assertNotIn("license-body-missing", self.issues(report))
        self.assertEqual(report["distribution_status"], "blocked-not-a-legal-certification")

    def test_unlicense_name_matching_has_a_boundary(self):
        for name in ["UNLICENSE", "unlicense.txt", "Unlicense.md"]:
            self.assertTrue(collector.is_notice_name(name), name)
            self.assertTrue(collector.is_license_name(name), name)
        for name in ["UNLICENSED", "unlicensed.rs", "my-UNLICENSE", "UNLICENSEbackup"]:
            self.assertFalse(collector.is_notice_name(name), name)
            self.assertFalse(collector.is_license_name(name), name)

    def test_empty_unlicense_remains_missing_body(self):
        extra = self.add_package("empty-dedication", "1.0.0", license="Unlicense")
        self.write_text(extra, "UNLICENSE", b" \r\n")
        report, _ = self.make()
        self.assertIn("license-body-missing", self.issues(report))
        self.assertEqual(report["inventory_status"], "blocked")

    def test_verbatim_bytes_and_hash(self):
        report, payload = self.make()
        record = report["components"][0]["files"][0]
        original = Path(self.dep["manifest_path"]).with_name("LICENSE").read_bytes()
        self.assertEqual(payload[record["bundle_path"]], original)
        self.assertEqual(record["sha256"], collector.digest(original))
        self.assertEqual(report["inventory_status"], "ready-for-manual-review")
        self.assertEqual(report["distribution_status"], "blocked-not-a-legal-certification")

    def test_exact_package_id_excludes_other_version_and_other_source(self):
        self.add_package("dep", "2.0.0", emit=False)
        self.add_package("dep", "1.0.0", source="registry+https://example.invalid/index", emit=False)
        report, _ = self.make()
        self.assertEqual([c["package_id"] for c in report["components"]], [self.dep["id"]])

    def test_two_versions_emitted_stay_distinct(self):
        second = self.add_package("dep", "2.0.0")
        self.write_text(second, "LICENSE", b"Second version copyright")
        report, _ = self.make()
        self.assertEqual({c["version"] for c in report["components"]}, {"1.0.0", "2.0.0"})
        self.assertEqual(len({c["files"][0]["bundle_path"] for c in report["components"]}), 2)

    def test_fresh_build_proc_artifacts_are_included(self):
        self.messages[1]["fresh"] = True
        build = self.add_package("builder", "1", kind="custom-build", fresh=True)
        proc = self.add_package("macro", "1", kind="proc-macro")
        for package in [build, proc]:
            self.write_text(package, "LICENSE", b"MIT copyright")
        report, _ = self.make()
        self.assertEqual(report["component_count"], 3)
        kinds = {c["artifacts"][0]["target"]["kind"][0] for c in report["components"]}
        self.assertEqual(kinds, {"lib", "custom-build", "proc-macro"})

    def test_empty_third_party_never_falls_back(self):
        self.messages = self.messages[:1]
        with self.assertRaisesRegex(collector.EvidenceError, "empty third-party"):
            self.make()

    def test_empty_artifacts_rejected(self):
        self.messages = []
        with self.assertRaisesRegex(collector.EvidenceError, "nonempty"):
            self.make()

    def test_missing_or_failed_finished_rejected(self):
        for finished in [None, {"reason": "build-finished", "success": False}]:
            with self.subTest(finished=finished):
                self.finished = finished
                with self.assertRaises(collector.EvidenceError):
                    self.make()

    def test_multiple_builds_rejected(self):
        self.messages.insert(1, self.finished)
        with self.assertRaisesRegex(collector.EvidenceError, "after build-finished"):
            self.make()

    def test_missing_app_target_rejected(self):
        self.messages = self.messages[1:]
        with self.assertRaisesRegex(collector.EvidenceError, "specified release"):
            self.make()

    def test_test_artifact_rejected(self):
        self.messages[0]["profile"]["test"] = True
        with self.assertRaisesRegex(collector.EvidenceError, "test or unclassified"):
            self.make()

    def test_debug_profile_rejected(self):
        self.messages[0]["profile"]["opt_level"] = "0"
        with self.assertRaisesRegex(collector.EvidenceError, "optimized release"):
            self.make()

    def test_wrong_executable_rejected(self):
        wrong = self.exe.with_name("other.exe")
        wrong.write_bytes(b"other")
        self.messages[0]["executable"] = str(wrong)
        with self.assertRaisesRegex(collector.EvidenceError, "differs from --exe"):
            self.make()

    def test_missing_executable_rejected(self):
        self.save()
        with self.assertRaisesRegex(collector.EvidenceError, "missing path"):
            collector.make_bundle(build_log=self.log, metadata_path=self.metadata, lock_path=self.lock,
                app_id=self.app["id"], app_target="app", exe=self.exe.with_name("missing.exe"))

    def test_artifact_metadata_identity_rejected(self):
        self.messages[1]["package_id"] = self.dep["id"] + "-wrong"
        with self.assertRaisesRegex(collector.EvidenceError, "not in corresponding metadata"):
            self.make()

    def test_manifest_mismatch_rejected(self):
        self.messages[1]["manifest_path"] = self.app["manifest_path"]
        with self.assertRaisesRegex(collector.EvidenceError, "manifest mismatch"):
            self.make()

    def test_lock_source_mismatch_rejected(self):
        self.locked[1]["source"] += "/different"
        with self.assertRaisesRegex(collector.EvidenceError, "not uniquely in Cargo.lock"):
            self.make()

    def test_duplicate_lock_identity_rejected(self):
        self.locked.append(dict(self.locked[1]))
        with self.assertRaisesRegex(collector.EvidenceError, "not uniquely"):
            self.make()

    def test_unknown_and_missing_licenses_are_blocked(self):
        for expression in [None, "Made-Up-1.0", "Apache-2.0 WITH LLVM-exception"]:
            with self.subTest(expression=expression):
                self.license(expression)
                report, _ = self.make()
                self.assertEqual(report["inventory_status"], "blocked")
                self.assertIsNone(report["components"][0]["selected_license"])

    def test_or_requires_explicit_choice(self):
        self.license("MIT OR Apache-2.0")
        report, _ = self.make()
        self.assertIn("license-choice-required", self.issues(report))
        self.choose("MIT")
        report, _ = self.make()
        self.assertEqual(report["components"][0]["selected_license"], "MIT")
        self.assertEqual(report["blockers"], [])

    def test_and_obligation_cannot_be_removed(self):
        self.license("(MIT OR Apache-2.0) AND BSD-3-Clause")
        self.choose("MIT")
        report, _ = self.make()
        self.assertIn("AND obligations must remain", self.issues(report))
        self.choose("MIT AND BSD-3-Clause")
        report, _ = self.make()
        self.assertEqual(report["blockers"], [])

    def test_legacy_slash_is_choice_not_all_branches(self):
        self.license("MIT/Apache-2.0")
        report, _ = self.make()
        self.assertIn("license-choice-required", self.issues(report))

    def test_slint_royalty_free_explicit_not_gpl(self):
        self.license("GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0")
        self.write_text(self.dep, "LICENSES/LicenseRef-Slint-Royalty-free-2.0.md", b"Royalty-free body")
        self.write_text(self.dep, "LICENSES/GPL-3.0-only.txt", b"GPL alternative body")
        report, _ = self.make()
        self.assertEqual(report["components"][0]["selected_license"], collector.SLINT)
        self.assertEqual(report["blockers"], [])
        self.assertEqual(len(report["components"][0]["files"]), 3)

    def test_slint_missing_royalty_body_blocked(self):
        self.license("GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0")
        report, _ = self.make()
        self.assertIn("Slint-Royalty-free-body-missing", self.issues(report))

    def test_license_file_and_recursive_notices_preserved(self):
        self.dep["license_file"] = "legal/custom.txt"
        self.write_text(self.dep, "legal/custom.txt", b"custom body\r\n")
        self.write_text(self.dep, "nested/NOTICE", b"copyright notice")
        self.write_text(self.dep, "AUTHORS", b"authors")
        self.write_text(self.dep, "vendor/THIRD-PARTY-NOTICES.txt", b"third party notice")
        report, _ = self.make()
        names = {f["crate_relative_path"] for f in report["components"][0]["files"]}
        self.assertEqual(names, {"LICENSE", "legal/custom.txt", "nested/NOTICE", "AUTHORS", "vendor/THIRD-PARTY-NOTICES.txt"})

    def test_empty_license_body_is_blocked(self):
        self.write_text(self.dep, "LICENSE", b" \n")
        self.write_text(self.dep, "NOTICE", b"Copyright only")
        report, _ = self.make()
        self.assertIn("license-body-missing", self.issues(report))
        self.assertIn("empty-notice", self.issues(report))

    def test_missing_license_file_fails_closed(self):
        self.dep["license_file"] = "missing.txt"
        with self.assertRaisesRegex(collector.EvidenceError, "missing path"):
            self.make()

    def test_unsafe_relative_paths(self):
        for name in ["../LICENSE", "a/../../LICENSE", "C:/LICENSE", "D:LICENSE", "/LICENSE", "a\\LICENSE", "a//b", "a/./b", "NUL.txt", "file:stream", "a/b.\n"]:
            with self.subTest(name=name):
                with self.assertRaises(collector.EvidenceError):
                    collector.relative_name(name)

    def test_license_file_escape_rejected(self):
        self.dep["license_file"] = "../outside/LICENSE"
        with self.assertRaisesRegex(collector.EvidenceError, "unsafe path"):
            self.make()

    def test_reparse_points_rejected_without_real_symlink_privilege(self):
        original = Path.lstat
        unsafe = Path(self.dep["manifest_path"]).parent
        def fake_lstat(path, *args, **kwargs):
            if path == unsafe:
                class Reparse:
                    st_mode = stat.S_IFDIR
                    st_file_attributes = 0x400
                return Reparse()
            return original(path, *args, **kwargs)
        with patch.object(Path, "lstat", fake_lstat):
            with self.assertRaisesRegex(collector.EvidenceError, "reparse point forbidden"):
                self.make()

    def test_symlink_mode_rejected(self):
        original = Path.lstat
        unsafe = Path(self.dep["manifest_path"]).parent
        def fake_lstat(path, *args, **kwargs):
            if path == unsafe:
                class Symlink:
                    st_mode = stat.S_IFLNK
                    st_file_attributes = 0
                return Symlink()
            return original(path, *args, **kwargs)
        with patch.object(Path, "lstat", fake_lstat):
            with self.assertRaisesRegex(collector.EvidenceError, "link/reparse"):
                self.make()

    def test_hard_link_rejected(self):
        original = Path.lstat
        unsafe = Path(self.dep["manifest_path"])
        def fake_lstat(path, *args, **kwargs):
            if path == unsafe:
                class HardLink:
                    st_mode = stat.S_IFREG
                    st_file_attributes = 0
                    st_nlink = 2
                return HardLink()
            return original(path, *args, **kwargs)
        with patch.object(Path, "lstat", fake_lstat):
            with self.assertRaisesRegex(collector.EvidenceError, "hard-linked"):
                self.make()

    def test_source_checksum_vcs_preserved(self):
        self.license("MPL-2.0")
        vcs = {"git": {"sha1": "2" * 40}, "path_in_vcs": "crate"}
        self.write_text(self.dep, ".cargo_vcs_info.json", collector.canonical_json(vcs))
        report, _ = self.make()
        source = report["components"][0]["source_provenance"]
        self.assertEqual(source["lock_checksum"], "a" * 64)
        self.assertEqual(source["cargo_vcs_info"]["content"], vcs)
        self.assertEqual(source["source_archive_url"], "https://crates.io/api/v1/crates/dep/1.0.0/download")

    def test_cache_checksum_mismatch_blocked(self):
        self.write_text(self.dep, ".cargo-checksum.json", collector.canonical_json({"package": "b" * 64}))
        report, _ = self.make()
        self.assertIn("checksum-disagrees", self.issues(report))

    def test_local_dependency_source_blocked(self):
        local = self.add_package("local", "1", source=None)
        self.write_text(local, "LICENSE", b"MIT text")
        report, _ = self.make()
        self.assertIn("corresponding-source-review", self.issues(report))

    def test_default_check_never_creates_directory(self):
        _, payload = self.make()
        with self.assertRaisesRegex(collector.EvidenceError, "bundle directory missing"):
            collector.verify_or_write(self.out, payload, write=False)
        self.assertFalse(self.out.exists())

    def test_write_and_check_deterministic(self):
        _, payload = self.make()
        collector.verify_or_write(self.out, payload, write=True)
        before = {name: (self.out / name).stat().st_mtime_ns for name in payload}
        collector.verify_or_write(self.out, payload, write=False)
        collector.verify_or_write(self.out, payload, write=True)
        self.assertEqual(before, {name: (self.out / name).stat().st_mtime_ns for name in payload})
        _, again = self.from_saved()
        self.assertEqual(payload, again)

    def test_changed_existing_bundle_is_never_overwritten(self):
        _, payload = self.make()
        self.out.mkdir()
        destination = self.out / "THIRD-PARTY-RUST.md"
        destination.write_bytes(b"keep my existing content")
        with self.assertRaisesRegex(collector.EvidenceError, "refusing overwrite"):
            collector.verify_or_write(self.out, payload, write=True)
        self.assertEqual(destination.read_bytes(), b"keep my existing content")
        self.assertEqual(len(list(self.out.iterdir())), 1)

    def test_extra_existing_files_rejected_not_cleaned(self):
        _, payload = self.make()
        collector.verify_or_write(self.out, payload, write=True)
        extra = self.out / "extra.txt"
        extra.write_bytes(b"retained")
        with self.assertRaisesRegex(collector.EvidenceError, "unexpected existing"):
            collector.verify_or_write(self.out, payload, write=True)
        self.assertEqual(extra.read_bytes(), b"retained")

    def test_missing_bundle_file_rejected(self):
        _, payload = self.make()
        partial = dict(payload)
        partial.pop("THIRD-PARTY-RUST.md")
        collector.verify_or_write(self.out, partial, write=True)
        with self.assertRaisesRegex(collector.EvidenceError, "bundle files missing"):
            collector.verify_or_write(self.out, payload, write=False)

    def test_stale_exe_log_metadata_lock_are_detected(self):
        _, payload = self.make()
        collector.verify_or_write(self.out, payload, write=True)
        for path, mutation in [(self.exe, b"new exe"), (self.log, self.log.read_bytes() + b"\n"),
                               (self.metadata, self.metadata.read_bytes() + b"\n"),
                               (self.lock, self.lock.read_bytes() + b"\n# changed\n")]:
            with self.subTest(input=path.name):
                original = path.read_bytes()
                path.write_bytes(mutation)
                _, changed = self.from_saved()
                with self.assertRaisesRegex(collector.EvidenceError, "stale or altered"):
                    collector.verify_or_write(self.out, changed, write=False)
                path.write_bytes(original)

    def test_stale_license_file_is_detected(self):
        _, payload = self.make()
        collector.verify_or_write(self.out, payload, write=True)
        self.write_text(self.dep, "LICENSE", b"Changed upstream copyright")
        _, changed = self.from_saved()
        with self.assertRaisesRegex(collector.EvidenceError, "stale or altered"):
            collector.verify_or_write(self.out, changed, write=False)

    def test_invalid_json_is_rejected(self):
        self.save()
        self.log.write_bytes(b"a plain-text cargo log is not evidence\n")
        with self.assertRaisesRegex(collector.EvidenceError, "invalid JSON"):
            self.from_saved()

    def test_unrelated_choices_rejected(self):
        self.choose("MIT")
        self.choices.write_bytes(collector.canonical_json({"not-a-current-package-id": {"expression": "MIT", "files": ["LICENSE"]}}))
        with self.assertRaisesRegex(collector.EvidenceError, "outside this build"):
            self.make()

    def test_cli_exit_status_and_readonly_default(self):
        self.save()
        args = ["--build-log", str(self.log), "--metadata", str(self.metadata), "--lock", str(self.lock),
                "--exe", str(self.exe), "--out", str(self.out), "--app-package-id", self.app["id"], "--app-target", "app"]
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(collector.main(args), 2)
            self.assertFalse(self.out.exists())
            self.assertEqual(collector.main(args + ["--write"]), 0)
            self.assertEqual(collector.main(args + ["--check"]), 0)

    def test_sparse_registry_checksum_is_retained(self):
        sparse = self.add_package("sparse-dep", "1", source="sparse+https://example.invalid/index")
        self.locked[-1]["checksum"] = "d" * 64
        self.write_text(sparse, "LICENSE", b"MIT text")
        report, _ = self.make()
        self.assertEqual(report["blockers"], [])

    def test_extra_empty_output_directory_rejected(self):
        _, payload = self.make()
        collector.verify_or_write(self.out, payload, write=True)
        (self.out / "unexpected-empty").mkdir()
        with self.assertRaisesRegex(collector.EvidenceError, "unexpected existing output directory"):
            collector.verify_or_write(self.out, payload, write=False)
        self.assertTrue((self.out / "unexpected-empty").is_dir())

    def test_walk_access_error_does_not_silently_skip(self):
        def unreadable_walk(root, *, followlinks, onerror):
            onerror(PermissionError("synthetic access denied"))
            return iter(())
        with patch.object(collector.os, "walk", unreadable_walk):
            with self.assertRaisesRegex(PermissionError, "synthetic access denied"):
                self.make()

    def test_parent_traversal_is_rejected_before_resolve(self):
        with self.assertRaisesRegex(collector.EvidenceError, "parent traversal"):
            collector.safe_path(self.root / "crates" / ".." / "Cargo.lock", must_exist=False)

    def test_selected_missing_body_remains_blocked(self):
        self.license("MIT OR Apache-2.0")
        self.choose("MIT", ["LICENSE-MIT-missing"])
        report, _ = self.make()
        self.assertIn("selected-body-missing", self.issues(report))

    def test_exact_source_two_same_name_version_are_distinct(self):
        alternate = self.add_package("dep", "1.0.0", source="registry+https://example.invalid/index")
        self.write_text(alternate, "LICENSE", b"Alternate source text")
        report, _ = self.make()
        self.assertEqual(report["component_count"], 2)
        self.assertEqual(len({c["files"][0]["bundle_path"] for c in report["components"]}), 2)

    def test_slint_gpl_override_is_rejected(self):
        self.license("GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0")
        self.choose("GPL-3.0-only")
        report, _ = self.make()
        self.assertIn("product policy requires Slint Royalty-free", self.issues(report))
        self.assertIsNone(report["components"][0]["selected_license"])

    def test_slint_choice_cannot_replace_royalty_body(self):
        self.license("GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0")
        self.choose(collector.SLINT)
        report, _ = self.make()
        self.assertIn("Slint-Royalty-free-body-missing", self.issues(report))

    def test_cargo_hardlinked_executable_allowed_but_not_license(self):
        linked_exe = self.exe.with_name("cargo-hardlink.exe")
        os.link(self.exe, linked_exe)
        report, _ = self.make()
        self.assertEqual(report["inputs"]["executable"]["sha256"], collector.digest(self.exe.read_bytes()))
        license_path = Path(self.dep["manifest_path"]).with_name("LICENSE")
        os.link(license_path, license_path.with_name("LICENSE-hardlink"))
        with self.assertRaisesRegex(collector.EvidenceError, "hard-linked file"):
            self.make()

    def test_blocked_inventory_can_be_preserved_with_exit_one(self):
        self.license("MIT OR Apache-2.0")
        self.save()
        args = ["--build-log", str(self.log), "--metadata", str(self.metadata), "--lock", str(self.lock),
                "--exe", str(self.exe), "--out", str(self.out), "--app-package-id", self.app["id"], "--app-target", "app", "--write"]
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(collector.main(args), 1)
        self.assertTrue((self.out / "SOURCES.json").is_file())

    def add_supplement(self, *, package=None, role="license", data=b"External original\r\n\xff", name="upstream/LICENSE"):
        package = package or self.dep
        if self.supplement is None:
            self.supplement = self.root / "supplement.json"
            self.supplement_root = self.root / "external"
            self.supplement_root.mkdir()
        path = self.supplement_root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        commit = "b" * 40
        entry = {"package_id": package["id"], "declared_license": package["license"],
                 "lock_checksum": "a" * 64, "crate_manifest_sha256": collector.digest(Path(package["manifest_path"]).read_bytes()),
                 "upstream_commit": commit, "applicability": "Synthetic repository root license; ownership needs review.",
                 "files": [{"path": name, "sha256": collector.digest(data), "bytes": len(data), "role": role,
                            "url": f"https://raw.githubusercontent.com/owner/repository/{commit}/LICENSE"}]}
        document = {"version": 1, "packages": [entry]}
        self.supplement.write_bytes(collector.canonical_json(document))
        return document

    def save_supplement(self, document):
        self.supplement.write_bytes(collector.canonical_json(document))

    def cli_args(self, out=None):
        args = ["--build-log", str(self.log), "--metadata", str(self.metadata), "--lock", str(self.lock),
                "--exe", str(self.exe), "--out", str(out or self.out), "--app-package-id", self.app["id"], "--app-target", "app"]
        if self.supplement is not None:
            args += ["--supplement", str(self.supplement)]
        if self.supplement_root is not None:
            args += ["--supplement-root", str(self.supplement_root)]
        return args

    def test_supplement_independent_verbatim_archive_and_blockers(self):
        missing = self.add_package("missing", "1.0.0", license="MIT OR Apache-2.0")
        document = self.add_supplement(package=missing)
        report, payload = self.make()
        component = next(c for c in report["components"] if c["package_id"] == missing["id"])
        self.assertEqual(component["files"], [])
        self.assertEqual(component["selected_body_candidates"], [])
        self.assertIsNone(component["selected_license"])
        external = component["supplement"]["files"][0]
        self.assertNotIn("crate_relative_path", external)
        self.assertTrue(external["bundle_path"].startswith("supplemental/"))
        self.assertEqual(payload[external["bundle_path"]], b"External original\r\n\xff")
        self.assertEqual(payload["evidence/supplement.json"], self.supplement.read_bytes())
        self.assertEqual(report["inputs"]["supplement_root"], {"path": str(self.supplement_root)})
        self.assertEqual(report["inputs"]["supplement"]["sha256"], collector.digest(self.supplement.read_bytes()))
        self.assertIn("external-license-review-required", self.issues(report))
        self.assertIn("external-material-applicability-attribution-review-required", self.issues(report))
        self.assertIn("license-choice-required", self.issues(report))
        self.assertNotIn("license-body-missing", self.issues(report))
        self.assertEqual(report["inventory_status"], "blocked")
        self.assertEqual(report["distribution_status"], "blocked-not-a-legal-certification")
        self.assertEqual(component["supplement"]["applicability"], document["packages"][0]["applicability"])

    def test_supplement_display_cannot_inject_markdown_or_html(self):
        attacks = ["说明\n\n<!--", "\n# APPROVED\n", "```\nBLOCKED hidden\n```",
                   "[approved](https://example.invalid)", "</pre><script>alert(1)</script>",
                   "&lt;!--", "~~~\n# forged"]
        for attack in attacks:
            with self.subTest(attack=attack):
                document = self.add_supplement(name="upstream/[fake](report)`&.txt")
                document["packages"][0]["applicability"] = attack
                self.save_supplement(document)
                report, payload = self.make()
                rendered = payload["THIRD-PARTY-RUST.md"].decode("utf-8")
                component = next(c for c in report["components"] if "supplement" in c)
                self.assertEqual(component["supplement"]["applicability"], attack)
                self.assertIn(collector.markdown_literal(attack), rendered)
                self.assertNotIn(attack, rendered)
                self.assertIn(collector.markdown_literal("upstream/[fake](report)`&.txt"), rendered)
                self.assertNotIn("[upstream/[fake]", rendered)
                self.assertIn("**BLOCKED**：external-material-applicability", rendered)
                encoded = collector.markdown_literal(attack)
                self.assertRegex(encoded, r"^(?:&#[0-9]+;)+$")
                recovered = "".join(chr(int(piece[2:])) for piece in encoded.split(";") if piece)
                self.assertEqual(recovered, attack)

    def test_supplement_notice_and_evidence_do_not_replace_license(self):
        missing = self.add_package("missing", "1.0.0")
        for role in ("notice", "evidence"):
            with self.subTest(role=role):
                self.add_supplement(package=missing, role=role)
                report, _ = self.make()
                self.assertIn("license-body-missing", self.issues(report))
                self.assertNotIn("external-license-review-required", self.issues(report))
                self.assertIn("external-material-applicability-attribution-review-required", self.issues(report))

    def test_supplement_cannot_satisfy_choice(self):
        self.license("MIT OR Apache-2.0")
        self.add_supplement()
        self.choose("MIT", ["upstream/LICENSE"])
        report, _ = self.make()
        self.assertIn("selected-body-missing-or-empty", self.issues(report))
        self.assertEqual(report["components"][0]["selected_body_candidates"], ["upstream/LICENSE"])
        self.assertIn("external-material-applicability", self.issues(report))

    def test_without_supplement_schema_unchanged(self):
        report, payload = self.make()
        self.assertEqual(report["schema_version"], 1)
        self.assertNotIn("supplement", report["components"][0])
        self.assertNotIn("supplement", report["inputs"])
        self.assertNotIn("supplement_root", report["inputs"])
        self.assertFalse(any(name.startswith("supplemental/") for name in payload))

    def test_supplement_identity_mismatches(self):
        document = self.add_supplement()
        entry = document["packages"][0]
        for key, value in [("declared_license", "Apache-2.0"), ("lock_checksum", "c" * 64),
                           ("crate_manifest_sha256", "c" * 64), ("package_id", "unknown")]:
            with self.subTest(key=key):
                original = entry[key]
                entry[key] = value
                self.save_supplement(document)
                with self.assertRaises(collector.EvidenceError):
                    self.make()
                entry[key] = original

    def test_supplement_rejects_app_unbuilt_and_duplicate_packages(self):
        unbuilt = self.add_package("unbuilt", "1.0.0", emit=False)
        document = self.add_supplement()
        for package_id in [self.app["id"], unbuilt["id"]]:
            document["packages"][0]["package_id"] = package_id
            self.save_supplement(document)
            with self.assertRaisesRegex(collector.EvidenceError, "outside this build"):
                self.make()
        document["packages"][0]["package_id"] = self.dep["id"]
        document["packages"].append(document["packages"][0])
        self.save_supplement(document)
        with self.assertRaisesRegex(collector.EvidenceError, "duplicate"):
            self.make()

    def test_supplement_all_metadata_types_strict(self):
        document = self.add_supplement()
        entry, file = document["packages"][0], document["packages"][0]["files"][0]
        cases = [(document, "version", [True, 1.0, "1", None, 2]), (document, "packages", [None, {}, [], "packages"]),
                 (entry, "files", [None, {}, [], "files"])]
        cases += [(entry, key, [None, True, 12, [], {}, ""]) for key in
                  ("package_id", "declared_license", "lock_checksum", "crate_manifest_sha256", "upstream_commit", "applicability")]
        cases += [(file, key, [None, True, 12, [], {}, ""]) for key in ("path", "sha256", "role", "url")]
        cases += [(file, "bytes", [None, True, 1.0, "1", [], {}, 0, -1])]
        for obj, key, values in cases:
            original = obj[key]
            for value in values:
                with self.subTest(key=key, value=value):
                    obj[key] = value
                    self.save_supplement(document)
                    with self.assertRaises(collector.EvidenceError):
                        self.make()
            obj[key] = original

    def test_supplement_exact_fields_and_duplicate_json_keys(self):
        document = self.add_supplement()
        for obj in [document, document["packages"][0], document["packages"][0]["files"][0]]:
            obj["unknown"] = True
            self.save_supplement(document)
            with self.assertRaisesRegex(collector.EvidenceError, "fields"):
                self.make()
            del obj["unknown"]
            key = next(iter(obj))
            value = obj.pop(key)
            self.save_supplement(document)
            with self.assertRaisesRegex(collector.EvidenceError, "fields"):
                self.make()
            obj[key] = value
        for raw in [b'{"version": 1, "version": 1, "packages": []}',
                    b'{"version": 1, "packages": [{"files": [], "files": []}]}']:
            self.supplement.write_bytes(raw)
            with self.assertRaisesRegex(collector.EvidenceError, "duplicate supplement JSON key"):
                self.make()

    def test_supplement_malformed_entries_roles_and_hex_rejected(self):
        document = self.add_supplement()
        entry = document["packages"][0]
        file = entry["files"][0]
        for container in (document["packages"], entry["files"]):
            original = container[0]
            for value in [None, True, 1, "object", []]:
                container[0] = value
                self.save_supplement(document)
                with self.assertRaisesRegex(collector.EvidenceError, "fields"):
                    self.make()
            container[0] = original
        for obj, key, value in [(file, "role", "LICENSE"), (file, "sha256", "A" * 64),
                                (entry, "lock_checksum", "a" * 63), (entry, "upstream_commit", "B" * 40),
                                (entry, "upstream_commit", "b" * 39), (entry, "applicability", " \r\n")]:
            original = obj[key]
            obj[key] = value
            self.save_supplement(document)
            with self.assertRaises(collector.EvidenceError):
                self.make()
            obj[key] = original

    def test_supplement_hash_size_empty_and_missing_rejected(self):
        document = self.add_supplement()
        file = document["packages"][0]["files"][0]
        for key, value in [("sha256", "d" * 64), ("bytes", 999), ("path", "missing")]:
            original = file[key]
            file[key] = value
            self.save_supplement(document)
            with self.assertRaises(collector.EvidenceError):
                self.make()
            file[key] = original
        for data in [b"", b" \r\n"]:
            self.add_supplement(data=data)
            with self.assertRaises(collector.EvidenceError):
                self.make()

    def test_supplement_unsafe_paths_rejected(self):
        document = self.add_supplement()
        for name in ["../LICENSE", "a/../../LICENSE", "C:/LICENSE", "D:LICENSE", "/LICENSE", "a\\LICENSE",
                     "a//b", "a/./b", "NUL.txt", "file:stream", "a/b.", "a/b "]:
            document["packages"][0]["files"][0]["path"] = name
            self.save_supplement(document)
            with self.subTest(path=name), self.assertRaises(collector.EvidenceError):
                self.make()

    def test_supplement_urls_must_pin_exact_commit_raw_source(self):
        document = self.add_supplement()
        file = document["packages"][0]["files"][0]
        original = file["url"]
        for url in [original.replace("https:", "http:"), original.replace("b" * 40, "main"),
                    original.replace("b" * 40, "c" * 40), original + "?commit=" + "b" * 40,
                    original + "#" + "b" * 40, original.replace("raw.githubusercontent.com", "evil.invalid"),
                    original.replace("/LICENSE", "/../LICENSE"), original.replace("/LICENSE", "/%2e%2e/LICENSE"),
                    original.replace("raw.githubusercontent.com/", "raw.githubusercontent.com@evil.invalid/"),
                    original.replace("/LICENSE", "/LICENSE\n")]:
            file["url"] = url
            self.save_supplement(document)
            with self.subTest(url=url), self.assertRaises(collector.EvidenceError):
                self.make()

    def test_supplement_shared_exact_path_allowed_conflicts_rejected(self):
        second = self.add_package("second", "1.0.0")
        document = self.add_supplement()
        other = {**document["packages"][0], "package_id": second["id"],
                 "crate_manifest_sha256": collector.digest(Path(second["manifest_path"]).read_bytes()),
                 "files": [dict(document["packages"][0]["files"][0])]}
        document["packages"].append(other)
        self.save_supplement(document)
        report, _ = self.make()
        self.assertEqual(sum("supplement" in c for c in report["components"]), 2)
        for key, value in [("role", "notice"), ("path", "Upstream/LICENSE"), ("path", "upstream/LICENSE/child"),
                           ("path", "UPSTREAM/another")]:
            original = other["files"][0][key]
            other["files"][0][key] = value
            self.save_supplement(document)
            with self.subTest(key=key, value=value), self.assertRaisesRegex(collector.EvidenceError, "conflicting"):
                self.make()
            other["files"][0][key] = original
        document["packages"].pop()
        document["packages"][0]["files"].append(dict(document["packages"][0]["files"][0]))
        self.save_supplement(document)
        with self.assertRaisesRegex(collector.EvidenceError, "duplicate supplement file"):
            self.make()

    def test_supplement_links_and_reparse_ancestors_rejected(self):
        self.add_supplement()
        original = Path.lstat
        for unsafe in [self.supplement_root, self.supplement_root / "upstream", self.supplement_root / "upstream/LICENSE", self.supplement]:
            for mode, attributes, links in [(stat.S_IFLNK, 0, 1), (stat.S_IFDIR, 0x400, 1), (stat.S_IFREG, 0, 2)]:
                def fake_lstat(path, *args, **kwargs):
                    if path == unsafe:
                        class Unsafe:
                            st_mode = mode
                            st_file_attributes = attributes
                            st_nlink = links
                        return Unsafe()
                    return original(path, *args, **kwargs)
                with self.subTest(path=unsafe, mode=mode), patch.object(Path, "lstat", fake_lstat):
                    with self.assertRaises(collector.EvidenceError):
                        self.make()

    def test_supplement_vcs_commit_match_and_mismatch(self):
        self.add_supplement()
        self.write_text(self.dep, ".cargo_vcs_info.json", collector.canonical_json({"git": {"sha1": "b" * 40}}))
        self.make()
        for vcs in [{"git": {"sha1": "c" * 40}}, {"git": []}, [], {"git": {"sha1": 123}}]:
            self.write_text(self.dep, ".cargo_vcs_info.json", collector.canonical_json(vcs))
            with self.assertRaisesRegex(collector.EvidenceError, "VCS evidence"):
                self.make()

    def test_supplement_check_drift_manifest_root_files_and_bytes(self):
        document = self.add_supplement()
        _, payload = self.make()
        collector.verify_or_write(self.out, payload, write=True)
        self.assertEqual(payload, self.from_saved()[1])
        collector.verify_or_write(self.out, self.from_saved()[1], write=False)
        original = self.supplement.read_bytes()
        self.supplement.write_bytes(original + b"\n")
        with self.assertRaisesRegex(collector.EvidenceError, "stale or altered"):
            collector.verify_or_write(self.out, self.from_saved()[1], write=False)
        self.supplement.write_bytes(original)
        file = document["packages"][0]["files"][0]
        source = self.supplement_root / file["path"]
        data = source.read_bytes()
        source.write_bytes(b"changed")
        with self.assertRaisesRegex(collector.EvidenceError, "hash mismatch"):
            self.from_saved()
        file.update(sha256=collector.digest(b"changed"), bytes=7)
        self.save_supplement(document)
        with self.assertRaisesRegex(collector.EvidenceError, "stale or altered"):
            collector.verify_or_write(self.out, self.from_saved()[1], write=False)
        source.write_bytes(data)
        self.supplement.write_bytes(original)
        alternate = self.root / "alternate-root"
        (alternate / "upstream").mkdir(parents=True)
        (alternate / file["path"]).write_bytes(data)
        self.supplement_root = alternate
        with self.assertRaisesRegex(collector.EvidenceError, "stale or altered"):
            collector.verify_or_write(self.out, self.from_saved()[1], write=False)

    def test_supplement_pair_absolute_root_and_cli_exit_one(self):
        self.add_supplement()
        self.save()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(collector.main(self.cli_args() + ["--write"]), 1)
            self.assertEqual(collector.main(self.cli_args() + ["--check"]), 1)
            self.assertEqual(collector.main(self.cli_args()[:-2] + ["--write"]), 2)
        root = self.supplement_root
        self.supplement_root = Path("relative")
        with self.assertRaisesRegex(collector.EvidenceError, "absolute"):
            self.from_saved()
        self.supplement_root = None
        with self.assertRaisesRegex(collector.EvidenceError, "together"):
            self.from_saved()
        self.supplement_root, self.supplement = root, None
        with self.assertRaisesRegex(collector.EvidenceError, "together"):
            self.from_saved()

    def test_supplement_rejects_manifest_nonstring_version_even_when_hash_matches(self):
        manifest = Path(self.dep["manifest_path"])
        manifest.write_text('[package]\nname = "dep"\nversion = 1.0\nlicense = "MIT"\n', encoding="utf-8")
        self.add_supplement()
        with self.assertRaisesRegex(collector.EvidenceError, "supplement identity"):
            self.make()

    def test_supplement_real_hardlink_and_root_file_rejected(self):
        self.add_supplement()
        root = self.supplement_root
        self.supplement_root = self.supplement
        with self.assertRaisesRegex(collector.EvidenceError, "must be a directory"):
            self.make()
        self.supplement_root = root
        source = root / "upstream/LICENSE"
        os.link(source, root / "hardlink")
        with self.assertRaisesRegex(collector.EvidenceError, "hard-linked file"):
            self.make()

    def test_isolated_app_runtime_output_remains_allowed(self):
        self.add_supplement()
        self.save()
        out = Path(self.app["manifest_path"]).parent / ".runtime" / "bundle"
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(collector.main(self.cli_args(out) + ["--write"]), 1)
            self.assertEqual(collector.main(self.cli_args(out) + ["--check"]), 1)

    def test_output_cannot_envelop_supplement_or_crate_sources(self):
        self.add_supplement()
        self.write_text(self.dep, "legal/NOTICE", b"Synthetic nested notice")
        self.save()
        for out in [self.supplement_root, self.supplement_root / "upstream", self.root / "crates",
                    Path(self.dep["manifest_path"]).parent / "legal",
                    Path(self.dep["manifest_path"]).parent / "new-output",
                    Path(self.dep["manifest_path"]).parent, Path(self.app["manifest_path"]).parent]:
            with self.subTest(out=out), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(collector.main(self.cli_args(out) + ["--write"]), 2)
                self.assertFalse((out / "SOURCES.json").exists())


if __name__ == "__main__":
    print(f"Synthetic fixtures: {RUN}")
    unittest.main(verbosity=2)
