#!/usr/bin/env python3
"""Collect a Rust build-component upper bound, NOT a binary-link/legal certificate.

Python 3.11+, standard library only. Never builds, downloads, scans fingerprints,
modifies Cargo inputs, or writes NuGet/font/product notices. See
../../docs/RUST-LICENSE-BASELINE.md for capture requirements and CLI examples.
No arguments is an error; with inputs, the default operation is read-only check.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import stat
import sys
import tomllib
from pathlib import Path, PurePosixPath, PureWindowsPath
from urllib.parse import quote

SCHEMA = 1
SLINT = "LicenseRef-Slint-Royalty-free-2.0"
KNOWN = {
    "0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0",
    "CC0-1.0", "ISC", "MIT", "MPL-2.0", "Unicode-3.0", "Unicode-DFS-2016",
    "Unlicense", "Zlib", "GPL-3.0-only", "GPL-3.0-or-later", SLINT,
    "LicenseRef-Slint-Software-3.0",
}
GAPS = [
    "This is the current Cargo invocation's component upper bound, including build/proc-macro/fresh artifacts; not a list of statically linked code.",
    "Cargo JSON is caller-supplied evidence, not authenticated capture. Capture metadata/lock/log/EXE together; an initial snapshot cannot prove they were contemporaneous.",
    "Filename-based collection does not exhaust embedded third-party code, source-header notices, generated/native assets, or obligations in README files.",
    "License declarations and supplied branch choices are not legal certification; copied alternatives do not make all OR branches operative.",
    "Source URLs/checksums/VCS records are provenance leads, not verification of complete corresponding-source availability or an assertion that source is unmodified.",
    "Bridge/NuGet, fonts, icons, other bundled binaries and runtime About/Slint compliance are reviewed separately in the release clearance record.",
]


class EvidenceError(ValueError):
    """Unsafe, incomplete or inconsistent evidence; fail closed."""


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def canonical_json(value: object) -> bytes:
    return (json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n").encode("utf-8")


def safe_path(path: Path, *, must_exist: bool = True, allow_hardlink: bool = False) -> Path:
    """Reject symlinks, junctions/reparse points and hard-linked input files.

    Check lexical ancestors BEFORE resolve; resolving first hides a link. This
    assumes a quiescent trusted local filesystem, not adversarial race immunity.
    """
    if ".." in Path(path).parts:
        raise EvidenceError(f"parent traversal forbidden: {path}")
    path = Path(os.path.abspath(path))
    for node in reversed((path, *path.parents)):
        try:
            info = node.lstat()
        except FileNotFoundError:
            if must_exist:
                raise EvidenceError(f"missing path: {node}")
            continue
        if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400):
            raise EvidenceError(f"link/reparse point forbidden: {node}")
        if stat.S_ISREG(info.st_mode) and info.st_nlink > 1 and not (allow_hardlink and node == path):
            raise EvidenceError(f"hard-linked file forbidden: {node}")
    return path


def read_bytes(path: Path, *, allow_hardlink: bool = False) -> bytes:
    path = safe_path(path, allow_hardlink=allow_hardlink)
    if not path.is_file():
        raise EvidenceError(f"not a regular file: {path}")
    return path.read_bytes()


def relative_name(value: str) -> str:
    """Portable relative names only (including on non-Windows test hosts)."""
    if not isinstance(value, str) or not value or "\\" in value:
        raise EvidenceError(f"invalid relative path: {value!r}")
    posix, win = PurePosixPath(value), PureWindowsPath(value)
    if posix.is_absolute() or win.drive or win.root or "//" in value:
        raise EvidenceError(f"absolute/drive path forbidden: {value!r}")
    for part in value.split("/"):
        if part in ("", ".", "..") or part[-1:] in (".", " ") or re.search(r'[<>:"|?*\x00-\x1f]', part):
            raise EvidenceError(f"unsafe path segment: {value!r}")
        if re.fullmatch(r"(?i)(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(?:\..*)?", part):
            raise EvidenceError(f"reserved path segment: {value!r}")
    return value


def within(root: Path, path: Path, *, allow_hardlink: bool = False) -> Path:
    root, path = safe_path(root), safe_path(path, allow_hardlink=allow_hardlink)
    try:
        path.relative_to(root)
    except ValueError as exc:
        raise EvidenceError(f"path escapes crate/target root: {path}") from exc
    return path


def load_json(data: bytes, label: str) -> object:
    try:
        return json.loads(data.decode("utf-8-sig"))
    except (ValueError, UnicodeError) as exc:
        raise EvidenceError(f"invalid JSON in {label}: {exc}") from exc


def expression_tree(expression: str):
    """Small fail-closed SPDX AND/OR grammar. WITH/custom IDs need review."""
    tokens = re.findall(r"[A-Za-z0-9.+-]+|[()/]", expression)
    if re.sub(r"\s+", "", expression) != "".join(tokens):
        raise EvidenceError(f"unsupported license expression: {expression}")
    tokens = ["OR" if token == "/" else token for token in tokens]
    index = 0

    def atom():
        nonlocal index
        if index >= len(tokens):
            raise EvidenceError("incomplete license expression")
        token = tokens[index]
        index += 1
        if token == "(":
            result = disjunction()
            if index >= len(tokens) or tokens[index] != ")":
                raise EvidenceError("unbalanced license expression")
            index += 1
            return result
        if token in ("AND", "OR", ")") or token not in KNOWN:
            raise EvidenceError(f"unknown/unsupported license token: {token}")
        return token

    def conjunction():
        nonlocal index
        result = atom()
        while index < len(tokens) and tokens[index] == "AND":
            index += 1
            result = ("AND", result, atom())
        return result

    def disjunction():
        nonlocal index
        result = conjunction()
        while index < len(tokens) and tokens[index] == "OR":
            index += 1
            result = ("OR", result, conjunction())
        return result

    tree = disjunction()
    if index != len(tokens):
        raise EvidenceError("unsupported trailing license expression")
    return tree


def branches(tree) -> set[frozenset[str]]:
    if isinstance(tree, str):
        return {frozenset([tree])}
    left, right = branches(tree[1]), branches(tree[2])
    result = left | right if tree[0] == "OR" else {a | b for a in left for b in right}
    if len(result) > 128:
        raise EvidenceError("license expression exceeds branch limit")
    return result


def select_license(expression: str | None, choice: dict | None) -> tuple[str | None, list[str]]:
    if not expression:
        return None, ["missing-license-declaration (license-file alone requires manual review)"]
    try:
        alternatives = branches(expression_tree(expression))
        if choice is not None:
            selected = choice.get("expression")
            if not isinstance(selected, str):
                raise EvidenceError("choice requires expression")
            chosen = branches(expression_tree(selected))
            if len(chosen) != 1 or not chosen.issubset(alternatives):
                raise EvidenceError("choice is not one complete declared branch (AND obligations must remain)")
            if frozenset([SLINT]) in alternatives and chosen != {frozenset([SLINT])}:
                raise EvidenceError("product policy requires Slint Royalty-free; GPL/commercial branch is not operative")
            return selected, []
        if frozenset([SLINT]) in alternatives:
            return SLINT, []
        if len(alternatives) == 1:
            return " AND ".join(sorted(next(iter(alternatives)))), []
        return None, ["license-choice-required: supply exact package_id in --choices; OR alternatives are not all promised"]
    except EvidenceError as exc:
        return None, [str(exc)]


def is_notice_name(name: str) -> bool:
    return bool(re.match(r"(?i)^(licen[cs]es?|unlicense|copying|copyright|notices?|authors)(?:$|[._ -])", name) or
                re.match(r"(?i)^third[._ -]?party[._ -]?(notices?|licen[cs]es?)(?:$|[._ -])", name))


def is_license_name(name: str) -> bool:
    return bool(re.match(r"(?i)^(licen[cs]es?|unlicense|copying)(?:$|[._ -])", name))


def collect_texts(root: Path, license_file: str | None) -> dict[str, bytes]:
    root = safe_path(root)
    selected: dict[str, bytes] = {}
    # Walk only this exact manifest's crate, never siblings or a registry root.
    def traversal_error(error):
        raise error  # os.walk otherwise silently skips inaccessible subdirectories

    for current, directories, files in os.walk(root, followlinks=False, onerror=traversal_error):
        directories.sort()
        files.sort()
        for name in directories + files:
            safe_path(Path(current) / name)
        for name in files:
            path = Path(current) / name
            relative = path.relative_to(root).as_posix()
            in_license_dir = any(is_license_name(part) for part in path.relative_to(root).parts[:-1])
            if is_notice_name(name) or in_license_dir:
                relative_name(relative)
                selected[relative] = read_bytes(within(root, path))
    if license_file is not None:
        relative = relative_name(license_file)
        selected[relative] = read_bytes(within(root, root / relative))
    folded = [name.casefold() for name in selected]
    if len(folded) != len(set(folded)):
        raise EvidenceError(f"case-colliding license paths in {root}")
    return dict(sorted(selected.items()))


def body_candidates(texts: dict[str, bytes], license_file: str | None) -> list[str]:
    return [name for name, content in texts.items() if content.strip() and
            (name == license_file or is_license_name(PurePosixPath(name).name) or
             any(is_license_name(part) for part in PurePosixPath(name).parts[:-1]))]


def binding(path: Path, data: bytes, *, allow_hardlink: bool = False) -> dict:
    return {"path": str(safe_path(path, allow_hardlink=allow_hardlink)), "sha256": digest(data), "bytes": len(data)}


def artifact_inventory(log: bytes, metadata: dict, app_id: str, app_target: str, exe: Path) -> dict[str, list[dict]]:
    packages = {package["id"]: package for package in metadata["packages"]}
    if len(packages) != len(metadata["packages"]):
        raise EvidenceError("duplicate metadata package_id")
    if app_id not in packages or app_id not in metadata.get("workspace_members", []):
        raise EvidenceError("app package_id must identify a metadata workspace member exactly")
    target_root = safe_path(Path(metadata["target_directory"]))
    # Cargo may hard-link release/app.exe to deps/app-<hash>.exe. It is only
    # read/hash-bound, never copied as a license text or followed as a symlink.
    exe = within(target_root, exe, allow_hardlink=True)
    if exe.parent.name != "release":
        raise EvidenceError("app executable must be directly in a release directory under metadata target_directory")
    inventory: dict[str, list[dict]] = {}
    finished = False
    app_seen = False
    for number, raw in enumerate(log.decode("utf-8-sig").splitlines(), 1):
        if not raw.strip():
            continue
        if finished:
            raise EvidenceError("messages after build-finished; concatenate neither builds nor tests")
        message = load_json(raw.encode("utf-8"), f"build log line {number}")
        if not isinstance(message, dict):
            raise EvidenceError(f"build log line {number} is not an object")
        reason = message.get("reason")
        if reason == "build-finished":
            if message.get("success") is not True:
                raise EvidenceError("build-finished was not successful")
            finished = True
            continue
        if reason not in {"compiler-artifact", "compiler-message", "build-script-executed"}:
            raise EvidenceError(f"unsupported build message reason: {reason!r}")
        if reason != "compiler-artifact":
            continue
        package_id = message.get("package_id")
        if package_id not in packages:
            raise EvidenceError(f"artifact package_id not in corresponding metadata: {package_id}")
        package = packages[package_id]
        manifest = safe_path(Path(package["manifest_path"]))
        if safe_path(Path(message["manifest_path"])) != manifest:
            raise EvidenceError(f"artifact/metadata manifest mismatch: {package_id}")
        profile, target = message["profile"], message["target"]
        if profile.get("test") is not False:
            raise EvidenceError(f"test or unclassified artifact in build log: {package_id}")
        kinds = target.get("kind", [])
        if not isinstance(kinds, list) or not kinds or not isinstance(message.get("fresh"), bool):
            raise EvidenceError(f"incomplete artifact identity: {package_id}")
        if not any(t.get("name") == target.get("name") and t.get("kind") == kinds for t in package.get("targets", [])):
            raise EvidenceError(f"artifact target absent from metadata: {package_id}")
        if package_id == app_id and target.get("name") == app_target and kinds == ["bin"]:
            executable = message.get("executable")
            if not executable or safe_path(Path(executable), allow_hardlink=True) != exe:
                raise EvidenceError("app artifact executable differs from --exe")
            if str(profile.get("opt_level", "0")) == "0":
                raise EvidenceError("app artifact must use an optimized release profile")
            if exe not in [safe_path(Path(value), allow_hardlink=True) for value in message.get("filenames", [])]:
                raise EvidenceError("app executable is not an artifact filename")
            app_seen = True
        unit = {key: message.get(key) for key in ("target", "profile", "features", "filenames", "executable", "fresh")}
        inventory.setdefault(package_id, []).append(unit)
    if not finished or not inventory or not app_seen:
        raise EvidenceError("require nonempty artifacts, successful build-finished and specified release non-test app artifact")
    if len(inventory) < 2:
        raise EvidenceError("empty third-party component set; no fallback to Cargo.lock")
    return inventory


def source_record(package: dict, locked: dict, root: Path) -> tuple[dict, list[str]]:
    record = {"source": package.get("source"), "lock_checksum": locked.get("checksum"),
              "repository": package.get("repository"), "manifest_path": str(root / "Cargo.toml")}
    issues = []
    source = package.get("source")
    if source and source.startswith(("registry+", "sparse+")):
        if not re.fullmatch(r"[0-9a-fA-F]{64}", locked.get("checksum", "")):
            issues.append("registry-checksum-missing")
        if source == "registry+https://github.com/rust-lang/crates.io-index":
            name, version = quote(package["name"], safe=""), quote(package["version"], safe="")
            record["source_archive_url"] = f"https://crates.io/api/v1/crates/{name}/{version}/download"
            record["source_archive_note"] = "Cargo.lock checksum identifies the upstream archive; no download or archive/source-tree equivalence verification performed."
    elif source and source.startswith("git+"):
        if not re.search(r"#[0-9a-fA-F]{40}$", source):
            issues.append("git-source-not-pinned-to-full-commit")
    else:
        issues.append("local-or-unknown-source-requires-corresponding-source-review")
    for filename, key in ((".cargo_vcs_info.json", "cargo_vcs_info"), (".cargo-checksum.json", "cargo_checksum")):
        path = safe_path(root / filename, must_exist=False)
        if path.exists():
            data = read_bytes(path)
            value = load_json(data, filename)
            record[key] = {"sha256": digest(data), "content": value}
            if key == "cargo_checksum" and isinstance(value, dict) and value.get("package") != locked.get("checksum"):
                issues.append("cargo-cache-package-checksum-disagrees-with-lock")
    return record, issues


def load_supplement(data: bytes, root: Path, package_ids: set[str]) -> tuple[dict, dict[str, bytes]]:
    """Strict, local-only review evidence. Never a source of crate body choices."""
    def unique_object(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise EvidenceError(f"duplicate supplement JSON key: {key}")
            result[key] = value
        return result

    def fields(value, expected, label):
        if not isinstance(value, dict) or set(value) != set(expected.split()):
            raise EvidenceError(f"invalid supplement {label} fields")

    def text(value, label):
        if not isinstance(value, str) or not value.strip():
            raise EvidenceError(f"supplement {label} must be a nonempty string")

    def hex_text(value, size, label):
        if not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{" + str(size) + "}", value):
            raise EvidenceError(f"supplement {label} must be {size} lowercase hex characters")

    try:
        document = json.loads(data.decode("utf-8-sig"), object_pairs_hook=unique_object)
    except (ValueError, UnicodeError) as exc:
        raise EvidenceError(f"invalid supplement JSON: {exc}") from exc
    fields(document, "version packages", "manifest")
    if type(document["version"]) is not int or document["version"] != 1:
        raise EvidenceError("supplement version must be integer 1")
    if not isinstance(document["packages"], list) or not document["packages"]:
        raise EvidenceError("supplement packages must be a nonempty array")
    entries, payloads, shared, nodes = {}, {}, {}, {}
    for entry in document["packages"]:
        fields(entry, "package_id declared_license lock_checksum crate_manifest_sha256 upstream_commit applicability files", "package")
        for key in ("package_id", "declared_license", "applicability"):
            text(entry[key], key)
        for key, size in (("lock_checksum", 64), ("crate_manifest_sha256", 64), ("upstream_commit", 40)):
            hex_text(entry[key], size, key)
        package_id = entry["package_id"]
        if package_id not in package_ids or package_id in entries:
            raise EvidenceError(f"unknown or duplicate supplement package_id outside this build: {package_id}")
        if not isinstance(entry["files"], list) or not entry["files"]:
            raise EvidenceError("supplement files must be a nonempty array")
        seen, files = set(), []
        for file in entry["files"]:
            fields(file, "path sha256 bytes role url", "file")
            name = relative_name(file["path"])
            if name.casefold() in seen:
                raise EvidenceError(f"duplicate supplement file path: {name}")
            seen.add(name.casefold())
            hex_text(file["sha256"], 64, "sha256")
            if type(file["bytes"]) is not int or file["bytes"] <= 0:
                raise EvidenceError("supplement bytes must be a positive integer")
            if not isinstance(file["role"], str) or file["role"] not in {"license", "notice", "evidence"}:
                raise EvidenceError("supplement role must be license, notice or evidence")
            text(file["url"], "url")
            # A deliberately small raw-URL allowlist, not arbitrary URLs containing
            # a commit-shaped substring in their query or mutable branch path.
            url = re.fullmatch(r"https://raw\.githubusercontent\.com/([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+)/([0-9a-f]{40})/([A-Za-z0-9_./-]+)", file["url"])
            if not url or url[3] != entry["upstream_commit"]:
                raise EvidenceError("supplement url must be a fixed-commit HTTPS raw GitHub URL matching upstream_commit")
            relative_name("/".join(url.group(i) for i in (1, 2, 4)))
            # Check every prefix too: A/x and a/y collide on portable filesystems.
            parts = name.split("/")
            for index in range(1, len(parts) + 1):
                prefix = "/".join(parts[:index])
                node = (prefix, "file" if index == len(parts) else "directory")
                if prefix.casefold() in nodes and nodes[prefix.casefold()] != node:
                    raise EvidenceError(f"conflicting supplement path: {name}")
                nodes[prefix.casefold()] = node
            if name in shared and shared[name] != file:
                raise EvidenceError(f"conflicting supplement file metadata: {name}")
            shared[name] = file
            content = read_bytes(within(root, root / name))
            if not content.strip() or len(content) != file["bytes"] or digest(content) != file["sha256"]:
                raise EvidenceError(f"supplement empty file, bytes or hash mismatch: {name}")
            destination = f"supplemental/{digest(package_id.encode('utf-8'))}/{name}"
            payloads[destination] = content
            files.append({**file, "bundle_path": destination})
        entries[package_id] = {**entry, "files": files}
    return entries, payloads


def load_decisions(data: bytes, *, package_ids: set[str], supplements: dict) -> dict:
    """Load explicit owner-delegated decisions for packages whose agreed texts are supplemental.

    A decision never turns supplemental material into crate originals. It records a named
    election/review that is only accepted when the exact build package, declared expression,
    and fixed-commit supplemental files all match.
    """
    parsed = load_json(data, "decisions")
    if not isinstance(parsed, dict) or parsed.get("schema") != "nano-stat/rust-license-decisions/v1":
        raise EvidenceError("decisions must use schema nano-stat/rust-license-decisions/v1")
    def require_string(value, field):
        if not isinstance(value, str) or not value.strip():
            raise EvidenceError(f"decisions missing or invalid {field}")
        return value
    for field in ("recorded_on", "authority", "scope"):
        require_string(parsed.get(field), field)
    packages = parsed.get("packages")
    if not isinstance(packages, dict) or not packages:
        raise EvidenceError("decisions requires a nonempty packages mapping")
    if set(packages) - package_ids:
        raise EvidenceError("decisions contains package_id outside this build's third-party set")
    result = {}
    for package_id, item in packages.items():
        supplement = supplements.get(package_id)
        if supplement is None:
            raise EvidenceError(f"decisions entry has no supplemental material: {package_id}")
        if not isinstance(item, dict) or set(item) != {"expression", "body_files", "review"}:
            raise EvidenceError(f"decision entry must contain exactly expression, body_files, review: {package_id}")
        require_string(item["expression"], "decision expression")
        require_string(item["review"], "decision review")
        body_files = item["body_files"]
        if not isinstance(body_files, list) or not body_files:
            raise EvidenceError(f"decision body_files must be a nonempty list: {package_id}")
        license_paths = {file["path"] for file in supplement["files"] if file["role"] == "license"}
        normalized = []
        for value in body_files:
            name = relative_name(value)
            if name not in license_paths:
                raise EvidenceError(f"decision body file is not a supplemental license file: {package_id}: {name}")
            normalized.append(name)
        if len(normalized) != len(set(normalized)):
            raise EvidenceError(f"duplicate decision body file: {package_id}")
        result[package_id] = {
            "recorded_on": parsed["recorded_on"],
            "authority": parsed["authority"],
            "scope": parsed["scope"],
            "expression": item["expression"],
            "body_files": normalized,
            "review": item["review"],
        }
    return result


def make_bundle(*, build_log: Path, metadata_path: Path, lock_path: Path, app_id: str,
                app_target: str, exe: Path, choices_path: Path | None = None,
                supplement_path: Path | None = None, supplement_root: Path | None = None,
                decisions_path: Path | None = None) -> tuple[dict, dict[str, bytes]]:
    if (supplement_path is None) != (supplement_root is None):
        raise EvidenceError("--supplement and --supplement-root must be supplied together")
    if supplement_root is not None:
        if not supplement_root.is_absolute():
            raise EvidenceError("--supplement-root must be absolute")
        supplement_root = safe_path(supplement_root)
        if not supplement_root.is_dir():
            raise EvidenceError("--supplement-root must be a directory")
    inputs = {"build_log": (build_log, read_bytes(build_log)), "metadata": (metadata_path, read_bytes(metadata_path)),
              "cargo_lock": (lock_path, read_bytes(lock_path)), "executable": (exe, read_bytes(exe, allow_hardlink=True))}
    metadata = load_json(inputs["metadata"][1], "metadata")
    if not isinstance(metadata, dict) or metadata.get("version") != 1:
        raise EvidenceError("cargo metadata format-version 1 required")
    try:
        lock = tomllib.loads(inputs["cargo_lock"][1].decode("utf-8-sig"))
    except (ValueError, UnicodeError) as exc:
        raise EvidenceError(f"invalid Cargo.lock: {exc}") from exc
    inventory = artifact_inventory(inputs["build_log"][1], metadata, app_id, app_target, exe)
    packages = {package["id"]: package for package in metadata["packages"]}
    choices = {}
    if choices_path:
        inputs["choices"] = (choices_path, read_bytes(choices_path))
        choices = load_json(inputs["choices"][1], "choices")
        if not isinstance(choices, dict) or any(not isinstance(v, dict) for v in choices.values()):
            raise EvidenceError("choices must map exact package_id to {expression, files}")
        if set(choices) - (set(inventory) - {app_id}):
            raise EvidenceError("choices contains package_id outside this build's third-party set")
    payloads = {"evidence/build.jsonl": inputs["build_log"][1], "evidence/metadata.json": inputs["metadata"][1],
                "evidence/Cargo.lock": inputs["cargo_lock"][1]}
    if choices_path:
        payloads["evidence/choices.json"] = inputs["choices"][1]
    supplements = {}
    if supplement_path is not None:
        inputs["supplement"] = (supplement_path, read_bytes(supplement_path))
        supplements, external_payloads = load_supplement(inputs["supplement"][1], supplement_root, set(inventory) - {app_id})
        payloads["evidence/supplement.json"] = inputs["supplement"][1]
        payloads.update(external_payloads)
    decisions = {}
    if decisions_path is not None:
        inputs["decisions"] = (decisions_path, read_bytes(decisions_path))
        decisions = load_decisions(inputs["decisions"][1], package_ids=set(inventory) - {app_id}, supplements=supplements)
        payloads["evidence/decisions.json"] = inputs["decisions"][1]
    components = []
    blockers = []
    for package_id in sorted(inventory):
        package = packages[package_id]
        matching = [p for p in lock.get("package", []) if
                    (p.get("name"), p.get("version"), p.get("source")) ==
                    (package["name"], package["version"], package.get("source"))]
        if len(matching) != 1:
            raise EvidenceError(f"package identity not uniquely in Cargo.lock (name/version/source): {package_id}")
        manifest_path = safe_path(Path(package["manifest_path"]))
        manifest_bytes = read_bytes(manifest_path)
        manifest = tomllib.loads(manifest_bytes.decode("utf-8-sig")).get("package", {})
        if manifest.get("name") != package["name"] or (isinstance(manifest.get("version"), str) and manifest["version"] != package["version"]):
            raise EvidenceError(f"metadata/current manifest identity mismatch: {package_id}")
        if package_id == app_id:
            app_manifest = binding(manifest_path, manifest_bytes)
            continue  # exact explicit self package, never name-based third-party exclusion
        root = manifest_path.parent
        declared = package.get("license")
        if isinstance(manifest.get("license"), str) and manifest["license"] != declared:
            raise EvidenceError(f"metadata/current manifest license mismatch: {package_id}")
        license_file = package.get("license_file")
        if isinstance(manifest.get("license-file"), str) and manifest["license-file"] != license_file:
            raise EvidenceError(f"metadata/current manifest license-file mismatch: {package_id}")
        if license_file is not None:
            # Cargo metadata license_file is relative to manifest directory.
            license_file = relative_name(license_file)
        choice = choices.get(package_id)
        decision = decisions.get(package_id)
        if decision is not None and choice is not None:
            raise EvidenceError(f"package has both choices and decision entries: {package_id}")
        selection, issues = select_license(declared, {"expression": decision["expression"]} if decision else choice)
        if decision is not None and issues:
            raise EvidenceError(f"decision expression is not one complete declared branch: {package_id}: {issues[0]}")
        texts = collect_texts(root, license_file)
        candidates = body_candidates(texts, license_file)
        supplement = supplements.get(package_id)
        if supplement is not None and decision is None:
            if (manifest.get("version") != package["version"] or
                    supplement["declared_license"] != declared or supplement["declared_license"] != manifest.get("license") or
                    supplement["lock_checksum"] != matching[0].get("checksum") or
                    supplement["crate_manifest_sha256"] != digest(manifest_bytes)):
                raise EvidenceError(f"supplement identity/license/checksum/manifest mismatch: {package_id}")
            issues.append("external-material-applicability-attribution-review-required: scope, ownership and completeness remain manual review")
        if decision is not None:
            supplement = supplements[package_id]
            if (manifest.get("version") != package["version"] or
                    supplement["declared_license"] != declared or supplement["declared_license"] != manifest.get("license") or
                    supplement["lock_checksum"] != matching[0].get("checksum") or
                    supplement["crate_manifest_sha256"] != digest(manifest_bytes)):
                raise EvidenceError(f"supplement identity/license/checksum/manifest mismatch: {package_id}")
        if not candidates and decision is None:
            if supplement is not None and any(file["role"] == "license" for file in supplement["files"]):
                issues.append("external-license-review-required: external body is not a crate original or an approved choice")
            else:
                issues.append("license-body-missing: only notices/authors or no candidate body found")
        selected_files = []
        if decision is not None:
            selected_files = decision["body_files"]
        elif choice:
            selected_files = choice.get("files", [])
            if not isinstance(selected_files, list) or not selected_files:
                issues.append("choice-needs-explicit-body-files")
                selected_files = []
            for filename in selected_files:
                relative_name(filename)
                if filename not in candidates:
                    issues.append(f"selected-body-missing-or-empty: {filename}")
        elif selection:
            selected_files = candidates
        if selection == SLINT:
            royalty_files = [name for name in candidates if PurePosixPath(name).name == SLINT + ".md"]
            if not royalty_files or (choice and not set(royalty_files).intersection(selected_files)):
                issues.append("Slint-Royalty-free-body-missing")
            if not choice:
                selected_files = royalty_files
        for filename, data in texts.items():
            if not data.strip():
                issues.append(f"empty-notice-or-license-file: {filename}")
        source, source_issues = source_record(package, matching[0], root)
        if supplement is not None and "cargo_vcs_info" in source:
            vcs = source["cargo_vcs_info"]["content"]
            if (not isinstance(vcs, dict) or not isinstance(vcs.get("git"), dict) or
                    vcs["git"].get("sha1") != supplement["upstream_commit"]):
                raise EvidenceError(f"supplement upstream_commit differs from crate VCS evidence: {package_id}")
        issues.extend(source_issues)
        key = digest(package_id.encode("utf-8"))
        files = []
        for filename, data in texts.items():
            destination = f"components/{key}/{filename}"
            payloads[destination] = data
            files.append({"crate_relative_path": filename, "bundle_path": destination,
                          "sha256": digest(data), "bytes": len(data)})
        component = {"package_id": package_id, "name": package["name"], "version": package["version"],
                     "declared_license": declared, "selected_license": selection,
                     "selected_body_candidates": selected_files, "license_file": license_file,
                     "manifest": binding(manifest_path, manifest_bytes), "source_provenance": source,
                     "artifacts": inventory[package_id], "files": files, "blockers": sorted(set(issues))}
        if supplement is not None:
            component["supplement"] = supplement
        if decision is not None:
            component["review_decision"] = decision
        components.append(component)
        blockers.extend({"package_id": package_id, "issue": issue} for issue in component["blockers"])
    report = {"schema_version": SCHEMA, "scope": "current-build-component-upper-bound-including-build-and-proc-macro",
              "inventory_status": "blocked" if blockers else "ready-for-manual-review",
              "distribution_status": "blocked-not-a-legal-certification", "known_gaps": GAPS,
              "inputs": {name: binding(path, data, allow_hardlink=(name == "executable")) for name, (path, data) in inputs.items()},
              "collector_sha256": digest(read_bytes(Path(__file__))),
              "app": {"package_id": app_id, "target": app_target, "manifest": app_manifest, "artifacts": inventory[app_id]},
              "component_count": len(components), "components": components, "blockers": blockers}
    if supplement_root is not None:
        report["inputs"]["supplement_root"] = {"path": str(supplement_root)}
    payloads["THIRD-PARTY-RUST.md"] = render_markdown(report)
    report["bundle_files"] = {name: {"sha256": digest(data), "bytes": len(data)} for name, data in sorted(payloads.items())}
    payloads["SOURCES.json"] = canonical_json(report)
    return report, payloads


def markdown_literal(value: str) -> str:
    """Encode untrusted display text as character references, never markup.

    References are decoded as text by CommonMark, not reparsed as syntax.
    Encode newlines too so the value cannot terminate a list or HTML block.
    The original value remains unchanged in the JSON evidence.
    """
    return "".join(f"&#{ord(character)};" for character in value)


def render_markdown(report: dict) -> bytes:
    status_line = ("**不是实际静态链接清单，不是法律认证；完整分发仍 blocked。**" if report["blockers"] else
                   "**不是实际静态链接清单，不是法律认证；已按记录在案的审阅决定选定许可；发行时须保留本报告及全部随附正文与来源证据。**")
    lines = ["# Rust 构建组件许可证据", "", status_line, "",
             f"收集状态：`{report['inventory_status']}`；第三方构建组件上界：{report['component_count']}。",
             "包含本轮 build/proc-macro 与 fresh=true 缓存命中；不扫描历史 fingerprint，也不退回全锁。", "",
             "逐文件 SHA-256、完整 package_id、artifact、source/checksum/VCS 与输入证据见 [SOURCES.json](SOURCES.json)。",
             "所有正文逐字节复制；保留 OR 备选正文不表示产品同时采用所有分支。Slint 明确选择 Royalty-free 2.0。", "",
             "## 已知边界", "", *[f"- {gap}" for gap in report["known_gaps"]], "", "## 组件", ""]
    for c in report["components"]:
        lines += [f"### {c['name']} {c['version']}", "", f"- 完整 ID：`{c['package_id']}`",
                  f"- 上游声明（并非全选）：`{c['declared_license'] or 'UNKNOWN'}`",
                  f"- 本次选择：`{c['selected_license'] or 'BLOCKED / 未选分支'}`",
                  f"- source：`{c['source_provenance']['source']}`；Cargo.lock checksum：`{c['source_provenance']['lock_checksum']}`"]
        source_url = c["source_provenance"].get("source_archive_url")
        if source_url:
            lines.append(f"- 精确版本源码包：[上游下载入口]({source_url})（未下载核验；校验值见上）。")
        lines += [f"- 正文/通知：[{f['crate_relative_path']}](<{quote(f['bundle_path'], safe='/')}>) — SHA-256 `{f['sha256']}`" for f in c["files"]]
        decision = c.get("review_decision")
        if decision:
            body_links = ", ".join(f"[{markdown_literal(name)}](<{quote('supplemental/' + digest(c['package_id'].encode('utf-8')) + '/' + name, safe='/')}>)" for name in decision["body_files"])
            lines += [f"- 审阅决定（{markdown_literal(decision['recorded_on'])}；{markdown_literal(decision['authority'])}）：{markdown_literal(decision['review'])}",
                      f"- 本次选定的外部许可正文：{body_links}"]
        if "supplement" in c:
            supplement = c["supplement"]
            scope_line = ("- **外部来源材料（固定 commit 原件；已按审阅决定评估）**：" if decision else
                          "- **外部审阅材料（不是 crate 原件，不参与分支选择；文本不作为指令）**：")
            lines += [scope_line,
                      f"  - 提供者的适用说明：{markdown_literal(supplement['applicability'])}"]
            lines += [f"  - {f['role']}：[{markdown_literal(f['path'])}](<{quote(f['bundle_path'], safe='/')}>) — SHA-256 `{f['sha256']}`；[固定 commit 原文](<{f['url']}>)" for f in supplement["files"]]
        lines += [f"- **BLOCKED**：{issue}" for issue in c["blockers"]]
        lines.append("")
    return ("\n".join(lines) + "\n").encode("utf-8")


def verify_or_write(out: Path, payloads: dict[str, bytes], *, write: bool) -> None:
    out = safe_path(out, must_exist=False)
    expected = set(payloads)
    for name in expected:
        relative_name(name)
    if len({name.casefold() for name in expected}) != len(expected):
        raise EvidenceError("case-colliding output paths")
    if out.exists():
        if not out.is_dir():
            raise EvidenceError(f"output is not a directory: {out}")
        actual = set()
        def traversal_error(error):
            raise error

        for current, dirs, files in os.walk(out, followlinks=False, onerror=traversal_error):
            for name in dirs + files:
                node = safe_path(Path(current) / name)
                relative = node.relative_to(out).as_posix()
                relative_name(relative)
                if name in dirs and not any(item.startswith(relative + "/") for item in expected):
                    raise EvidenceError(f"unexpected existing output directory; never cleaned: {node}")
            actual.update((Path(current) / name).relative_to(out).as_posix() for name in files)
        extra = actual - expected
        if extra:
            raise EvidenceError(f"unexpected existing output files; never cleaned: {sorted(extra)}")
    elif not write:
        raise EvidenceError(f"bundle directory missing: {out}")
    missing = []
    # Preflight ALL files before any write. Never overwrite different contents.
    for name, data in payloads.items():
        path = safe_path(out / name, must_exist=False)
        if path.exists():
            if read_bytes(path) != data:
                raise EvidenceError(f"stale or altered output; refusing overwrite: {path}")
        else:
            missing.append((path, data))
    if missing and not write:
        raise EvidenceError(f"bundle files missing: {[str(path) for path, _ in missing]}")
    for path, data in missing:
        safe_path(path.parent, must_exist=False).mkdir(parents=True, exist_ok=True)
        safe_path(path, must_exist=False)
        with path.open("xb") as stream:
            stream.write(data)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("build-log", "metadata", "lock", "exe", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--app-package-id", required=True, help="Exact metadata packages[].id; never a crate name")
    parser.add_argument("--app-target", required=True, help="Exact executable target.name")
    parser.add_argument("--choices", type=Path, help="Exact package_id -> {expression, files:[crate-relative body paths]}")
    parser.add_argument("--supplement", type=Path, help="Strict version-1 external review manifest; never crate originals or choices")
    parser.add_argument("--supplement-root", type=Path, help="Absolute root for supplement file paths; requires --supplement")
    parser.add_argument("--decisions", type=Path, help="Strict owner review decisions for packages whose agreed license body is supplemental")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true", help="Read-only; default")
    mode.add_argument("--write", action="store_true", help="Write an explicitly named isolated bundle, never overwrite differing bytes")
    args = parser.parse_args(argv)
    try:
        out = safe_path(args.out, must_exist=False)
        protected = Path(__file__).absolute().parents[1] / "licenses"
        if out == protected:
            raise EvidenceError("--out must be a new isolated bundle directory, never the top-level licenses directory")
        input_paths = [args.build_log, args.metadata, args.lock, args.exe]
        if args.choices:
            input_paths.append(args.choices)
        if args.supplement is not None:
            input_paths.append(args.supplement)
        if args.supplement_root is not None:
            input_paths.append(args.supplement_root)
        if args.decisions is not None:
            if args.supplement is None:
                raise EvidenceError("--decisions requires --supplement and --supplement-root")
            input_paths.append(args.decisions)
        for input_path in input_paths:
            if safe_path(input_path, allow_hardlink=(input_path == args.exe)).is_relative_to(out):
                raise EvidenceError("bundle directory must not contain its source evidence inputs")
        report, payloads = make_bundle(build_log=args.build_log, metadata_path=args.metadata, lock_path=args.lock,
                                      app_id=args.app_package_id, app_target=args.app_target, exe=args.exe, choices_path=args.choices,
                                      supplement_path=args.supplement, supplement_root=args.supplement_root,
                                      decisions_path=args.decisions)
        # All crate trees are sources too, including the app, not only CLI files.
        # Perform this check before any write so output cannot envelop a source.
        for component in [report["app"], *report["components"]]:
            crate_root = Path(component["manifest"]["path"]).parent
            if crate_root.is_relative_to(out):
                raise EvidenceError("bundle directory must not contain a crate source root")
            if component is not report["app"] and out.is_relative_to(crate_root):
                raise EvidenceError("bundle directory must not be inside a third-party crate source root")
            for file in component.get("files", []):
                if safe_path(crate_root / file["crate_relative_path"]).is_relative_to(out):
                    raise EvidenceError("bundle directory must not contain original crate source files")
        if args.supplement_root is not None:
            for component in report["components"]:
                for file in component.get("supplement", {}).get("files", []):
                    if safe_path(args.supplement_root / file["path"]).is_relative_to(out):
                        raise EvidenceError("bundle directory must not contain supplemental source files")
        verify_or_write(args.out, payloads, write=args.write)
        print(f"{'wrote/verified' if args.write else 'verified'} {args.out}: {report['component_count']} components; inventory={report['inventory_status']}; distribution=blocked")
        for item in report["blockers"]:
            print(f"BLOCKED {item['package_id']}: {item['issue']}")
        return 1 if report["blockers"] else 0
    except (EvidenceError, OSError, ValueError, KeyError, TypeError, AttributeError, RecursionError) as exc:
        print(f"BLOCKED: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
