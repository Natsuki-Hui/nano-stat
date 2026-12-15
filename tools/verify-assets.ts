import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resolveContainedFile } from "./lib/paths.ts";
import { NET10_LOCK, NET10_NOTICES } from "./lib/net10-bridge.ts";

// Existing binaries are immutable inputs, NOT evidence of source equivalence.
const EXECUTABLE_HASHES = {
  "native/app/lhm-bridge.exe": "D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C",
  "native/app/tools/PresentMon-2.6.0-x64.exe": "B2A706BC6AD475749E3B7E3409263AA1E6906D45BDCF993F6DBC0F660188F1AF",
} as const;
const LICENSE_ROOT = "native-prototype/licenses";
// Repository review evidence only. Never infer payload requirements or license
// selection from these files, or let a changed review supply its own baseline.
const NET10_REVIEW_HASHES = {
  "net10-hostpack/REVIEW.json": "728BD10342140DC43CFCFA4489DD1301199614ACD8016E53636EB24329FF9C58",
  "net10-hostpack/Microsoft.NETCore.App.Host.win-x64.nuspec": "434EB7DD07E38C842FEFC5B8C82185A91B1A20E4DC4487D87AA1E1646DF1F67F",
  "net10-dependencies/REVIEW.json": "73BC62666ED4003D345BF861333C5B68F4727442F378026632F7DF7380415AA3",
  "net10-dependencies/MS-RESOURCES.json": "819DFC71075BB4D70D741C0D2CC759F8A9DE16ED6F88F1DBE014E38791BA2F4F",
  "net10-dependencies/MONO-REVIEW.json": "E2D1885579BC70E39EC8925BE61AFE5B790D4EEFBC792456AF2C84DAE29AFF78",
  "net10-dependencies/MONO-GNU-REVIEW.json": "F0471F4704E4EF402603E7B052F2DFA29B9FE1DAD8BA29A6D2D6584D178ACDC7",
  "net10-dependencies/originals/BlackSharp-MPL.txt": "C6C0FB1AB8557F8A068689CDB4522BFD09E01B6CC853F5AA9AA3F7C141C2F67C",
  "net10-dependencies/originals/DiskInfoToolkit-NOTICES.txt": "88BFE8BCF6132CCD09E4A99E96DF3D981346E9161DEF35577C28AA9AA4BBB1F9",
  "net10-dependencies/originals/DiskInfoToolkit-RAMSPDToolkit-MPL.txt": "3F3D9E0024B1921B067D6F7F88DEB4A60CBE7A78E76C64E3F1D7FC3B779B9D04",
  "net10-dependencies/originals/Info-ZIP-UnZip-5.50-LICENSE.txt": "4D8FC3E48F9A5EE30144D6EC2465C238A3D54688183C41941A109D9C24DDE9B9",
  "net10-dependencies/originals/LibreHardwareMonitor-MPL.txt": "1F256ECAD192880510E84AD60474EAB7589218784B9A50BC7CEEE34C2B91F1D5",
  "net10-dependencies/originals/LibreHardwareMonitor-NOTICES.txt": "A60D5EE62F4D700CAFF38566F42874D554B8B530437C72804FB28B958CFBDA9B",
  "net10-dependencies/originals/Mono-PATENTS-at-5.8.0.127.txt": "4D764E3D098F8AAD23F70F29E34165C7836B7E1CC49CED2A73B175EDB89E4891",
  "net10-dependencies/originals/Mono-Repository-LICENSE-at-5.8.0.127.txt": "B9C18DE6EF820B23A9E9DB3BDDC3820FB42A10BFD90006CD48235F9943827F71",
  "net10-dependencies/originals/dotnet-MIT.txt": "AE48DF11A335DC1A615F4F938B69CBA73BCF4485C4F97AF49B38EFB0F216353B",
  "net10-dependencies/originals/dotnet-NOTICES.txt": "4BEF6A7E7B359869D751C9FF70274A80A0F626927AFA5A0681583C1B1861267B",
  "net10-dependencies/originals/runtime-MIT.txt": "CFC21F5E8BD655AE997EEC916138B707B1D290B83272C02A95C9F821B8C87310",
  "net10-dependencies/originals/runtime-NOTICES.txt": "66F1D4E44973185519BB4AA8A9718EB22FC7AF2CC532E3AE9CFC4C127EE7FC54",
} as const;
const SOURCES_FILE = `${LICENSE_ROOT}/SOURCES.json`;
const BRIDGE_LICENSE_ROOT = `${LICENSE_ROOT}/bridge-materials`;
const BRIDGE_SOURCES_FILE = `${BRIDGE_LICENSE_ROOT}/SOURCES.json`;
const REQUIRED_BRIDGE_SOURCE_PATHS = [
  "hidsharp/2.6.4/LICENSE.txt",
  "hidsharp/2.6.4/hidsharp.nuspec",
  "runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/LICENSE.TXT",
  "runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/THIRD-PARTY-NOTICES.TXT",
  "runtime.win-x64.microsoft.dotnet.ilcompiler/8.0.34/runtime.win-x64.microsoft.dotnet.ilcompiler.nuspec",
] as const;
const RESTORED_LICENSES = ["Slint-Royalty-free-2.0.md", "Lucide-LICENSE.txt", "Noto-Sans-SC-OFL.txt", "NanoStat-MIT.txt", "OFL-1.1.txt", "FONT-ATTRIBUTION.txt"];
const FONT_HASH = "A9AE1F7D5EBCC671FF11C7A9415449972D11961005F7A76453E3294B55954C07";
const ICON_NAMES = [
  "activity", "cpu", "gpu", "memory", "disk", "monitor", "wifi", "clock", "refresh",
  "settings", "minus", "square", "close", "copy", "check", "left", "right", "down",
  "up", "arrowdown", "eye", "eyeoff", "grip", "sun", "moon", "laptop", "package",
  "download", "github", "cloud",
];
const REQUIRED_FILES = [
  "native-prototype/assets/app.ico",
  "native-prototype/assets/icons/128x128.png",
  "native-prototype/assets/icons/32x32.png",
  // Still referenced by osd.rs include_bytes! for the bundled-font test contract.
  // Production UI/OSD use system fonts; a present TTF is not a provenance audit.
  "native-prototype/ui/fonts/nanostat-sans-bold.ttf",
  ...ICON_NAMES.map((name) => `native-prototype/ui/icons/${name}.svg`),
  "LICENSE",
  "Licenses/NanoStat-MIT.txt",
  "native/app/tools/PresentMon-LICENSE.txt",
  "native/app/tools/PresentMon-THIRD-PARTY.txt",
  `${LICENSE_ROOT}/MPL-2.0.txt`,
  `${LICENSE_ROOT}/Apache-2.0.txt`,
  `${LICENSE_ROOT}/THIRD-PARTY-RUST.md`,
  "native-prototype/NOTICE.md",
];

