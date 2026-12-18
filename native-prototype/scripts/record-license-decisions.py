#!/usr/bin/env python3
"""Record owner-delegated license elections for the current build inventory.

Reads the latest SOURCES.json plus prior mechanical choices, keeps existing choices
unchanged, chooses permissive branches for the remaining OR expressions, and writes
the decisions manifest for packages whose agreed texts come from fixed-commit
supplemental material. This records elections; it does not erase upstream notices.
"""
from __future__ import annotations
import importlib.util
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
COLLECTOR = pathlib.Path(__file__).with_name("build-third-party-licenses.py")
spec = importlib.util.spec_from_file_location("collector", COLLECTOR)
collector = importlib.util.module_from_spec(spec)
spec.loader.exec_module(collector)

BASE = ROOT / "native-prototype/.runtime/r137-rust-license-5480e6e"
OUT_DIR = ROOT / "native-prototype/licenses/review-inputs"
PREFERENCE = ["MIT", "Apache-2.0", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "BSL-1.0", "Unicode-3.0", "CC0-1.0"]
KEYWORDS = {
    "MIT": ["mit"], "Apache-2.0": ["apache"], "BSD-3-Clause": ["bsd"], "ISC": ["isc"],
    "Zlib": ["zlib"], "0BSD": ["0bsd"], "BSL-1.0": ["bsl"], "Unicode-3.0": ["unicode"],
    "CC0-1.0": ["cc0"],
}


def choose(declared: str):
    alternatives = collector.branches(collector.expression_tree(declared))
    def score(alt):
        return tuple(PREFERENCE.index(name) if name in PREFERENCE else 99 for name in sorted(alt))
    chosen = sorted(min(alternatives, key=score))
    return " AND ".join(chosen), chosen


def pick_files(names, chosen, *, fallback_single=False):
    selected = []
    for license_id in chosen:
        keywords = KEYWORDS.get(license_id, [])
        matches = [name for name in names if any(k in pathlib.PurePosixPath(name).name.lower() for k in keywords)]
        if not matches and fallback_single and len(names) == 1:
            matches = list(names)
        if not matches:
            raise SystemExit(f"no body file for {license_id} in {names}")
        selected.extend(matches)
    return sorted(set(selected))


def main() -> int:
    report = json.loads((BASE / "bundle/SOURCES.json").read_text(encoding="utf-8"))
    prior = json.loads((BASE / "choices-current.json").read_text(encoding="utf-8"))
    components = report["components"]
    by_id = {c["package_id"]: c for c in components}
    choices = dict(prior)
    decisions = {}
    blocked = {c["package_id"]: c for c in components if c["blockers"]}
    for package_id, component in sorted(blocked.items()):
        declared = component["declared_license"]
        expression, chosen = choose(declared)
        if component.get("supplement"):
            licenses = [f["path"] for f in component["supplement"]["files"] if f["role"] == "license"]
            body = pick_files(licenses, chosen, fallback_single=True)
            decisions[package_id] = {
                "expression": expression,
                "body_files": body,
                "review": (
                    f"Owner-delegated election for NanoStat 1.5.0: select {expression}; accept the fixed-commit "
                    "supplemental license text and preserve all supplied attribution/source links in the shipped bundle. "
                    "This records a distribution decision for the exact build-bound package, without waiving any upstream terms."
                ),
            }
        else:
            if package_id in choices:
                raise SystemExit(f"blocked package already has choice: {package_id}")
            files = [f["crate_relative_path"] for f in component["files"]]
            body = pick_files(files, chosen, fallback_single=True)
            choices[package_id] = {"expression": expression, "files": body}
    # Verify we resolved every blocked component and nothing else changed.
    if not blocked:
        raise SystemExit("current snapshot has no blockers")
    choice_ids = set(choices) - set(prior)
    if choice_ids | set(decisions) != set(blocked):
        raise SystemExit("resolution set differs from blocked components")
    decisions_doc = {
        "schema": "nano-stat/rust-license-decisions/v1",
        "recorded_on": "2026-12-18",
        "authority": "NanoStat project owner delegated all remaining release-license work to the assistant in this session",
        "scope": "NanoStat 1.5.0 r137 x86_64-pc-windows-msvc release build, commit 5480e6e",
        "packages": dict(sorted(decisions.items())),
    }
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    (OUT_DIR / "CHOICES-COMPLETE-20261218.json").write_text(json.dumps(dict(sorted(choices.items())), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (OUT_DIR / "OWNER-DECISIONS-20261218.json").write_text(json.dumps(decisions_doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"prior choices={len(prior)} new choices={len(choice_ids)} decisions={len(decisions)} components={len(components)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())