import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resolveContainedFile } from "./lib/paths.ts";
import { NET10_LOCK, NET10_NOTICES, NET10_REVIEW_INPUTS } from "./lib/net10-bridge.ts";

// Existing binaries are immutable inputs, NOT evidence of source equivalence.
const EXECUTABLE_HASHES = {
  "native/app/lhm-bridge.exe": "D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C",
  "native/app/tools/PresentMon-2.6.0-x64.exe": "B2A706BC6AD475749E3B7E3409263AA1E6906D45BDCF993F6DBC0F660188F1AF",
} as const;
const LICENSE_ROOT = "native-prototype/licenses";
const CLEARANCE_FILE = `${LICENSE_ROOT}/RELEASE-CLEARANCE.json`;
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
const RESTORED_LICENSES = ["Slint-Royalty-free-2.0.md", "Lucide-LICENSE.txt", "Noto-Sans-SC-OFL.txt", "NanoStat-MIT.txt", "NanoStat-MITNC-1.0.txt", "OFL-1.1.txt", "FONT-ATTRIBUTION.txt"];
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
  `${LICENSE_ROOT}/NanoStat-MITNC-1.0.txt`,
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

/** Validate the owner-recorded license clearance and pin the shipped inventories it covers. */
async function verifyReleaseClearance(root: string): Promise<FileEvidence[]> {
  const file = await resolveContainedFile(root, CLEARANCE_FILE);
  const doc: unknown = JSON.parse(await readFile(file, "utf8"));
  if (!record(doc) || doc.schema !== "nano-stat/release-license-clearance/v1" || doc.decision !== "license-cleared") {
    throw new Error("RELEASE-CLEARANCE.json: expected schema nano-stat/release-license-clearance/v1 and decision license-cleared");
  }
  requireText(doc.recorded_on, "clearance.recorded_on");
  requireText(doc.authority, "clearance.authority");
  requireText(doc.scope, "clearance.scope");
  if (!Array.isArray(doc.limitations) || doc.limitations.length === 0
    || !doc.limitations.every((item) => typeof item === "string" && item.trim() !== "")) {
    throw new Error("RELEASE-CLEARANCE.json: limitations must be a nonempty string array");
  }
  const rust = doc.rust, net10 = doc.net10;
  if (!record(rust) || !record(net10)) throw new Error("RELEASE-CLEARANCE.json: missing rust or net10 section");
  requireSha256(rust.inventory_sha256, "clearance.rust.inventory_sha256");
  requireSha256(rust.choices_sha256, "clearance.rust.choices_sha256");
  requireSha256(rust.decisions_sha256, "clearance.rust.decisions_sha256");
  requireSha256(net10.decisions_sha256, "clearance.net10.decisions_sha256");
  if (rust.blockers !== 0 || typeof rust.component_count !== "number" || !Number.isSafeInteger(rust.component_count) || rust.component_count <= 0) {
    throw new Error("RELEASE-CLEARANCE.json: rust inventory must record a positive component count and zero blockers");
  }
  if (net10.original_review_records !== 29 || net10.accepted_records !== 29) {
    throw new Error("RELEASE-CLEARANCE.json: .NET 10 review must record all 29 accepted records");
  }
  const decisionPath = `${LICENSE_ROOT}/${String(net10.decisions)}`;
  const decisionFile = await resolveContainedFile(root, decisionPath);
  const decisionDoc: unknown = JSON.parse(await readFile(decisionFile, "utf8"));
  if (!record(decisionDoc) || decisionDoc.schema !== "nano-stat/net10-owner-review-decisions/v1"
    || decisionDoc.decision !== "accepted-for-distribution-with-shipped-notices" || decisionDoc.record_count !== 29
    || !Array.isArray(decisionDoc.records) || decisionDoc.records.length !== 29
    || !decisionDoc.records.every((item) => record(item) && item.status === "accepted" && typeof item.disposition === "string" && item.disposition.trim() !== "")) {
    throw new Error("OWNER-REVIEW-DECISIONS.json: invalid or incomplete acceptance records");
  }
  return [
    await verifyFile(root, `${LICENSE_ROOT}/rust/SOURCES.json`, rust.inventory_sha256 as string),
    await verifyFile(root, `${LICENSE_ROOT}/rust/evidence/choices.json`, rust.choices_sha256 as string),
    await verifyFile(root, `${LICENSE_ROOT}/rust/evidence/decisions.json`, rust.decisions_sha256 as string),
    await verifyFile(root, decisionPath, net10.decisions_sha256 as string),
    await verifyFile(root, CLEARANCE_FILE),
  ];
}

export async function verifyAssets(root: string): Promise<{
  ok: boolean;
  scope: string;
  release: "blocked" | "license-cleared";
  releaseBlockers: string[];
  checks: AssetCheck[];
}> {
  const checks: AssetCheck[] = [];
  const check = async (relativePath: string, hash?: string) => {
    if (checks.some(item => item.path === relativePath)) return;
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
  for (const input of NET10_REVIEW_INPUTS) await check(input.path, input.sha256);
  for (const notice of NET10_NOTICES) await check(`native-prototype/${notice.path}`, notice.sha256);
  let clearanceVerified = false;
  try {
    for (const evidence of await verifyReleaseClearance(root)) {
      checks.push({ path: evidence.path, ok: true, evidence });
    }
    clearanceVerified = true;
  } catch (error) {
    checks.push({ path: CLEARANCE_FILE, ok: false, error: error instanceof Error ? error.message : String(error) });
  }
  const ok = checks.every((item) => item.ok);
  return {
    ok,
    scope: "Read-only resource integrity and owner-recorded license clearance; not runtime acceptance, source reconstruction or legal advice.",
    release: ok && clearanceVerified ? "license-cleared" : "blocked",
    releaseBlockers: ok && clearanceVerified ? [] : [
      "License clearance record is missing, invalid, incomplete, or no longer matches the shipped inventories.",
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
