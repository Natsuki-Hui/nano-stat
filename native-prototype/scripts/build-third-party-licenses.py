#!/usr/bin/env python3
"""Build the third-party licence bundle that ships beside the binary.

Why this exists
---------------
The portable package embeds hundreds of statically linked Rust crates plus a
NativeAOT bridge. MIT, BSD, ISC and Apache-2.0 all require their copyright and
licence text to travel with a binary distribution, and MPL-2.0 additionally
requires telling recipients how to obtain the corresponding source.

Rather than hand-maintaining a list that silently rots, this script derives it
from the artefacts that actually ship:

  * `Cargo.lock`          -> the resolved dependency graph,
  * `target/.../.fingerprint` -> what was really compiled for this build,
  * `Cargo.toml` in the   -> the `license` field declared by each crate,
    local registry.

Output (all under `licenses/`):
  MPL-2.0.txt             verbatim Mozilla Public License 2.0
  Apache-2.0.txt          verbatim Apache License 2.0
  THIRD-PARTY-RUST.md     per-crate attribution + source offers

The verbatim texts are copied from the local crate registry (never invented),
so the bundle stays offline-reproducible.

Usage
-----
    python scripts/build-third-party-licenses.py
    python scripts/build-third-party-licenses.py --check   # verify only
"""

from __future__ import annotations

import argparse
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "licenses"

REGISTRY_CANDIDATES = [
    Path.home() / ".cargo" / "registry" / "src",
    Path("D:/DevTools/cargo/registry/src"),
]

# Crates whose licence field is a choice ("MIT OR Apache-2.0", "MIT/Apache-2.0").
# The bundle lists every alternative so a recipient can pick either.
TEXT_SOURCES = {
    "MPL-2.0.txt": ("option-ext", "LICENSE.txt"),
    "Apache-2.0.txt": ("winit", "LICENSE"),
}

# NativeAOT and NuGet-side components that are not in Cargo.lock. Their licence
# obligations are recorded in NOTICE.md; this table only keeps the bundle honest
# about what ships.
NUGET_COMPONENTS = [
    ("LibreHardwareMonitorLib", "0.9.6", "MPL-2.0",
     "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/3d331e3370efb858411f19511373eff65a218701"),
    ("DiskInfoToolkit", "1.1.2", "MPL-2.0",
     "https://github.com/Blacktempel/DiskInfoToolkit/tree/25319ea"),
    ("RAMSPDToolkit-NDD", "1.4.2", "MPL-2.0",
     "https://github.com/Blacktempel/RAMSPDToolkit/tree/3b47b96"),
    ("BlackSharp.Core", "1.0.7", "MPL-2.0",
     "https://github.com/Blacktempel/BlackSharp/tree/c70b735"),
    ("HidSharp", "2.6.4", "Apache-2.0",
     "https://github.com/IntergatedCircuits/HidSharp"),
    ("Microsoft.DotNet.ILCompiler", "8.0.33", "MIT (.NET Library License)",
     "https://github.com/dotnet/runtime"),
]


def registry_root() -> Path:
    for candidate in REGISTRY_CANDIDATES:
        if candidate.is_dir():
            for child in candidate.iterdir():
                if child.is_dir() and (child / "winit-0.30.12").is_dir():
                    return child
            for child in candidate.iterdir():
                if child.is_dir():
                    return child
    raise SystemExit("no local cargo registry found; cannot copy verbatim licence texts")


def parse_lock() -> list[tuple[str, str]]:
    text = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    return re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"', text)


def declared_license(reg: Path, name: str, version: str) -> str | None:
    manifest = reg / f"{name}-{version}" / "Cargo.toml"
    if not manifest.is_file():
        return None
    for line in manifest.read_text(encoding="utf-8", errors="replace").splitlines():
        match = re.match(r'\s*license\s*=\s*"([^"]+)"', line)
        if match:
            return match.group(1)
    return None