export interface FileEvidence {
  path: string;
  bytes: number;
  sha256: string;
  expectedSha256?: string;
}
export interface AssetCheck {
  path: string;
  ok: boolean;
  evidence?: FileEvidence;
  error?: string;
}

/** Read, never run or modify, a regular contained file and optionally pin its hash. */
export async function verifyFile(root: string, relativePath: string, expectedSha256?: string): Promise<FileEvidence> {
  if (expectedSha256 !== undefined && !/^[a-f\d]{64}$/i.test(expectedSha256)) {
    throw new Error("expected SHA256 must contain exactly 64 hexadecimal characters");
  }
  const file = await resolveContainedFile(root, relativePath);
  const bytes = await readFile(file);
  if (bytes.length === 0) throw new Error(`empty asset: ${relativePath}`);
  const sha256 = new Bun.CryptoHasher("sha256").update(bytes).digest("hex").toUpperCase();
  if (expectedSha256 !== undefined && sha256 !== expectedSha256.toUpperCase()) {
    throw new Error(`SHA256 mismatch: ${relativePath}; expected ${expectedSha256.toUpperCase()}, actual ${sha256}`);
  }
  return { path: relativePath, bytes: bytes.length, sha256, ...(expectedSha256 === undefined ? {} : { expectedSha256: expectedSha256.toUpperCase() }) };
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function requireText(value: unknown, field: string): asserts value is string {
  if (typeof value !== "string" || value.trim() === "") throw new Error(`SOURCES.json: missing or invalid ${field}`);
}

function requireSha256(value: unknown, field: string): asserts value is string {
  requireText(value, field);
  if (!/^[a-f\d]{64}$/i.test(value)) throw new Error(`SOURCES.json: ${field} must contain exactly 64 hexadecimal characters`);
}

function requirePositiveBytes(value: unknown, field: string): asserts value is number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value <= 0) {
    throw new Error(`SOURCES.json: invalid positive byte count for ${field}`);
  }
}

