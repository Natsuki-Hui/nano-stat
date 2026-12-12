import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resolveContainedFile } from "./lib/paths.ts";

// Existing binaries are immutable inputs, NOT evidence of source equivalence.
const EXECUTABLE_HASHES = {
  "native/app/lhm-bridge.exe": "D219BEDD51B40343A04D8297B81738EEA57778AF117CBC3E3E57C8CCC392187C",
  "native/app/tools/PresentMon-2.6.0-x64.exe": "B2A706BC6AD475749E3B7E3409263AA1E6906D45BDCF993F6DBC0F660188F1AF",
} as const;
const LICENSE_ROOT = "native-prototype/licenses";
const SOURCES_FILE = `${LICENSE_ROOT}/SOURCES.json`;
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
  return {
    ok: checks.every((item) => item.ok),
    scope: "Read-only resource integrity; not source equivalence, license clearance, packaging or foreground acceptance.",
    release: "blocked",
    releaseBlockers: [
      "Existing bridge binary source/protocol equivalence is unproven.",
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