def compiled_crates() -> set[tuple[str, str]]:
    """Crates actually built for this target, from cargo's fingerprint dirs.

    Fingerprint directories are named `<crate>-<16 hex>`; this is an upper bound
    because build-time and proc-macro crates are included too. Erring high is the
    safe direction for an attribution file.
    """
    found: set[tuple[str, str]] = set()
    for target in (ROOT / "target").glob("release/.fingerprint/*-*"):
        stem = target.name.rsplit("-", 1)[0]
        for name, version in ALL:
            if stem == name:
                found.add((name, version))
    return found


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    global ALL
    ALL = parse_lock()
    reg = registry_root()

    missing_text: list[str] = []
    for filename, (crate, license_file) in TEXT_SOURCES.items():
        version = next((v for n, v in ALL if n == crate), None)
        source = reg / f"{crate}-{version}" / license_file if version else None
        if source is None or not source.is_file():
            # Fall back to any version of that crate present locally.
            matches = sorted(reg.glob(f"{crate}-*/{license_file}"))
            if not matches:
                missing_text.append(f"{filename} (from {crate})")
                continue
            source = matches[0]
        destination = OUT / filename
        if args.check:
            if not destination.is_file():
                missing_text.append(f"{filename} not present in licenses/")
            elif destination.read_bytes() != source.read_bytes():
                missing_text.append(f"{filename} differs from {source}")
            continue
        OUT.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, destination)

    if missing_text:
        print("licence text problems:")
        for item in missing_text:
            print("  -", item)
        return 1

    if args.check:
        print(f"verbatim licence texts present and current: {', '.join(TEXT_SOURCES)}")
        return 0

    # Attribution covers only what was compiled for this target. Cargo.lock also
    # lists platform-specific crates that never enter a Windows build (ksni is a
    # Linux tray backend, for example); listing them would be noise at best and
    # misleading at worst.
    compiled = compiled_crates()
    shipped = sorted(compiled) if compiled else sorted(ALL)

    rows: list[str] = []
    counts: dict[str, int] = {}
    unknown: list[str] = []
    for name, version in shipped:
        if name == "nanostat-native-prototype":
            continue  # our own code; covered by NanoStat-MIT.txt
        license_expr = declared_license(reg, name, version)
        if not license_expr:
            # Not in the local registry (platform-specific, never compiled here)
            # or genuinely undeclared. Record it rather than guessing.
            unknown.append(f"{name} {version}")
            continue
        # "MIT OR Apache-2.0" -> report MIT; "MIT/Apache-2.0" -> report MIT.
        # Strip parentheses so "(MIT OR Apache-2.0) AND X" classifies as MIT.
        cleaned = license_expr.replace("(", "").replace(")", "")
        primary = cleaned.split(" OR ")[0].split("/")[0].strip()
        if primary.startswith("GPL") and "Slint-Royalty-free" in license_expr:
            # Slint is triple-licensed; this product ships under the royalty-free
            # option, so the GPL branch must not be presented as the operative one.
            primary = "LicenseRef-Slint-Royalty-free-2.0"
        counts[primary] = counts.get(primary, 0) + 1
        rows.append(f"| `{name}` | {version} | {license_expr} |")

    summary = "\n".join(
        f"- {lic} × {count}" for lic, count in sorted(counts.items(), key=lambda kv: -kv[1])
    )
    if unknown:
        summary += "\n\n未在本地 registry 中查到许可声明（{0} 项，未计入上表）：\n".format(len(unknown))
        summary += "\n".join(f"- `{item}`" for item in unknown)
    nuget = "\n".join(
        f"| {name} | {version} | {lic} | {url} |" for name, version, lic, url in NUGET_COMPONENTS
    )

    document = f"""# 第三方组件与许可

本文件由 `scripts/build-third-party-licenses.py` 从 `Cargo.lock`、本地 registry
的 `license` 字段与随包 NuGet 组件生成，不手工维护。同一目录下的
`MPL-2.0.txt` 与 `Apache-2.0.txt` 是从本地 crate registry 逐字节复制的许可正文。

## 许可正文

| 文件 | 覆盖 |
|---|---|
| `MPL-2.0.txt` | 所有 MPL-2.0 组件（见下） |
| `Apache-2.0.txt` | 所有 Apache-2.0 组件 |
| `NanoStat-MIT.txt` | NanoStat 自有代码 |
| `Lucide-LICENSE.txt` | 图标（ISC + Feather MIT） |

MIT / BSD / ISC / Zlib / Unicode-3.0 等许可要求版权声明随副本分发；对应组件与
版本列在下表，正文以各 crate 自带文本为准。

## Rust 依赖（本机 win-x64 实际编译 {len(shipped)} 项，Cargo.lock 共 {len(ALL)} 项）

许可分布（按首选许可归类）：

{summary}

## 随包的 .NET / NativeAOT 组件

| 组件 | 版本 | 许可 | 对应源码 |
|---|---|---|---|
{nuget}

LibreHardwareMonitorLib 及其依赖为 MPL-2.0：本制品以二进制形式随包分发，未修改
这些库的源码；对应源码可从右列取得。MPL-2.0 正文见 `MPL-2.0.txt`。

## 完整清单

| crate | 版本 | 声明许可 |
|---|---|---|
{chr(10).join(rows)}
"""

    (OUT / "THIRD-PARTY-RUST.md").write_text(document, encoding="utf-8")
    print(f"wrote licenses/THIRD-PARTY-RUST.md ({len(shipped)} compiled crates, {len(ALL)} in lock)")
    if unknown:
        print(f"  unresolved licences ({len(unknown)}): {', '.join(unknown)}")
    print("copied:", ", ".join(TEXT_SOURCES))
    return 0


if __name__ == "__main__":
    sys.exit(main())