function bridgeRelativePath(value: unknown): string {
  requireText(value, "path");
  const relative = value;
  if (relative.includes("\\") || relative.includes(":") || relative.startsWith("/")
    || relative.split("/").some((part) => part === "" || part === "." || part === "..")) {
    throw new Error("SOURCES.json: bridge path must be canonical and contained");
  }
  return relative;
}

/** Validate the current schema and EVERY input hash. Missing entries fail closed. */
export async function verifyLicenseSources(root: string): Promise<FileEvidence[]> {
  const sources = await resolveContainedFile(root, SOURCES_FILE);
  const manifest: unknown = JSON.parse(await readFile(sources, "utf8"));
  if (!record(manifest) || manifest.schema_version !== 1 || !Array.isArray(manifest.inputs)
    || manifest.inputs.length === 0) {
    throw new Error("SOURCES.json: expected schema_version 1 and nonempty inputs array");
  }
  requireText(manifest.recorded_on, "recorded_on");
  requireText(manifest.scope, "scope");
  if (!Array.isArray(manifest.remaining) || !manifest.remaining.every((item) => typeof item === "string" && item.trim() !== "")) {
    throw new Error("SOURCES.json: expected remaining string array");
  }
  const seen = new Set<string>();
  const evidence: FileEvidence[] = [];
  for (const entry of manifest.inputs) {
    if (!record(entry)) throw new Error("SOURCES.json: invalid input entry");
    for (const field of ["file", "component", "version", "source", "acquisition", "sha256"]) {
      requireText(entry[field], field);
    }
    const file = entry.file as string;
    // A portable canonical basename makes the license-root boundary explicit.
    if (file.includes("/")) throw new Error("SOURCES.json: file must be a license basename");
    const key = file.toLowerCase();
    if (seen.has(key)) throw new Error(`SOURCES.json: duplicate file ${file}`);
    seen.add(key);
    evidence.push(await verifyFile(root, `${LICENSE_ROOT}/${file}`, entry.sha256 as string));
  }
  for (const file of RESTORED_LICENSES) {
    if (!seen.has(file.toLowerCase())) throw new Error(`SOURCES.json: missing required input ${file}`);
  }
  return evidence;
}

/** Validate the exact cached bridge-material records and every referenced raw file. */
export async function verifyBridgeLicenseSources(root: string): Promise<FileEvidence[]> {
  const manifestPath = await resolveContainedFile(root, BRIDGE_SOURCES_FILE);
  const manifest: unknown = JSON.parse(await readFile(manifestPath, "utf8"));
  if (!record(manifest) || manifest.schemaVersion !== 1 || !Array.isArray(manifest.entries)
    || manifest.entries.length === 0) {
    throw new Error("bridge SOURCES.json: expected schemaVersion 1 and nonempty entries array");
  }
  requireText(manifest.scope, "bridge scope");
  requireText(manifest.status, "bridge status");
  requireText(manifest.sourceRevision, "bridge sourceRevision");
  if (!/^[a-f\d]{40}$/i.test(manifest.sourceRevision)) {
    throw new Error("bridge SOURCES.json: sourceRevision must be a 40-character hexadecimal commit");
  }
  if (!Array.isArray(manifest.notVerified) || !manifest.notVerified.every((item) => typeof item === "string" && item.trim() !== "")) {
    throw new Error("bridge SOURCES.json: expected notVerified string array");
  }
  const seen = new Set<string>();
  const evidence: FileEvidence[] = [];
  for (const entry of manifest.entries) {
    if (!record(entry)) throw new Error("bridge SOURCES.json: invalid entry");
    for (const field of ["packageId", "version", "source", "cachedPackageSHA256"]) requireText(entry[field], field);
    const relative = bridgeRelativePath(entry.path);
    requirePositiveBytes(entry.bytes, relative);
    requireSha256(entry.sha256, `${relative}.sha256`);
    requireSha256(entry.cachedPackageSHA256, `${relative}.cachedPackageSHA256`);
    const key = relative.toLowerCase();
    if (seen.has(key)) throw new Error(`bridge SOURCES.json: duplicate path ${relative}`);
    seen.add(key);
    const file = await verifyFile(root, `${BRIDGE_LICENSE_ROOT}/${relative}`, entry.sha256 as string);
    if (file.bytes !== entry.bytes) throw new Error(`bridge SOURCES.json: byte count mismatch ${relative}`);
    evidence.push(file);
  }
  for (const relative of REQUIRED_BRIDGE_SOURCE_PATHS) {
    if (!seen.has(relative.toLowerCase())) throw new Error(`bridge SOURCES.json: missing required path ${relative}`);
  }
  return evidence;
}

export async function verifyAssets(root: string): Promise<{
  ok: boolean;
  scope: string;
  release: "blocked";
  releaseBlockers: string[];
  checks: AssetCheck[];
}> {
  const checks: AssetCheck[] = [];
  const check = async (relativePath: string, hash?: string) => {
    try {
      checks.push({ path: relativePath, ok: true, evidence: await verifyFile(root, relativePath, hash) });
    } catch (error) {
      checks.push({ path: relativePath, ok: false, error: error instanceof Error ? error.message : String(error) });
    }
  };
  for (const [relativePath, hash] of Object.entries(EXECUTABLE_HASHES)) await check(relativePath, hash);
  for (const relativePath of REQUIRED_FILES) await check(relativePath,
    relativePath === "native-prototype/ui/fonts/nanostat-sans-bold.ttf" ? FONT_HASH : undefined);
  await check(SOURCES_FILE);
  try {
    for (const evidence of await verifyLicenseSources(root)) {
      checks.push({ path: evidence.path, ok: true, evidence });
    }
  } catch (error) {
    checks.push({ path: SOURCES_FILE, ok: false, error: error instanceof Error ? error.message : String(error) });
  }
  await check(BRIDGE_SOURCES_FILE);
  try {
    for (const evidence of await verifyBridgeLicenseSources(root)) {
      checks.push({ path: evidence.path, ok: true, evidence });
    }
  } catch (error) {
    checks.push({ path: BRIDGE_SOURCES_FILE, ok: false, error: error instanceof Error ? error.message : String(error) });
  }
  await check(NET10_LOCK.path, NET10_LOCK.sha256);
  for (const [relative, hash] of Object.entries(NET10_REVIEW_HASHES)) await check(`${LICENSE_ROOT}/${relative}`, hash);
  for (const notice of NET10_NOTICES) await check(`native-prototype/${notice.path}`, notice.sha256);
  return {
    ok: checks.every((item) => item.ok),
    scope: "Read-only resource integrity; not source equivalence, license clearance, packaging or foreground acceptance.",
    release: "blocked",
    releaseBlockers: [
      "Existing bridge binary source/protocol equivalence is unproven.",
      ".NET 10 dependency review inputs do not establish Mono helper provenance or distribution rights.",
      "New font provenance is separately recorded; complete Rust/NativeAOT distribution licensing and bridge AOT compatibility remain unresolved.",
      "Real authorized foreground/GUI/sensor/ETW acceptance is not performed by this tool.",
    ],
    checks,
  };
}

if (import.meta.main) {
  if (process.argv.length > 2) {
    console.error("Usage: bun tools/verify-assets.ts (repository root is derived from this script)");
    process.exitCode = 2;
  } else {
    const root = fileURLToPath(new URL("../", import.meta.url));
    const report = await verifyAssets(path.resolve(root));
    console.log(JSON.stringify(report, null, 2));
    process.exitCode = report.ok ? 0 : 1;
  }
}
